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
mod origin;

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
#[derive(Serialize, Deserialize, Clone)]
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
    /// PC Ports: any program, added by picking its .exe.
    #[serde(default)]
    pc_games: Vec<PcGame>,
    /// Ports in the ports folders that were removed from PortBox (their folders; nothing was deleted).
    #[serde(default)]
    removed_games: Vec<String>,
    /// How strongly the green play button shows on a tile under the mouse, 0-100 (%). Only set in this file.
    #[serde(default = "default_play_button_opacity")]
    play_button_opacity: u8,
    /// What shows beside a picture that is narrower than its tile (a vertical game's): a CSS colour ("#000000",
    /// "rgb(20,20,20)") or "blur" (the picture itself, blurred and darkened). Only set in this file.
    #[serde(default = "default_image_fill")]
    image_fill: String,
    /// The colours of PortBox: PortBox, Obsidian, Cobalt, Emerald, Amber, Crimson, Gold or Silver (Global Settings ›
    /// PortBox › Appearance; ui/app.js THEMES).
    #[serde(default = "default_theme")]
    theme: String,
    /// Cards folded shut on the settings pane, by card id (Global Settings; ui/app.js renderSettings).
    #[serde(default)]
    folded_sections: Vec<String>,
}

fn default_theme() -> String {
    "PortBox".into()
}

fn default_image_fill() -> String {
    "#000000".into()
}

fn default_play_button_opacity() -> u8 {
    60
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ports_dirs: Vec::new(),
            games: Vec::new(),
            tab_order: Vec::new(),
            hidden_tabs: Vec::new(),
            pc_games: Vec::new(),
            removed_games: Vec::new(),
            play_button_opacity: default_play_button_opacity(),
            image_fill: default_image_fill(),
            theme: default_theme(),
            folded_sections: Vec::new(),
        }
    }
}

/// A game of the PC Ports tab. PortBox knows nothing of it but what is here, so all of it can be edited.
#[derive(Serialize, Deserialize, Clone, Default)]
struct PcGame {
    exe: String,
    #[serde(default)]
    args: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    year: String,
    #[serde(default)]
    developer: String,
    #[serde(default)]
    genre: String,
    #[serde(default)]
    series: String,
}

/// A PC game's id ("pc/<hash of its program's path>"), kept when it is renamed.
fn pc_key(exe: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in exe.to_lowercase().replace('/', "\\").bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

/// A name for a program: its folder's, unless that folder is only a build or platform folder (bin, x64, Win64...).
fn pc_default_title(exe: &Path) -> String {
    const GENERIC: [&str; 12] = ["bin", "bin64", "binaries", "win64", "win32", "x64", "x86", "release", "debug", "build", "game", "windows"];
    let mut dir = exe.parent();
    while let Some(d) = dir {
        let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.is_empty() {
            break;
        }
        if !GENERIC.contains(&name.to_lowercase().as_str()) {
            return name;
        }
        dir = d.parent();
    }
    exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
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
    /// PC Ports: the program and its launch options.
    program: String,
    args: String,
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
    removed: Vec<String>,
    games: Vec<Game>,
    data_dir: String,
    play_button_opacity: u8,
    image_fill: String,
    theme: String,
    folded_sections: Vec<String>,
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

/// The picture in a folder's own `.titlescreen` subfolder, whatever it is called (the newest when there are several).
fn own_titlescreen(dir: &Path) -> Option<PathBuf> {
    let rd = fs::read_dir(dir.join(".titlescreen")).ok()?;
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension().map_or(false, |e| IMAGE_EXTS.contains(&e.to_string_lossy().to_lowercase().as_str()))
        })
        .max_by(|a, b| mtime(a).cmp(&mtime(b)).then_with(|| b.cmp(a)))
}

fn title_image(data: &Path, family: &str, dir: &Path, folder: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for ext in IMAGE_EXTS {
        candidates.push(data.join("titlescreens").join(family).join(format!("{folder}.{ext}")));
    }
    // A picture chosen in PortBox (above) wins; then the port's own `<port>\.titlescreen\`.
    if let Some(own) = own_titlescreen(dir) {
        candidates.push(own);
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
    let named = dragdrop_marker(dir).and_then(|m| pce_rom_name(&m)).unwrap_or_else(|| folder.clone());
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
        program: String::new(),
        args: String::new(),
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
/// The `<machine>-dragdrop-port.json` a drag-and-drop script leaves in a port it makes (pcenginerecomp, segagenesisrecomp).
fn dragdrop_marker(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.is_file() && p.file_name().map_or(false, |n| n.to_string_lossy().to_lowercase().ends_with("-dragdrop-port.json"))
    })
}

