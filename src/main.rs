//! PortBox: one library for the ports of every recompiler project (Neo Geo, NES, Capcom CPS-1/2/3...).
//!
//! Ports are found in the folders listed in Global Settings › Launcher (each scanned for `*Port.exe`, the program name
//! telling the machine) and in games added one by one; both layouts work, the recompiler's (`b/Release/`) and the one
//! Clean-Ports.ps1 leaves (the program in the game's folder).
//!
//! Settings are layered: a setting set in Global Settings wins over every game's own; one left unset is the game's own
//! (its settings.ini, as its ESC menu writes it). global.ini holds the settings every machine shares in plain sections
//! (`[video]`) and a machine's own under its scope (`[neogeo/input.p1]`, `[cps2/board]`). The ports read only their own
//! settings.ini, so at launch the global values are written into it and the values they replaced are noted in
//! `settings.launcher-restore.json`; when the game quits those values are put back, except where the player changed the
//! setting in the game's menu meanwhile (that change is kept as the game's own). A restore file left by a crash is
//! applied the next time PortBox starts.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ini;
mod machines;
mod meta;

use ini::{same_value, IniDoc, IniMap};
use machines::{find_games, is_pce_marker, machine_of, port_exe, shared_keys};
use meta::{clean_title, Meta};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

const RESTORE_FILE: &str = "settings.launcher-restore.json";
const IMAGE_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

// ---------------------------------------------------------------------------------------------------- data

#[derive(Serialize, Deserialize, Clone, Default)]
struct Stats {
    #[serde(default)]
    favorite: bool,
    #[serde(default)]
    play_count: u32,
    #[serde(default)]
    last_played: u64,
    #[serde(default)]
    playtime_secs: u64,
}

/// data/portbox.json
#[derive(Serialize, Deserialize, Clone, Default)]
struct Config {
    /// Folders scanned for ports.
    #[serde(default)]
    ports_dirs: Vec<String>,
    /// Single games added on their own.
    #[serde(default)]
    games: Vec<String>,
    /// The machine tabs, in this order (machines not listed follow, by name).
    #[serde(default)]
    tab_order: Vec<String>,
    /// Machine tabs not shown.
    #[serde(default)]
    hidden_tabs: Vec<String>,
}

#[derive(Serialize, Clone)]
struct Game {
    id: String,
    folder: String,
    title: String,
    full_title: String,
    family: String,
    family_name: String,
    board: String,
    board_name: String,
    set: String,
    year: String,
    developer: String,
    genre: String,
    series: String,
    dir: String,
    image: Option<String>,
    added: bool,
    has_settings: bool,
    running: bool,
    #[serde(flatten)]
    stats: Stats,
    #[serde(skip)]
    exe: PathBuf,
    #[serde(skip)]
    image_path: Option<PathBuf>,
}

#[derive(Serialize)]
struct MachineInfo {
    id: String,
    name: String,
    count: usize,
    boards: Vec<(String, String)>,
    hidden: bool,
}

#[derive(Serialize)]
struct FolderInfo {
    path: String,
    found: bool,
    counts: BTreeMap<String, usize>,
}

#[derive(Serialize)]
struct Library {
    machines: Vec<MachineInfo>,
    folders: Vec<FolderInfo>,
    added: Vec<String>,
    games: Vec<Game>,
    data_dir: String,
}

#[derive(Serialize, Deserialize)]
struct RestoreEntry {
    section: String,
    key: String,
    original: Option<String>,
    applied: String,
}

struct AppState {
    data: PathBuf,
    meta: Meta,
    games: Mutex<HashMap<String, Game>>,
    running: Mutex<HashSet<String>>,
    lock: Mutex<()>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// PortBox's own folder: the program's, or the project's when it runs from `target/<profile>`.
fn home_dir() -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    let profile = exe_dir.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let parent = exe_dir.parent().map(Path::to_path_buf);
    if (profile == "release" || profile == "debug") && parent.as_ref().and_then(|p| p.file_name()).map_or(false, |n| n == "target") {
        if let Some(root) = parent.and_then(|p| p.parent().map(Path::to_path_buf)) {
            return root;
        }
    }
    exe_dir
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(p: &Path) -> T {
    fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_json<T: Serialize>(p: &Path, v: &T) -> Result<(), String> {
    let tmp = p.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&tmp, p).map_err(|e| e.to_string())
}

impl AppState {
    fn config(&self) -> Config {
        read_json(&self.data.join("portbox.json"))
    }
    fn save_config(&self, c: &Config) -> Result<(), String> {
        write_json(&self.data.join("portbox.json"), c)
    }
    fn stats(&self) -> HashMap<String, Stats> {
        read_json(&self.data.join("library.json"))
    }
    fn save_stats(&self, s: &HashMap<String, Stats>) {
        let _ = write_json(&self.data.join("library.json"), s);
    }
    fn global(&self) -> IniMap {
        IniDoc::load(&self.data.join("global.ini")).to_map()
    }
    fn game(&self, id: &str) -> Result<Game, String> {
        self.games.lock().unwrap().get(id).cloned().ok_or_else(|| format!("no such game: {id}"))
    }
}

/// First start: the `.local/ports` of every recompiler project beside PortBox.
fn default_config(home: &Path) -> Config {
    let mut c = Config::default();
    if let Some(parent) = home.parent() {
        if let Ok(rd) = fs::read_dir(parent) {
            let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path().join(".local").join("ports")).filter(|p| p.is_dir()).collect();
            dirs.sort();
            c.ports_dirs = dirs.into_iter().map(|p| p.to_string_lossy().into_owned()).collect();
        }
    }
    c
}