/// The arguments a port's own Play.bat gives its program (`GenesisPort.exe rom.bin %*` gives `rom.bin`), if it has one;
/// else `rom.bin` when that lies beside the program (a Genesis port needs its ROM named).
fn port_args(game_dir: &Path, exe: &Path) -> Option<String> {
    let name = exe.file_name()?.to_string_lossy().to_lowercase();
    let from_bat = fs::read_to_string(game_dir.join("Play.bat")).ok().and_then(|bat| {
        bat.lines().find_map(|line| {
            let low = line.to_lowercase();
            let at = low.find(&name)? + name.len();
            let rest = &line[at..];
            let end = ["%*", ">", "\"", "&", "|"].iter().filter_map(|t| rest.find(t)).min().unwrap_or(rest.len());
            Some(rest[..end].trim().to_string())
        })
    });
    match from_bat {
        Some(a) => Some(a).filter(|a| !a.is_empty()),
        None => exe.with_file_name("rom.bin").is_file().then(|| "rom.bin".to_string()),
    }
}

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

fn make_pc_game(state: &AppState, pc: &PcGame) -> Game {
    let exe = PathBuf::from(&pc.exe);
    let key = pc_key(&pc.exe);
    let id = format!("pc/{key}");
    let title = if pc.title.trim().is_empty() { pc_default_title(&exe) } else { pc.title.trim().to_string() };
    // A picture chosen in PortBox wins; then a `.titlescreen` folder in the program's folder or the two above it
    // (a game's root, when its program sits in bin\ or Binaries\Win64\).
    let image_path = IMAGE_EXTS
        .iter()
        .map(|e| state.data.join("titlescreens").join("pc").join(format!("{key}.{e}")))
        .find(|p| p.is_file())
        .or_else(|| exe.parent().and_then(|d| d.ancestors().take(3).find_map(own_titlescreen)));
    Game {
        image: image_path.as_ref().map(|p| format!("{}?v={}", urlencode(&id), mtime(p))),
        full_title: title.clone(),
        title,
        set: String::new(),
        year: pc.year.clone(),
        developer: if pc.developer.is_empty() { "Unknown".into() } else { pc.developer.clone() },
        genre: if pc.genre.is_empty() { "Other".into() } else { pc.genre.clone() },
        series: pc.series.clone(),
        has_settings: false,
        program: pc.exe.clone(),
        args: pc.args.clone(),
        dir: exe.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        family: "pc".into(),
        family_name: "PC Ports".into(),
        board: "pc".into(),
        board_name: "PC".into(),
        added: true,
        running: false,
        stats: Stats::default(),
        folder: key,
        id,
        exe,
        image_path,
    }
}