fn title_image(data: &Path, family: &str, dir: &Path, folder: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for ext in IMAGE_EXTS {
        candidates.push(data.join("titlescreens").join(family).join(format!("{folder}.{ext}")));
    }
    if let Some(parent) = dir.parent() {
        for ext in IMAGE_EXTS {
            candidates.push(parent.join(".titlescreen").join(format!("{folder}.{ext}")));
        }
    }
    for name in ["titlescreen", "title"] {
        for ext in IMAGE_EXTS {
            candidates.push(dir.join(format!("{name}.{ext}")));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn mtime(p: &Path) -> u64 {
    fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

fn make_game(state: &AppState, dir: &Path, added: bool) -> Option<Game> {
    let exe = port_exe(dir)?;
    let m = machine_of(&exe);
    let folder = dir.file_name()?.to_string_lossy().into_owned();
    let found = state.meta.find(&m.family, &m.board, &folder);
    let (set, e) = found.map(|f| (f.set, f.entry)).unwrap_or_default();
    let named = if is_pce_marker(&exe) { pce_rom_name(&exe) } else { None }.unwrap_or_else(|| folder.clone());
    let title = if e.title.is_empty() { clean_title(&named) } else { clean_title(&e.title) };
    let image_path = title_image(&state.data, &m.family, dir, &folder)
        .or_else(|| Some(dir.join("work").join("capture-last-frame.png")).filter(|p| is_pce_marker(&exe) && p.is_file()));
    let id = format!("{}/{}", m.family, folder);
    Some(Game {
        image: image_path.as_ref().map(|p| format!("{}?v={}", urlencode(&id), mtime(p))),
        full_title: if e.title.is_empty() { named.clone() } else { e.title.clone() },
        title,
        set,
        year: e.year,
        developer: if e.developer.is_empty() { "Unknown".into() } else { e.developer },
        genre: if e.genre.is_empty() { "Other".into() } else { e.genre },
        series: e.series,
        has_settings: exe.with_file_name("settings.ini").is_file(),
        dir: dir.to_string_lossy().into_owned(),
        family: m.family,
        family_name: m.family_name,
        board: m.board,
        board_name: m.board_name,
        added,
        running: false,
        stats: Stats::default(),
        folder,
        id,
        exe,
        image_path,
    })
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Scan every folder and added game; the first of a machine's game of one name wins (added games first).
/// A PC Engine port's game, as its ROM file was named ("Bonk's Revenge (USA)"); its folder holds a slug of it.
fn pce_rom_name(marker: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(marker).ok()?).ok()?;
    let rom = v.get("source_rom")?.as_str()?;
    Some(Path::new(&rom.replace('\\', "/")).file_stem()?.to_string_lossy().into_owned())
}

/// How a PC Engine port is started: pythonw running the drag-and-drop script that made it, the way its Play.bat does.
/// The script is found from Play.bat (`%~dp0` is the port folder), else in `dragdrop\` of a folder above the port.
fn pce_command(dir: &Path) -> Result<Command, String> {
    let from_bat = fs::read_to_string(dir.join("Play.bat")).ok().and_then(|bat| {
        bat.split('"').find(|p| p.to_lowercase().ends_with("pce_dragdrop.py")).map(|p| {
            let p = p.replace("%~dp0", &format!("{}\\", dir.display()));
            PathBuf::from(p)
        })
    });
    let script = from_bat
        .filter(|p| p.is_file())
        .or_else(|| dir.ancestors().map(|a| a.join("dragdrop").join("pce_dragdrop.py")).find(|p| p.is_file()))
        .ok_or_else(|| format!("{}: its Play.bat names no pce_dragdrop.py that is there", dir.display()))?;
    let script = script.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(script);
    let mut cmd = Command::new("pythonw");
    cmd.arg(script).arg("launch").arg(dir);
    Ok(cmd)
}

fn scan(state: &AppState) -> (Vec<Game>, Vec<FolderInfo>) {
    let cfg = state.config();
    let mut games: Vec<Game> = Vec::new();
    let mut seen = HashSet::new();
    for g in &cfg.games {
        if let Some(game) = make_game(state, Path::new(g), true) {
            if seen.insert(game.id.clone()) {
                games.push(game);
            }
        }
    }
    let mut folders = Vec::new();
    for root in &cfg.ports_dirs {
        let p = Path::new(root);
        let mut counts = BTreeMap::new();
        for dir in find_games(p) {
            if let Some(game) = make_game(state, &dir, false) {
                *counts.entry(game.family.clone()).or_insert(0) += 1;
                if seen.insert(game.id.clone()) {
                    games.push(game);
                }
            }
        }
        folders.push(FolderInfo { path: root.clone(), found: p.is_dir(), counts });
    }
    (games, folders)
}

// ---------------------------------------------------------------------------------------------------- settings layer

/// The global values for a game: the shared sections, then its machine's, then its board's.
fn global_for(global: &IniMap, family: &str, board: &str) -> IniMap {
    let mut out = IniMap::new();
    let mut take = |prefix: Option<&str>| {
        for (section, keys) in global {
            let target = match (prefix, section.split_once('/')) {
                (None, None) => section.as_str(),
                (Some(p), Some((scope, s))) if scope == p => s,
                _ => continue,
            };
            let shared = if prefix.is_none() { shared_keys(family) } else { None };
            for (k, v) in keys {
                if shared.map_or(true, |list| list.iter().any(|&(s, key)| s == target && key == k)) {
                    out.entry(target.to_string()).or_default().insert(k.clone(), v.clone());
                }
            }
        }
    };
    take(None);
    take(Some(family));
    if board != family {
        take(Some(board));
    }
    out
}

/// Write the global layer into a port's settings.ini, noting what it replaced in the restore file.
fn apply_overrides(settings: &Path, global: &IniMap) -> Result<(), String> {
    let mut doc = IniDoc::load(settings);
    let mut entries = Vec::new();
    for (section, keys) in global {
        for (k, v) in keys {
            let original = doc.get(section, k);
            if original.as_deref().map_or(false, |o| same_value(o, v)) {
                continue;
            }
            entries.push(RestoreEntry { section: section.clone(), key: k.clone(), original, applied: v.clone() });
            doc.set(section, k, v);
        }
    }
    if entries.is_empty() {
        return Ok(());
    }
    let restore = settings.with_file_name(RESTORE_FILE);
    fs::write(&restore, serde_json::to_string_pretty(&entries).unwrap())
        .map_err(|e| format!("cannot write {}: {e}", restore.display()))?;
    doc.save(settings).map_err(|e| {
        let _ = fs::remove_file(&restore);
        format!("cannot write settings.ini: {e}")
    })
}

/// Put back what a launch replaced; keep what the player changed in the game meanwhile.
fn restore_overrides(settings: &Path) {
    let restore = settings.with_file_name(RESTORE_FILE);
    let Ok(text) = fs::read_to_string(&restore) else { return };
    let entries: Vec<RestoreEntry> = serde_json::from_str(&text).unwrap_or_default();
    let mut doc = IniDoc::load(settings);
    for e in &entries {
        let current = doc.get(&e.section, &e.key);
        if current.as_deref().map_or(true, |c| same_value(c, &e.applied)) {
            match &e.original {
                Some(v) => doc.set(&e.section, &e.key, v),
                None => doc.remove(&e.section, &e.key),
            }
        }
    }
    if doc.save(settings).is_ok() {
        let _ = fs::remove_file(restore);
    }
}

// ---------------------------------------------------------------------------------------------------- commands

#[tauri::command]
fn library(state: State<AppState>) -> Library {
    let (mut games, folders) = scan(&state);
    let stats = state.stats();
    let running = state.running.lock().unwrap().clone();
    for g in &mut games {
        g.stats = stats.get(&g.id).cloned().unwrap_or_default();
        g.running = running.contains(&g.id);
    }
    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    let cfg = state.config();
    let mut machines: BTreeMap<String, MachineInfo> = BTreeMap::new();
    for g in &games {
        let m = machines.entry(g.family.clone()).or_insert_with(|| MachineInfo {
            id: g.family.clone(),
            name: g.family_name.clone(),
            count: 0,
            boards: Vec::new(),
            hidden: cfg.hidden_tabs.contains(&g.family),
        });
        m.count += 1;
        if !m.boards.iter().any(|b| b.0 == g.board) {
            m.boards.push((g.board.clone(), g.board_name.clone()));
        }
    }
    let mut machines: Vec<MachineInfo> = machines.into_values().collect();
    for m in &mut machines {
        m.boards.sort();
    }
    machines.sort_by_key(|m| {
        let pos = cfg.tab_order.iter().position(|t| *t == m.id).unwrap_or(usize::MAX);
        (pos, m.name.to_lowercase())
    });
    *state.games.lock().unwrap() = games.iter().map(|g| (g.id.clone(), g.clone())).collect();
    Library { machines, folders, added: cfg.games, games, data_dir: state.data.to_string_lossy().into_owned() }
}

#[tauri::command]
fn get_global(state: State<AppState>) -> IniMap {
    state.global()
}

/// The whole global layer: absent keys are "use each game's setting".
#[tauri::command]
fn set_global(state: State<AppState>, values: IniMap) -> Result<(), String> {
    let mut doc = IniDoc::with_header(&[
        "# PortBox global settings: each key here wins over every game's own settings.ini.",
        "# Plain sections are for every machine; [<machine>/<section>] for one machine's (neogeo, nes, cps) or board's (cps2).",
        "# A key left out lets each game use its own. Written by PortBox's GLOBAL SETTINGS page.",
    ]);
    for (section, keys) in &values {
        for (k, v) in keys {
            if !v.is_empty() {
                doc.set(section, k, v);
            }
        }
    }
    doc.save(&state.data.join("global.ini")).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_game_settings(state: State<AppState>, id: String) -> Result<IniMap, String> {
    let g = state.game(&id)?;
    Ok(IniDoc::load(&g.exe.with_file_name("settings.ini")).to_map())
}

/// Change some of a game's own settings (a value of "" removes the key: the port's default).
#[tauri::command]
fn set_game_settings(state: State<AppState>, id: String, values: IniMap) -> Result<(), String> {
    if state.running.lock().unwrap().contains(&id) {
        return Err("The game is running: change its settings in its ESC menu, or after it quits.".into());
    }
    let g = state.game(&id)?;
    let path = g.exe.with_file_name("settings.ini");
    let mut doc = IniDoc::load(&path);
    for (section, keys) in &values {
        for (k, v) in keys {
            if v.is_empty() {
                doc.remove(section, k);
            } else {
                doc.set(section, k, v);
            }
        }
    }
    doc.save(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_favorite(state: State<AppState>, id: String) -> bool {
    let _g = state.lock.lock().unwrap();
    let mut stats = state.stats();
    let s = stats.entry(id).or_default();
    s.favorite = !s.favorite;
    let fav = s.favorite;
    state.save_stats(&stats);
    fav
}

#[tauri::command]
fn open_folder(state: State<AppState>, id: Option<String>, path: Option<String>) -> Result<(), String> {
    let dir = match (id, path) {
        (Some(id), _) => state.game(&id)?.exe.parent().map(Path::to_path_buf).unwrap_or_default(),
        (None, Some(p)) => PathBuf::from(p),
        (None, None) => state.data.clone(),
    };
    Command::new("explorer").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Added {
    kind: String,
    path: String,
    counts: BTreeMap<String, usize>,
    names: BTreeMap<String, String>,
}

/// Add a folder: a game (either layout) is added on its own; any other folder is added as a ports folder, its games
/// sorted into machines by their programs. A folder with no port in it is refused.
#[tauri::command]
fn add_path(state: State<AppState>, path: String) -> Result<Added, String> {
    let p = PathBuf::from(path.trim().trim_matches('"'));
    if !p.is_dir() {
        return Err(format!("{} is not a folder", p.display()));
    }
    let p = p.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(p);
    let key = p.to_string_lossy().into_owned();
    let mut cfg = state.config();
    let mut counts = BTreeMap::new();
    let mut names = BTreeMap::new();
    if port_exe(&p).is_some() {
        let m = machine_of(&port_exe(&p).unwrap());
        counts.insert(m.family.clone(), 1);
        names.insert(m.family, m.family_name);
        if !cfg.games.iter().any(|g| g.eq_ignore_ascii_case(&key)) {
            cfg.games.push(key.clone());
        }
        state.save_config(&cfg)?;
        return Ok(Added { kind: "game".into(), path: key, counts, names });
    }
    let found = find_games(&p);
    if found.is_empty() {
        return Err(format!("No ports in {}: a port is a folder with a *Port.exe in it, in Release\\ or in b\\Release\\, or a PC Engine port (pce-dragdrop-port.json).", p.display()));
    }
    for d in &found {
        if let Some(exe) = port_exe(d) {
            let m = machine_of(&exe);
            *counts.entry(m.family.clone()).or_insert(0) += 1;
            names.insert(m.family, m.family_name);
        }
    }
    if !cfg.ports_dirs.iter().any(|g| g.eq_ignore_ascii_case(&key)) {
        cfg.ports_dirs.push(key.clone());
    }
    state.save_config(&cfg)?;
    recover_in(&found);
    Ok(Added { kind: "ports".into(), path: key, counts, names })
}

#[tauri::command]
fn remove_path(state: State<AppState>, path: String) -> Result<(), String> {
    let mut cfg = state.config();
    cfg.ports_dirs.retain(|p| !p.eq_ignore_ascii_case(&path));
    cfg.games.retain(|p| !p.eq_ignore_ascii_case(&path));
    state.save_config(&cfg)
}

#[tauri::command]
fn set_tabs(state: State<AppState>, order: Vec<String>, hidden: Vec<String>) -> Result<(), String> {
    let mut cfg = state.config();
    cfg.tab_order = order;
    cfg.hidden_tabs = hidden;
    state.save_config(&cfg)
}

#[tauri::command]
async fn pick_folder(app: tauri::AppHandle, title: String) -> Option<String> {
    app.dialog().file().set_title(title).blocking_pick_folder().and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned())
}

/// Choose a picture for a game's tile; it is copied to data/titlescreens/<machine>/<folder>.<ext>.
#[tauri::command]
async fn pick_title_image(app: tauri::AppHandle, id: String) -> Result<bool, String> {
    let state = app.state::<AppState>();
    let g = state.game(&id)?;
    let Some(file) = app
        .dialog()
        .file()
        .set_title(format!("Title screen for {}", g.title))
        .add_filter("Pictures", &IMAGE_EXTS)
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(false);
    };
    let ext = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
    let dir = state.data.join("titlescreens").join(&g.family);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for old in IMAGE_EXTS {
        let _ = fs::remove_file(dir.join(format!("{}.{old}", g.folder)));
    }
    fs::copy(&file, dir.join(format!("{}.{ext}", g.folder))).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
fn launch(app: tauri::AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let g = state.game(&id)?;
    if !state.running.lock().unwrap().insert(id.clone()) {
        return Err(format!("{} is already running", g.title));
    }
    let fail = |state: &State<AppState>, msg: String| {
        state.running.lock().unwrap().remove(&id);
        Err(msg)
    };
    if !g.exe.is_file() {
        return fail(&state, format!("{} is gone", g.exe.display()));
    }
    let dir = g.exe.parent().unwrap().to_path_buf();
    let settings = dir.join("settings.ini");
    restore_overrides(&settings); // a launch that never finished
    if let Err(e) = apply_overrides(&settings, &global_for(&state.global(), &g.family, &g.board)) {
        return fail(&state, e);
    }

    let mut cmd = if is_pce_marker(&g.exe) {
        match pce_command(&dir) {
            Ok(c) => c,
            Err(e) => {
                restore_overrides(&settings);
                return fail(&state, e);
            }
        }
    } else {
        Command::new(&g.exe)
    };
    cmd.current_dir(&dir).stdin(Stdio::null());
    match fs::File::create(dir.join("launcher-last-run.log")).and_then(|f| Ok((f.try_clone()?, f))) {
        Ok((out, err)) => {
            cmd.stdout(out).stderr(err);
        }
        Err(_) => {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: the port's console stays hidden; its output goes to the log
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            restore_overrides(&settings);
            return fail(&state, format!("cannot start {}: {e}", g.exe.display()));
        }
    };
    let started = now();
    {
        let _l = state.lock.lock().unwrap();
        let mut stats = state.stats();
        let s = stats.entry(id.clone()).or_default();
        s.play_count += 1;
        s.last_played = started;
        state.save_stats(&stats);
    }
    let _ = app.emit("game-started", &id);
    std::thread::spawn(move || {
        let status = child.wait();
        restore_overrides(&settings);
        let state = app.state::<AppState>();
        {
            let _l = state.lock.lock().unwrap();
            let mut stats = state.stats();
            stats.entry(id.clone()).or_default().playtime_secs += now().saturating_sub(started);
            state.save_stats(&stats);
        }
        state.running.lock().unwrap().remove(&id);
        let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
        let _ = app.emit("game-exited", serde_json::json!({ "id": id, "code": code }));
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    });
    Ok(())
}

/// Restore files left by launches that never finished (PortBox closed or crashed while a game ran).
fn recover_in(dirs: &[PathBuf]) {
    for d in dirs {
        if let Some(exe) = port_exe(d) {
            let settings = exe.with_file_name("settings.ini");
            if settings.with_file_name(RESTORE_FILE).is_file() {
                restore_overrides(&settings);
            }
        }
    }
}

fn main() {
    let home = home_dir();
    let data = home.join("data");
    let _ = fs::create_dir_all(&data);
    if !data.join("portbox.json").is_file() {
        let _ = write_json(&data.join("portbox.json"), &default_config(&home));
    }
    let cfg: Config = read_json(&data.join("portbox.json"));
    let mut dirs: Vec<PathBuf> = cfg.games.iter().map(PathBuf::from).collect();
    for root in &cfg.ports_dirs {
        dirs.extend(find_games(Path::new(root)));
    }
    recover_in(&dirs);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { data, meta: Meta::load(), games: Mutex::new(HashMap::new()), running: Mutex::new(HashSet::new()), lock: Mutex::new(()) })
        // http://title.localhost/<game id>: the game's title screen
        .register_uri_scheme_protocol("title", |ctx, request| {
            let state = ctx.app_handle().state::<AppState>();
            let id = percent_decode(request.uri().path().trim_start_matches('/'));
            let path = state.games.lock().unwrap().get(&id).and_then(|g| g.image_path.clone());
            let data = path.as_ref().and_then(|p| fs::read(p).ok());
            let mime = match path.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
                Some("jpg") | Some("jpeg") => "image/jpeg",
                Some("webp") => "image/webp",
                _ => "image/png",
            };
            match data {
                Some(d) => tauri::http::Response::builder().header("Content-Type", mime).header("Cache-Control", "max-age=86400").body(d).unwrap(),
                None => tauri::http::Response::builder().status(404).body(Vec::new()).unwrap(),
            }
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                let paths: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                let _ = window.emit("paths-dropped", paths);
            }
        })
        .invoke_handler(tauri::generate_handler![
            library,
            get_global,
            set_global,
            get_game_settings,
            set_game_settings,
            toggle_favorite,
            open_folder,
            add_path,
            remove_path,
            set_tabs,
            pick_folder,
            pick_title_image,
            launch
        ])
        .run(tauri::generate_context!())
        .expect("PortBox could not start");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cargo test -- --ignored --nocapture: how many of the real ports beside PortBox are known to meta.json.
    #[test]
    #[ignore]
    fn real_ports() {
        let meta = Meta::load();
        let home = std::env::current_dir().unwrap();
        for root in default_config(&home).ports_dirs {
            let (mut known, mut all) = (0, 0);
            for d in find_games(Path::new(&root)) {
                let m = machine_of(&port_exe(&d).unwrap());
                let folder = d.file_name().unwrap().to_string_lossy().into_owned();
                all += 1;
                if is_pce_marker(&port_exe(&d).unwrap()) {
                    let c = pce_command(&d).unwrap();
                    println!("  start: {:?} {:?}", c.get_program(), c.get_args().collect::<Vec<_>>());
                    println!("  title: {:?}", pce_rom_name(&port_exe(&d).unwrap()));
                }
                if meta.find(&m.family, &m.board, &folder).is_some() { known += 1 } else { println!("  unknown: {} {folder}", m.board) }
            }
            println!("{root}: {known}/{all}");
        }
    }

    #[test]
    fn scopes() {
        let mut g = IniMap::new();
        g.entry("video".into()).or_default().insert("fullscreen".into(), "1".into());
        g.entry("cps/input.p1".into()).or_default().insert("key.B1".into(), "4".into());
        g.entry("cps2/board".into()).or_default().insert("fast_timing".into(), "1".into());
        g.entry("neogeo/dips".into()).or_default().insert("region".into(), "1".into());
        let cps3 = global_for(&g, "cps", "cps3");
        assert_eq!(cps3["video"]["fullscreen"], "1");
        assert_eq!(cps3["input.p1"]["key.B1"], "4");
        assert!(!cps3.contains_key("board") && !cps3.contains_key("dips"));
        assert_eq!(global_for(&g, "cps", "cps2")["board"]["fast_timing"], "1");
        assert_eq!(global_for(&g, "neogeo", "neogeo")["dips"]["region"], "1");
        // PC Engine ports take only the shared settings that mean the same there.
        g.entry("video".into()).or_default().insert("aspect".into(), "1".into());
        g.entry("pce/input.p1".into()).or_default().insert("key.i".into(), "4".into());
        let pce = global_for(&g, "pce", "pce");
        assert_eq!(pce["video"]["fullscreen"], "1");
        assert!(!pce["video"].contains_key("aspect"));
        assert_eq!(pce["input.p1"]["key.i"], "4");
        assert_eq!(global_for(&g, "cps", "cps1")["video"]["aspect"], "1");
    }

    #[test]
    fn global_wins_then_game_values_come_back() {
        let dir = std::env::temp_dir().join(format!("pb-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let settings = dir.join("settings.ini");
        fs::write(&settings, "[video]\r\nfullscreen = 0      ; 0 window\r\nwindow_scale = 3\r\n\r\n[audio]\r\nvolume = 80\r\n").unwrap();
        let mut global = IniMap::new();
        global.entry("video".into()).or_default().insert("fullscreen".into(), "1".into());
        global.entry("audio".into()).or_default().insert("volume".into(), "50".into());
        global.entry("input.p1".into()).or_default().insert("key.A".into(), "4".into());
        apply_overrides(&settings, &global).unwrap();
        let during = IniDoc::load(&settings).to_map();
        assert_eq!(during["video"]["fullscreen"], "1");
        assert_eq!(during["audio"]["volume"], "50");
        assert_eq!(during["input.p1"]["key.A"], "4");
        let mut doc = IniDoc::load(&settings);
        doc.set("audio", "volume", "70");
        doc.save(&settings).unwrap();
        restore_overrides(&settings);
        let after = IniDoc::load(&settings).to_map();
        assert_eq!(after["video"]["fullscreen"], "0");
        assert_eq!(after["audio"]["volume"], "70");
        assert!(after.get("input.p1").map_or(true, |s| !s.contains_key("key.A")));
        assert!(!dir.join(RESTORE_FILE).exists());
        let _ = fs::remove_dir_all(dir);
    }
}