fn scan(state: &AppState) -> (Vec<Game>, Vec<FolderInfo>) {
    let cfg = state.config();
    let mut games: Vec<Game> = cfg.pc_games.iter().map(|pc| make_pc_game(state, pc)).collect();
    let mut seen: HashSet<String> = games.iter().map(|g| g.id.clone()).collect();
    for g in &cfg.games {
        if let Some(game) = make_game(state, Path::new(g), true) {
            if seen.insert(game.id.clone()) {
                games.push(game);
            }
        }
    }
    let mut folders = Vec::new();
    let removed = |d: &Path| cfg.removed_games.iter().any(|r| Path::new(r) == d || r.eq_ignore_ascii_case(&d.to_string_lossy()));
    for root in &cfg.ports_dirs {
        let p = Path::new(root);
        let mut counts = BTreeMap::new();
        for dir in find_games(p) {
            if removed(&dir) {
                continue;
            }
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
    Library {
        machines,
        folders,
        added: cfg.games,
        removed: cfg.removed_games,
        games,
        data_dir: state.data.to_string_lossy().into_owned(),
        play_button_opacity: cfg.play_button_opacity.min(100),
        image_fill: cfg.image_fill,
        theme: cfg.theme,
        folded_sections: cfg.folded_sections,
    }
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
    if g.family == "pc" {
        return Ok(IniMap::new()); // a PC game's settings are its own business
    }
    Ok(IniDoc::load(&g.exe.with_file_name("settings.ini")).to_map())
}

/// Change some of a game's own settings (a value of "" removes the key: the port's default).
#[tauri::command]
fn set_game_settings(state: State<AppState>, id: String, values: IniMap) -> Result<(), String> {
    if state.running.lock().unwrap().contains(&id) {
        return Err("The game is running: change its settings in its ESC menu, or after it quits.".into());
    }
    let g = state.game(&id)?;
    if g.family == "pc" {
        return Err("PC games keep their own settings.".into());
    }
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
    let mut p = PathBuf::from(path.trim().trim_matches('"'));
    let is_exe = p.is_file() && p.extension().map_or(false, |e| e.eq_ignore_ascii_case("exe"));
    if is_exe {
        // A port's own program stands for its folder (also from Release\ or b\Release\); any other program is a PC game.
        let up = |d: &Path, name: &str| d.file_name().map_or(false, |n| n.to_string_lossy().eq_ignore_ascii_case(name));
        let mut dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
        if up(&dir, "Release") {
            dir = dir.parent().map(Path::to_path_buf).unwrap_or_default();
            if up(&dir, "b") {
                dir = dir.parent().map(Path::to_path_buf).unwrap_or_default();
            }
        }
        if port_exe(&dir).map_or(false, |e| e == p) {
            p = dir;
        } else {
            return add_pc(&state, &p);
        }
    }
    if !p.is_dir() {
        return Err(format!("{} is not a folder or a program", p.display()));
    }
    let p = p.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(p);
    let key = p.to_string_lossy().into_owned();
    let mut cfg = state.config();
    // Adding a folder again brings back the games in it that were removed from PortBox.
    let under = format!("{}\\", key.trim_end_matches('\\').to_lowercase());
    cfg.removed_games.retain(|r| {
        let r = r.to_lowercase();
        r != key.to_lowercase() && !r.starts_with(&under)
    });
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

fn add_pc(state: &AppState, exe: &Path) -> Result<Added, String> {
    let exe = exe.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(exe.to_path_buf());
    let key = exe.to_string_lossy().into_owned();
    let mut cfg = state.config();
    if !cfg.pc_games.iter().any(|g| g.exe.eq_ignore_ascii_case(&key)) {
        // Its original machine, when what lies beside it tells (the Platform field; the user can change it).
        let developer = origin::detect(&exe).map(|o| o.machine).unwrap_or_default();
        cfg.pc_games.push(PcGame { exe: key.clone(), developer, ..Default::default() });
    }
    state.save_config(&cfg)?;
    Ok(Added {
        kind: "pc".into(),
        path: key,
        counts: BTreeMap::from([("pc".to_string(), 1)]),
        names: BTreeMap::from([("pc".to_string(), "PC Ports".to_string())]),
    })
}

/// Choose a program for the PC Ports tab.
#[tauri::command]
async fn pick_exe(app: tauri::AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .set_title("Choose a game's program")
        .add_filter("Programs", &["exe"])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

/// Change what PortBox knows of a PC game (title, year, developer, genre, series, launch options); "" is the default.
#[tauri::command]
fn set_pc_game(state: State<AppState>, id: String, info: PcGame) -> Result<(), String> {
    let mut cfg = state.config();
    let g = cfg.pc_games.iter_mut().find(|g| format!("pc/{}", pc_key(&g.exe)) == id).ok_or("no such PC game")?;
    *g = PcGame { exe: g.exe.clone(), ..info };
    state.save_config(&cfg)
}

/// Guess a PC game's original machine from what lies beside its program (the properties pane's Detect).
#[tauri::command]
fn detect_origin(state: State<AppState>, id: String) -> Result<Option<origin::Origin>, String> {
    let cfg = state.config();
    let g = cfg.pc_games.iter().find(|g| format!("pc/{}", pc_key(&g.exe)) == id).ok_or("no such PC game")?;
    Ok(origin::detect(Path::new(&g.exe)))
}

/// Take a PC game out of PortBox (its program and files stay).
#[tauri::command]
fn remove_pc_game(state: State<AppState>, id: String) -> Result<(), String> {
    let mut cfg = state.config();
    cfg.pc_games.retain(|g| format!("pc/{}", pc_key(&g.exe)) != id);
    state.save_config(&cfg)
}

/// Take a game out of PortBox; no file is touched. A PC game or a game added on its own is forgotten; a port found in a
/// ports folder is listed in removed_games, so the scan passes it by (Global Settings › Ports & Games can bring it back).
#[tauri::command]
fn remove_game(state: State<AppState>, id: String) -> Result<(), String> {
    if state.running.lock().unwrap().contains(&id) {
        return Err("The game is running: remove it after it quits.".into());
    }
    let g = state.game(&id)?;
    let mut cfg = state.config();
    if g.family == "pc" {
        cfg.pc_games.retain(|p| format!("pc/{}", pc_key(&p.exe)) != id);
    } else if g.added {
        cfg.games.retain(|p| !p.eq_ignore_ascii_case(&g.dir));
    } else if !cfg.removed_games.iter().any(|r| r.eq_ignore_ascii_case(&g.dir)) {
        cfg.removed_games.push(g.dir.clone());
    }
    state.save_config(&cfg)
}

// ---------------------------------------------------------------------------------------------------- export / import

/// What an export holds: everything of PortBox's own in data\ (not backups\), and the library's view choices the UI
/// keeps in its page storage (ui-prefs.json).
const DATA_FILES: [&str; 3] = ["portbox.json", "library.json", "global.ini"];
const UI_PREFS: &str = "ui-prefs.json";
const EXPORT_NOTE: &str = "portbox-export.json";

/// "2026-12-14" for a Unix time (days to a civil date, after Howard Hinnant).
fn date_of(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                files_under(&p, out);
            } else {
                out.push(p);
            }
        }
    }
}

/// Write PortBox's data to a .zip: data\'s files and title screens, and `ui_prefs` (the UI's own choices) as ui-prefs.json.
fn write_export(data: &Path, ui_prefs: &str, to: &Path) -> Result<usize, String> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let file = fs::File::create(to).map_err(|e| err(&e))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut put = |name: &str, bytes: &[u8]| -> Result<(), String> {
        zip.start_file(name, opts).map_err(|e| err(&e))?;
        zip.write_all(bytes).map_err(|e| err(&e))
    };
    let note = serde_json::json!({ "app": "PortBox", "format": 1, "exported": now(), "from": data.to_string_lossy() });
    put(EXPORT_NOTE, serde_json::to_string_pretty(&note).unwrap().as_bytes())?;
    let mut n = 0;
    for name in DATA_FILES {
        if let Ok(bytes) = fs::read(data.join(name)) {
            put(name, &bytes)?;
            n += 1;
        }
    }
    let mut pics = Vec::new();
    files_under(&data.join("titlescreens"), &mut pics);
    for p in pics {
        let rel = p.strip_prefix(data).map_err(|e| err(&e))?.to_string_lossy().replace('\\', "/");
        put(&rel, &fs::read(&p).map_err(|e| err(&e))?)?;
        n += 1;
    }
    if !ui_prefs.trim().is_empty() {
        put(UI_PREFS, ui_prefs.as_bytes())?;
    }
    zip.finish().map_err(|e| err(&e))?;
    Ok(n)
}

/// Replace PortBox's data with an export's. What is there now is first copied to data\backups\<time>\. Only PortBox's
/// own files are taken from the .zip (anything else in it, or a path leading out of data\, is refused). Returns the
/// UI's choices from the export, if it has them, and the backup folder.
fn read_import(data: &Path, from: &Path) -> Result<(Option<String>, PathBuf), String> {
    use std::io::Read;
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let mut zip = zip::ZipArchive::new(fs::File::open(from).map_err(|e| err(&e))?).map_err(|e| format!("not a PortBox export: {e}"))?;
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| err(&e))?;
        if f.is_dir() {
            continue;
        }
        let name = f.enclosed_name().ok_or("the export holds a path outside its folder")?.to_string_lossy().replace('\\', "/");
        let ours = DATA_FILES.contains(&name.as_str()) || name == UI_PREFS || name == EXPORT_NOTE
            || (name.starts_with("titlescreens/") && !name.contains(".."));
        if !ours {
            return Err(format!("{} is not a PortBox export: it holds {name}", from.display()));
        }
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).map_err(|e| err(&e))?;
        entries.push((name, bytes));
    }
    if !entries.iter().any(|(n, _)| n == "portbox.json") {
        return Err(format!("{} is not a PortBox export: it has no portbox.json", from.display()));
    }
    serde_json::from_slice::<Config>(&entries.iter().find(|(n, _)| n == "portbox.json").unwrap().1)
        .map_err(|e| format!("its portbox.json cannot be read: {e}"))?;

    // Keep what is there now.
    let backup = data.join("backups").join(format!("{}-{}", date_of(now()), now()));
    fs::create_dir_all(&backup).map_err(|e| err(&e))?;
    for name in DATA_FILES {
        if data.join(name).is_file() {
            fs::copy(data.join(name), backup.join(name)).map_err(|e| err(&e))?;
        }
    }
    let mut pics = Vec::new();
    files_under(&data.join("titlescreens"), &mut pics);
    for p in &pics {
        let to = backup.join(p.strip_prefix(data).unwrap());
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| err(&e))?;
        fs::copy(p, to).map_err(|e| err(&e))?;
    }

    // Then take the export's in their place.
    for name in DATA_FILES {
        let _ = fs::remove_file(data.join(name));
    }
    let _ = fs::remove_dir_all(data.join("titlescreens"));
    let mut ui = None;
    for (name, bytes) in entries {
        if name == UI_PREFS {
            ui = Some(String::from_utf8_lossy(&bytes).into_owned());
            continue;
        }
        if name == EXPORT_NOTE {
            continue;
        }
        let to = data.join(&name);
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| err(&e))?;
        fs::write(&to, bytes).map_err(|e| err(&e))?;
    }
    Ok((ui, backup))
}

/// Save PortBox's data as one .zip, where the user chooses. `ui_prefs`: the UI's own choices, carried along.
#[tauri::command]
async fn export_data(app: tauri::AppHandle, ui_prefs: String) -> Result<Option<String>, String> {
    let state = app.state::<AppState>();
    let Some(to) = app
        .dialog()
        .file()
        .set_title("Export PortBox's data")
        .set_file_name(format!("PortBox-data-{}.zip", date_of(now())))
        .add_filter("PortBox data", &["zip"])
        .blocking_save_file()
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(None);
    };
    let n = write_export(&state.data, &ui_prefs, &to)?;
    Ok(Some(format!("{} ({n} files)", to.display())))
}

#[derive(Serialize)]
struct Imported {
    ui_prefs: Option<String>,
    backup: String,
}

/// Take PortBox's data from an export (.zip) the user chooses; what was there is kept in data\backups\.
#[tauri::command]
async fn import_data(app: tauri::AppHandle) -> Result<Option<Imported>, String> {
    let state = app.state::<AppState>();
    if !state.running.lock().unwrap().is_empty() {
        return Err("A game is running: import after it quits.".into());
    }
    let Some(from) = app
        .dialog()
        .file()
        .set_title("Import PortBox's data")
        .add_filter("PortBox data", &["zip"])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
    else {
        return Ok(None);
    };
    let _l = state.lock.lock().unwrap();
    let (ui_prefs, backup) = read_import(&state.data, &from)?;
    Ok(Some(Imported { ui_prefs, backup: backup.to_string_lossy().into_owned() }))
}

/// Choose PortBox's colours (Global Settings › PortBox › Appearance).
#[tauri::command]
fn set_theme(state: State<AppState>, theme: String) -> Result<(), String> {
    let mut cfg = state.config();
    cfg.theme = theme;
    state.save_config(&cfg)
}

/// Remember which cards on the settings pane are folded shut (by card id).
#[tauri::command]
fn set_folded(state: State<AppState>, sections: Vec<String>) -> Result<(), String> {
    let mut cfg = state.config();
    cfg.folded_sections = sections;
    state.save_config(&cfg)
}

/// Bring back a port removed from PortBox.
#[tauri::command]
fn restore_game(state: State<AppState>, dir: String) -> Result<(), String> {
    let mut cfg = state.config();
    cfg.removed_games.retain(|r| !r.eq_ignore_ascii_case(&dir));
    state.save_config(&cfg)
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
    let is_pc = g.family == "pc"; // a PC game's files are its own: no settings layer, no log
    if is_pc {
        let mut cmd = Command::new(&g.exe);
        cmd.current_dir(&dir);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            if !g.args.trim().is_empty() {
                cmd.raw_arg(g.args.trim()); // as typed, quotes and all
            }
        }
        return match cmd.spawn() {
            Ok(child) => {
                watch(app, &state, id, child, None);
                Ok(())
            }
            Err(e) => fail(&state, format!("cannot start {}: {e}", g.exe.display())),
        };
    }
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
        let mut c = Command::new(&g.exe);
        if let Some(args) = port_args(Path::new(&g.dir), &g.exe) {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.raw_arg(args);
            }
        }
        c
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
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            restore_overrides(&settings);
            return fail(&state, format!("cannot start {}: {e}", g.exe.display()));
        }
    };
    watch(app, &state, id, child, Some(settings));
    Ok(())
}

/// Count the play, then wait for the game to quit: put the game's own settings back (`settings`), add the play time and
/// bring PortBox back.
fn watch(app: tauri::AppHandle, state: &State<AppState>, id: String, mut child: std::process::Child, settings: Option<PathBuf>) {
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
        if let Some(settings) = &settings {
            restore_overrides(settings);
        }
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
    // Written back so a setting added in a newer PortBox (play_button_opacity...) shows in the file, to be edited there.
    let _ = write_json(&data.join("portbox.json"), &cfg);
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
            pick_exe,
            set_pc_game,
            remove_pc_game,
            remove_game,
            restore_game,
            set_theme,
            set_folded,
            detect_origin,
            export_data,
            import_data,
            launch
        ])
        .run(tauri::generate_context!())
        .expect("PortBox could not start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_titlescreen_folder() {
        let root = std::env::temp_dir().join(format!("pb-own-title-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let data = root.join("data");
        let port = root.join("ports").join("Some Game (USA)");
        fs::create_dir_all(port.join(".titlescreen")).unwrap();
        assert_eq!(title_image(&data, "snes", &port, "Some Game (USA)"), None);
        fs::write(port.join(".titlescreen").join("notes.txt"), b"x").unwrap();
        fs::write(port.join(".titlescreen").join("shot.PNG"), b"png").unwrap();
        assert_eq!(title_image(&data, "snes", &port, "Some Game (USA)"), Some(port.join(".titlescreen").join("shot.PNG")));
        // A picture chosen in PortBox still wins.
        fs::create_dir_all(data.join("titlescreens").join("snes")).unwrap();
        fs::write(data.join("titlescreens").join("snes").join("Some Game (USA).jpg"), b"jpg").unwrap();
        assert_eq!(title_image(&data, "snes", &port, "Some Game (USA)"), Some(data.join("titlescreens").join("snes").join("Some Game (USA).jpg")));
        // A PC game's root: the program may sit two folders down.
        let game = root.join("pc").join("Game");
        let bin = game.join("Binaries").join("Win64");
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(game.join(".titlescreen")).unwrap();
        fs::write(game.join(".titlescreen").join("title.webp"), b"webp").unwrap();
        assert_eq!(bin.ancestors().take(3).find_map(own_titlescreen), Some(game.join(".titlescreen").join("title.webp")));
        let _ = fs::remove_dir_all(&root);
    }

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
    fn play_bat_args() {
        let d = std::env::temp_dir().join(format!("pb-bat-{}", std::process::id()));
        let rel = d.join("b").join("Release");
        fs::create_dir_all(&rel).unwrap();
        let exe = rel.join("GenesisPort.exe");
        fs::write(&exe, b"").unwrap();
        assert_eq!(port_args(&d, &exe), None);
        fs::write(rel.join("rom.bin"), b"").unwrap();
        assert_eq!(port_args(&d, &exe).as_deref(), Some("rom.bin"));
        fs::write(d.join("Play.bat"), "@echo off\r\ncd /d \"%~dp0b\\Release\"\r\nstart \"\" /min cmd /c \".\\GenesisPort.exe rom.bin %* > console.log 2>&1\"\r\n").unwrap();
        assert_eq!(port_args(&d, &exe).as_deref(), Some("rom.bin"));
        fs::write(d.join("Play.bat"), "start \"\" \"%~dp0b\\Release\\GenesisPort.exe\" %*\r\n").unwrap();
        assert_eq!(port_args(&d, &exe), None);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn export_then_import() {
        let root = std::env::temp_dir().join(format!("pb-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (a, b) = (root.join("a"), root.join("b"));
        fs::create_dir_all(a.join("titlescreens").join("pc")).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("portbox.json"), r#"{"theme":"Amber","ports_dirs":["X:\\ports"]}"#).unwrap();
        fs::write(a.join("library.json"), r#"{"neogeo/x":{"favorite":true}}"#).unwrap();
        fs::write(a.join("titlescreens").join("pc").join("abc.png"), b"png").unwrap();
        fs::write(b.join("portbox.json"), r#"{"theme":"Cobalt"}"#).unwrap();
        fs::write(b.join("global.ini"), "[video]\nfullscreen = 1\n").unwrap();
        let zip = root.join("out.zip");
        assert_eq!(write_export(&a, r#"{"tile":300}"#, &zip).unwrap(), 3);
        let (ui, backup) = read_import(&b, &zip).unwrap();
        assert_eq!(ui.as_deref(), Some(r#"{"tile":300}"#));
        assert!(fs::read_to_string(b.join("portbox.json")).unwrap().contains("Amber"));
        assert!(b.join("titlescreens").join("pc").join("abc.png").is_file());
        assert!(!b.join("global.ini").exists(), "what the export lacks is not kept");
        assert!(fs::read_to_string(backup.join("portbox.json")).unwrap().contains("Cobalt"));
        assert!(backup.join("global.ini").is_file());
        // Not an export.
        fs::write(root.join("junk.zip"), b"nope").unwrap();
        assert!(read_import(&b, &root.join("junk.zip")).is_err());
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(1_797_206_400), "2026-12-14");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn pc_names() {
        assert_eq!(pc_default_title(Path::new(r"D:\Games\Celeste\Celeste.exe")), "Celeste");
        assert_eq!(pc_default_title(Path::new(r"D:\Games\Doom Eternal\bin\x64\DOOMEternalx64vk.exe")), "Doom Eternal");
        assert_eq!(pc_key(r"D:\Games\a.exe"), pc_key("d:/games/A.EXE"));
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

    /// The whole launch path with machine-scoped settings, as `launch` runs it: a global.ini like the Settings page
    /// writes, loaded the way `state.global()` loads it, then `global_for` + `apply_overrides` for one machine. The
    /// machine's scoped sections must reach the game's settings.ini, other machines' must not, and quitting restores.
    #[test]
    fn machine_scoped_settings_reach_the_game_at_launch() {
        let dir = std::env::temp_dir().join(format!("pb-scoped-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let global_ini = dir.join("global.ini");
        fs::write(&global_ini, "[nes/input.p1]\npad.A = button:2\nkey.Select = 56\n\n[snes/console]\nno_sprite_limit = 1\n\n[cps2/board]\nfast_timing = 1\n").unwrap();
        let global = IniDoc::load(&global_ini).to_map(); // exactly state.global()

        // A NES port's own settings.ini, holding values that differ from the global layer.
        let settings = dir.join("settings.ini");
        fs::write(&settings, "[input.p1]\npad.A = button:0\npad.B = button:1\nkey.Select = 229\n\n[console]\nno_sprite_limit = 0\n").unwrap();

        apply_overrides(&settings, &global_for(&global, "nes", "nes")).unwrap();
        let during = IniDoc::load(&settings).to_map();
        assert_eq!(during["input.p1"]["pad.A"], "button:2", "the machine's scoped binding reaches the game");
        assert_eq!(during["input.p1"]["key.Select"], "56");
        assert_eq!(during["input.p1"]["pad.B"], "button:1", "a key global leaves out keeps the game's own");
        assert_eq!(during["console"]["no_sprite_limit"], "0", "another machine's scoped section does not leak in");

        restore_overrides(&settings); // quitting
        let after = IniDoc::load(&settings).to_map();
        assert_eq!(after["input.p1"]["pad.A"], "button:0");
        assert_eq!(after["input.p1"]["key.Select"], "229");
        assert!(!dir.join(RESTORE_FILE).exists());
        let _ = fs::remove_dir_all(dir);
    }
}
