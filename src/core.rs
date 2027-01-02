//! What PortBox knows and does, without its window: scanning, the settings layer, starting games, export and import.
//!
//! Ports are found in the folders listed in Global Settings › Launcher (each scanned for `*Port.exe`, the program name
//! telling the machine) and in games added one by one; both layouts work, the recompiler's (`b/Release/`) and the one
//! Clean-Ports.ps1 leaves (the program in the game's folder).
//!
//! Settings are layered: a game's own setting (its settings.ini, as its ESC menu writes it) wins over one set in Global
//! Settings, and that one over the port's default (`port_wins`). global.ini holds the settings every machine shares in plain sections
//! (`[video]`) and a machine's own under its scope (`[neogeo/input.p1]`, `[cps2/board]`). The ports read only their own
//! settings.ini, so at launch the global values are written into it and the values they replaced are noted in
//! `settings.launcher-restore.json`; when the game quits those values are put back, except where the player changed the
//! setting in the game's menu meanwhile (that change is kept as the game's own, and noted in `settings.launcher-own.json`). A restore file left by a crash is
//! applied the next time PortBox starts.
use crate::ini::{same_value, IniDoc, IniMap};
use crate::machines::{self, find_games, is_pce_marker, machine_of, new_name, old_name, port_exe, shared_keys};
use crate::meta::{clean_title, Meta};
use crate::origin;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
/// What a port printed when it last ran, beside its program.
pub const LOG_FILE: &str = "launcher-last-run.log";
pub const RESTORE_FILE: &str = "settings.launcher-restore.json";
/// Beside a port: the settings the player chose for that game over the global ones (`own_settings`).
pub const OWN_FILE: &str = "settings.launcher-own.json";
pub const IMAGE_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

// ---------------------------------------------------------------------------------------------------- data

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Stats {
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub play_count: u32,
    #[serde(default)]
    pub last_played: u64,
    #[serde(default)]
    pub playtime_secs: u64,
}

/// data/portbox.json
#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    /// Folders scanned for ports.
    #[serde(default)]
    pub ports_dirs: Vec<String>,
    /// Single games added on their own.
    #[serde(default)]
    pub games: Vec<String>,
    /// The machine tabs, in this order (machines not listed follow, by name).
    #[serde(default)]
    pub tab_order: Vec<String>,
    /// Machine tabs not shown.
    #[serde(default)]
    pub hidden_tabs: Vec<String>,
    /// PC Ports: any program, added by picking its .exe.
    #[serde(default)]
    pub pc_games: Vec<PcGame>,
    /// Ports in the ports folders that were removed from PortBox (their folders; nothing was deleted).
    #[serde(default)]
    pub removed_games: Vec<String>,
    /// How strongly the play button shows on a tile under the mouse, 0-100 (%) (Global Settings › PortBox ›
    /// Appearance, in steps of 5; any value can be written here).
    #[serde(default = "default_play_button_opacity")]
    pub play_button_opacity: u8,
    /// What shows beside a picture that is narrower than its tile (a vertical game's): a CSS colour ("#000000",
    /// "rgb(20,20,20)") or "blur" (the picture itself, blurred and darkened). Only set in this file.
    #[serde(default = "default_image_fill")]
    pub image_fill: String,
    /// The colours of PortBox: PortBox, Obsidian, Cobalt, Emerald, Amber, Crimson, Gold or Silver (Global Settings ›
    /// PortBox › Appearance; src/theme.rs).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Cards folded shut on the settings pane, by card id (Global Settings; src/settings.rs).
    #[serde(default)]
    pub folded_sections: Vec<String>,
    /// Games shown under another tab than their machine's, by game id ("toaplan/twincobr" -> "pc"); set with a game's
    /// Platform… button. Only the tab changes: its settings stay its machine's.
    #[serde(default)]
    pub platform_moves: BTreeMap<String, String>,
    /// Names of tabs made with "New platform…" (tab id -> name).
    #[serde(default)]
    pub platform_names: BTreeMap<String, String>,
    /// Ports' details changed by hand, by game id: only what differs from what PortBox knows by itself.
    #[serde(default)]
    pub port_details: BTreeMap<String, Details>,
    /// Button settings global.ini held under their old names, with their values then, by section ("neogeo/input.p1"). Ports kept
    /// these as if they were their own (`migrate_global`, `defaults_of`).
    #[serde(default, skip_serializing_if = "IniMap::is_empty")]
    pub button_leftovers: IniMap,
    /// Lists of games with a name of their own ("To finish" -> game ids); a game can be in several.
    #[serde(default)]
    pub collections: BTreeMap<String, BTreeSet<String>>,
    /// Categories given another name than their own (tab id -> name).
    #[serde(default)]
    pub category_names: BTreeMap<String, String>,
    /// The size of PortBox's text and controls, in percent (Settings › PortBox › Appearance).
    #[serde(default = "default_text_size")]
    pub text_size: u16,
    /// The folder PortBox was in when it last started: what is listed here is looked for around the new one once it has moved.
    #[serde(default)]
    pub home: String,
}

/// What a tile and a panel say of a port. The platform here is only a name: which settings reach it does not change.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Details {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub year: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub platform: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub developer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub genre: String,
}
impl Details {
    pub fn fields(&self) -> [&String; 5] {
        [&self.title, &self.year, &self.platform, &self.developer, &self.genre]
    }
    pub fn fields_mut(&mut self) -> [&mut String; 5] {
        [&mut self.title, &mut self.year, &mut self.platform, &mut self.developer, &mut self.genre]
    }
}

pub fn default_theme() -> String {
    "PortBox".into()
}

pub fn default_image_fill() -> String {
    "#000000".into()
}

pub fn default_play_button_opacity() -> u8 {
    60
}

pub fn default_text_size() -> u16 {
    100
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
            platform_moves: BTreeMap::new(),
            platform_names: BTreeMap::new(),
            port_details: BTreeMap::new(),
            button_leftovers: IniMap::new(),
            collections: BTreeMap::new(),
            category_names: BTreeMap::new(),
            text_size: default_text_size(),
            home: String::new(),
        }
    }
}

/// A game of the PC Ports tab. PortBox knows nothing of it but what is here, so all of it can be edited.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct PcGame {
    pub exe: String,
    #[serde(default)]
    pub args: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub developer: String,
    #[serde(default)]
    pub genre: String,
}

/// A PC game's id ("pc/<hash of its program's path>"), kept when it is renamed.
pub fn pc_key(exe: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in exe.to_lowercase().replace('/', "\\").bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

/// A name for a program: its folder's, unless that folder is only a build or platform folder (bin, x64, Win64...).
pub fn pc_default_title(exe: &Path) -> String {
    // A shortcut or batch file lies anywhere, but is named after the game.
    if crate::pcrun::ending(exe) != "exe" {
        let n = exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        return n.strip_suffix(" - Shortcut").unwrap_or(&n).to_string();
    }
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

#[derive(Clone, Default)]
pub struct Game {
    pub id: String,
    pub folder: String,
    pub title: String,
    pub full_title: String,
    pub family: String,
    pub family_name: String,
    /// The library tab it is shown under: its family, unless moved (Config::platform_moves).
    pub tab: String,
    pub tab_name: String,
    pub board: String,
    pub board_name: String,
    /// The platform's name as shown: its board's, unless changed by hand.
    pub platform: String,
    /// A port's details before any change by hand, and whether there is one.
    pub own: Details,
    pub edited: bool,
    pub set: String,
    pub year: String,
    pub developer: String,
    pub genre: String,
    pub dir: String,
    pub added: bool,
    pub has_settings: bool,
    pub has_log: bool,
    pub running: bool,
    /// A PC game whose program is not where it was.
    pub missing: bool,
    /// When its folder (a PC game's program) came to this computer.
    pub since: u64,
    /// PC Ports: the program and its launch options.
    pub program: String,
    pub args: String,
    pub stats: Stats,
    pub exe: PathBuf,
    pub image_path: Option<PathBuf>,
}

#[derive(Default)]
pub struct MachineInfo {
    pub id: String,
    pub name: String,
    pub count: usize,
    pub boards: Vec<(String, String)>,
    pub hidden: bool,
}

#[derive(Default)]
pub struct FolderInfo {
    pub path: String,
    pub found: bool,
    pub counts: BTreeMap<String, usize>,
}

#[derive(Default)]
pub struct Library {
    /// What is missing from it, when library.json cannot be read.
    pub warning: Option<String>,
    /// The days there is a daily copy of, newest first.
    pub dailies: Vec<String>,
    /// The library tabs (games by `tab`).
    pub machines: Vec<MachineInfo>,
    pub folders: Vec<FolderInfo>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub games: Vec<Game>,
    pub data_dir: String,
    pub play_button_opacity: u8,
    pub image_fill: String,
    pub theme: String,
    pub folded_sections: Vec<String>,
    pub collections: BTreeMap<String, BTreeSet<String>>,
    pub text_size: u16,
    /// Records of ports that are not here now, and those of them that surely belong to a game that is (record, game).
    pub old: Vec<crate::saves::Old>,
    pub sure: Vec<(String, String)>,
}

/// The tab that holds every game, and the collections' (`*c:<name>`). No category's id has a star.
pub const ALL: &str = "*all";
pub const COLLECTION: &str = "*c:";

#[derive(Serialize, Deserialize)]
pub struct RestoreEntry {
    pub section: String,
    pub key: String,
    pub original: Option<String>,
    pub applied: String,
}

pub struct AppState {
    pub data: PathBuf,
    pub meta: Meta,
    pub games: Mutex<HashMap<String, Game>>,
    pub running: Mutex<HashSet<String>>,
    /// The programs of the games that run, and whether PortBox was told to close them.
    pub programs: Mutex<HashMap<String, (u32, bool)>>,
    pub lock: Mutex<()>,
    /// Tells the window what happened, from any thread.
    pub notify: Box<dyn Fn(Event) + Send + Sync>,
}

pub enum Event {
    Started,
    Exited { id: String, code: i32 },
    /// A game could not be closed.
    Failed(String),
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// PortBox's own folder: the program's, or the project's when it runs from `target/<profile>`.
pub fn home_dir() -> PathBuf {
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

/// A file of data\\, or its default when there is none. One that is there but cannot be read is an error, never the default:
/// whoever changes it would save that over what it holds.
pub fn read_json<T: for<'de> Deserialize<'de> + Default>(p: &Path) -> Result<T, String> {
    let name = p.file_name().unwrap_or_default().to_string_lossy();
    let text = match fs::read_to_string(p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) => return Err(format!("data\\{name} cannot be read: {e}.")),
    };
    // Some editors begin a file with a byte order mark.
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("data\\{name} has a mistake in it: {e}. PortBox changes nothing in it until it is mended."))
}

pub fn write_json<T: Serialize>(p: &Path, v: &T) -> Result<(), String> {
    let tmp = p.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&tmp, p).map_err(|e| e.to_string())
}

impl AppState {
    pub fn config(&self) -> Result<Config, String> {
        read_json(&self.data.join("portbox.json"))
    }
    pub fn save_config(&self, c: &Config) -> Result<(), String> {
        write_json(&self.data.join("portbox.json"), c)
    }
    pub fn stats(&self) -> Result<HashMap<String, Stats>, String> {
        read_json(&self.data.join("library.json"))
    }
    fn save_stats(&self, s: &HashMap<String, Stats>) {
        let _ = write_json(&self.data.join("library.json"), s);
    }
    pub fn global(&self) -> IniMap {
        IniDoc::load(&self.data.join("global.ini")).to_map()
    }
    pub fn game(&self, id: &str) -> Result<Game, String> {
        self.games.lock().unwrap().get(id).cloned().ok_or_else(|| format!("no such game: {id}"))
    }
}

/// First start: the `.local/ports` of every recompiler project beside this one.
pub fn default_config(home: &Path) -> Config {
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
pub fn own_titlescreen(dir: &Path) -> Option<PathBuf> {
    let rd = fs::read_dir(dir.join(".titlescreen")).ok()?;
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension().map_or(false, |e| IMAGE_EXTS.contains(&e.to_string_lossy().to_lowercase().as_str()))
        })
        .max_by(|a, b| mtime(a).cmp(&mtime(b)).then_with(|| b.cmp(a)))
}

/// A game folder's name as the Genesis and PC Engine drag-and-drop scripts spell it ("Air Diver (Japan)" ->
/// "Air-Diver-Japan"): whole, then cut at 40 characters as the Genesis one does.
fn dashed_names(folder: &str) -> Vec<String> {
    let words: Vec<&str> = folder.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let whole = words.join("-");
    if whole.is_empty() {
        return Vec::new();
    }
    let cut: String = whole.chars().take(40).collect();
    if cut == whole { vec![whole] } else { vec![whole, cut] }
}

pub fn title_image(data: &Path, family: &str, dir: &Path, folder: &str) -> Option<PathBuf> {
    // The port's own `<port>\.titlescreen\` wins; then the common folder.
    let mut candidates: Vec<PathBuf> = own_titlescreen(dir).into_iter().collect();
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
    // Last, a picture in the common folder named after the dashed folder the same game once had.
    for name in dashed_names(folder) {
        for ext in IMAGE_EXTS {
            candidates.push(data.join("titlescreens").join(family).join(format!("{name}.{ext}")));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// When a file or folder was made on this disk.
fn made(p: &Path) -> u64 {
    fs::metadata(p).and_then(|m| m.created()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

pub fn mtime(p: &Path) -> u64 {
    fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

pub fn make_game(state: &AppState, dir: &Path, added: bool) -> Option<Game> {
    let exe = port_exe(dir)?;
    let m = machine_of(&exe);
    let folder = dir.file_name()?.to_string_lossy().into_owned();
    let found = state.meta.find(&m.family, &m.board, &folder);
    let (set, e) = found.map(|f| (f.set, f.entry)).unwrap_or_default();
    let named = dragdrop_marker(dir).and_then(|m| pce_rom_name(&m)).unwrap_or_else(|| folder.clone());
    let title = if e.title.is_empty() { clean_title(&named) } else { clean_title(&e.title) };
    let image_path = title_image(&state.data, &m.family, dir, &folder)
        .or_else(|| Some(dir.join("work").join("capture-last-frame.png")).filter(|p| m.family == "pce" && p.is_file()));
    let id = format!("{}/{}", m.family, folder);
    Some(Game {
        full_title: if e.title.is_empty() { named.clone() } else { e.title.clone() },
        title,
        set,
        year: e.year,
        developer: if e.developer.is_empty() { "Unknown".into() } else { e.developer },
        genre: if e.genre.is_empty() { "Other".into() } else { e.genre },
        has_settings: exe.with_file_name("settings.ini").is_file(),
        has_log: exe.with_file_name(LOG_FILE).is_file(),
        program: String::new(),
        args: String::new(),
        dir: dir.to_string_lossy().into_owned(),
        tab: m.family.clone(),
        tab_name: m.family_name.clone(),
        family: m.family,
        family_name: m.family_name,
        board: m.board,
        platform: m.board_name.clone(),
        board_name: m.board_name,
        own: Details::default(),
        edited: false,
        added,
        running: false,
        missing: false,
        since: made(dir),
        stats: Stats::default(),
        folder,
        id,
        exe,
        image_path,
    })
}

/// Scan every folder and added game; the first of a machine's game of one name wins (added games first).
/// The `<machine>-dragdrop-port.json` a drag-and-drop script leaves in a port it makes (pcenginerecomp, segagenesisrecomp).
pub fn dragdrop_marker(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.is_file() && p.file_name().map_or(false, |n| n.to_string_lossy().to_lowercase().ends_with("-dragdrop-port.json"))
    })
}

/// The arguments a port's own Play.bat gives its program (`GenesisPort.exe rom.bin %*` gives `rom.bin`), if it has one;
/// else `rom.bin` when that lies beside the program (a Genesis port needs its ROM named).
pub fn port_args(game_dir: &Path, exe: &Path) -> Option<String> {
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

/// The game folder to name to a Type X port. Its `game.path` (beside its program) holds that folder's full path, which is wrong
/// once port and game were copied elsewhere: then a folder of that name in the port's folder or one above it, or in a
/// `games` folder there (`.local\games` beside `.local\ports`), is given instead. None: the port finds it by itself.
/// The folder must hold the game's own program, which `port.json` names: a port is often called what its game folder is.
pub fn game_folder(game_dir: &Path, exe: &Path) -> Result<Option<PathBuf>, String> {
    let Ok(bytes) = fs::read(exe.with_file_name("game.path")) else { return Ok(None) };
    // Written in Windows' own code page, whose letters here are Latin-1's.
    let text = String::from_utf8(bytes).unwrap_or_else(|e| e.as_bytes().iter().map(|&b| b as char).collect());
    let Some(was) = text.trim_start_matches('\u{feff}').lines().next().map(str::trim).filter(|l| !l.is_empty()) else { return Ok(None) };
    let program = fs::read_to_string(game_dir.join("port.json")).ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("executable")?.as_str().filter(|e| !e.is_empty()).map(String::from));
    let holds_game = |p: &Path| p.is_dir() && program.as_ref().map_or_else(|| port_exe(p).is_none(), |e| p.join(e).is_file());
    if holds_game(&exe.with_file_name(was)) {
        return Ok(None);
    }
    let name = was.rsplit(['\\', '/']).find(|s| !s.is_empty()).unwrap_or(was);
    game_dir.ancestors().take(5).flat_map(|a| [a.join(name), a.join("games").join(name)]).find(|p| holds_game(p)).map(Some).ok_or_else(|| {
        let with = program.as_ref().map_or(String::new(), |e| format!(" (the one with {e} in it)"));
        format!("This port also needs its game folder, {was}, which is not on this computer. Copy the folder \"{name}\"{with} into {}.", game_dir.display())
    })
}

/// A PC Engine port's game, as its ROM file was named ("Bonk's Revenge (USA)"); its folder holds a slug of it.
pub fn pce_rom_name(marker: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(marker).ok()?).ok()?;
    let rom = v.get("source_rom")?.as_str()?;
    Some(Path::new(&rom.replace('\\', "/")).file_stem()?.to_string_lossy().into_owned())
}

/// How a PC Engine port is started: pythonw running the drag-and-drop script that made it, the way its Play.bat does.
/// The script is found from Play.bat (`%~dp0` is the port folder), else in `dragdrop\` of a folder above the port.
pub fn pce_command(dir: &Path) -> Result<Command, String> {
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

pub fn make_pc_game(state: &AppState, pc: &PcGame) -> Game {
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
        full_title: title.clone(),
        title,
        set: String::new(),
        year: pc.year.clone(),
        developer: if pc.developer.is_empty() { "Unknown".into() } else { pc.developer.clone() },
        genre: if pc.genre.is_empty() { "Other".into() } else { pc.genre.clone() },
        has_settings: false,
        has_log: false,
        program: pc.exe.clone(),
        args: pc.args.clone(),
        dir: exe.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        family: "pc".into(),
        family_name: "PC Ports".into(),
        tab: "pc".into(),
        tab_name: "PC Ports".into(),
        board: "pc".into(),
        board_name: "PC".into(),
        // What its Platform field says (kept as the developer), so no tab shows a "PC" that cannot be changed.
        platform: if pc.developer.is_empty() { "PC".into() } else { pc.developer.clone() },
        own: Details::default(),
        edited: false,
        added: true,
        running: false,
        missing: !exe.is_file(),
        since: made(&exe),
        stats: Stats::default(),
        folder: key,
        id,
        exe,
        image_path,
    }
}

pub fn scan(state: &AppState, cfg: &Config) -> (Vec<Game>, Vec<FolderInfo>) {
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
pub fn global_for(global: &IniMap, family: &str, board: &str) -> IniMap {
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

/// The platform of the port whose settings.ini this is ("" when no port's program lies beside it).
fn family_of(settings: &Path) -> String {
    settings.parent().and_then(port_exe).map_or(String::new(), |e| machine_of(&e).family)
}

/// Settings with every button under the name its port writes now; where both names are there, the new one counts.
fn with_new_names(family: &str, mut m: IniMap) -> IniMap {
    for (section, keys) in &mut m {
        let old: Vec<(String, String)> = keys.keys().filter_map(|k| new_name(family, section, k).map(|n| (k.clone(), n))).collect();
        for (k, n) in old {
            let v = keys.remove(&k).unwrap();
            keys.entry(n).or_insert(v);
        }
    }
    m
}

/// The name a port's settings.ini has for a setting: a button's old one where the file still has only that.
pub fn name_in(doc: &IniDoc, family: &str, section: &str, key: &str) -> String {
    match old_name(family, section, key) {
        Some(old) if doc.get(section, key).is_none() && doc.get(section, &old).is_some() => old,
        _ => key.to_string(),
    }
}

/// Give the buttons in global.ini the names the ports write now. Under the old names a port took a global button for its own:
/// it read `pad.A`, wrote `pad.B1`, and `restore_overrides` found no `pad.A` to put back. Their values are noted in portbox.json,
/// so a port that still has one is not taken to have chosen it.
pub fn migrate_global(state: &AppState) -> Result<(), String> {
    let mut doc = global_doc(state)?;
    let mut found = IniMap::new();
    for (section, keys) in doc.to_map() {
        let Some((family, s)) = section.split_once('/') else { continue };
        for (k, v) in &keys {
            if let Some(n) = new_name(family, s, k) {
                doc.rename(&section, k, &n);
                found.entry(section.clone()).or_default().insert(n, v.clone());
            }
        }
    }
    if found.is_empty() {
        return Ok(());
    }
    let mut cfg = state.config()?;
    for (s, keys) in found {
        cfg.button_leftovers.entry(s).or_default().extend(keys);
    }
    state.save_config(&cfg)?;
    doc.save(&state.data.join("global.ini")).map_err(|e| format!("data\\global.ini cannot be written: {e}"))
}

/// A port's defaults, for telling what was chosen in it. A button that still has the value an old global one left there counts as
/// not chosen.
pub fn defaults_of(state: &AppState, g: &Game) -> IniMap {
    let mut out = port_defaults(&g.family, &g.board);
    let left = state.config().map(|c| c.button_leftovers).unwrap_or_default();
    let now = with_new_names(&g.family, IniDoc::load(&g.exe.with_file_name("settings.ini")).to_map());
    for (section, keys) in &left {
        let Some(s) = section.split_once('/').filter(|s| s.0 == g.family).map(|s| s.1) else { continue };
        for (k, v) in keys {
            if now.get(s).and_then(|m| m.get(k)).map_or(false, |n| same_value(n, v)) {
                out.entry(s.into()).or_default().insert(k.clone(), v.clone());
            }
        }
    }
    // What every port's rewind started with before its runner was replaced (December 2026); a port first started then keeps it.
    const OLD_REWIND: [(&str, &str); 3] = [("enabled", "1"), ("depth", "60"), ("interval", "6")];
    if now.get("rewind").map_or(false, |m| OLD_REWIND.iter().all(|(k, v)| m.get(*k).map_or(false, |x| x == v))) {
        out.entry("rewind".into()).or_default().extend(OLD_REWIND.map(|(k, v)| (k.to_string(), v.to_string())));
    }
    out
}

/// The settings the player chose for a game while a global one was in force, in its menu or its panel, each with the value it
/// had then. A port writes every setting it has, so its settings.ini alone does not tell a default that was chosen from one
/// that was never touched.
pub fn own_settings(settings: &Path) -> IniMap {
    let own = fs::read_to_string(settings.with_file_name(OWN_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    with_new_names(&family_of(settings), own)
}

pub fn set_own_file(settings: &Path, mut own: IniMap) -> std::io::Result<()> {
    own.retain(|_, keys| !keys.is_empty());
    let path = settings.with_file_name(OWN_FILE);
    if !own.is_empty() {
        fs::write(path, serde_json::to_string_pretty(&own).unwrap())
    } else if path.is_file() {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

/// Does the game's own value (`current`) win over a global one? It does when it was chosen (`own_settings`) or is not the
/// port's default. A setting without a known default counts as untouched.
pub fn port_wins(own: &IniMap, defaults: &IniMap, section: &str, key: &str, current: Option<&str>) -> bool {
    let get = |m: &IniMap| m.get(section).and_then(|m| m.get(key)).cloned();
    current.map_or(false, |c| get(own).is_some() || get(defaults).map_or(false, |d| !same_value(c, &d)))
}

/// Every setting's default in one platform's ports.
pub fn port_defaults(family: &str, board: &str) -> IniMap {
    static SCHEMA: std::sync::OnceLock<crate::schema::Schema> = std::sync::OnceLock::new();
    let mut out = IniMap::new();
    for row in SCHEMA.get_or_init(crate::schema::Schema::load).game_cats(family, board).into_iter().flat_map(|c| c.rows) {
        if !row.s.is_empty() {
            out.entry(row.s).or_default().insert(row.k, row.def);
        }
    }
    out
}

/// A port without a settings.ini starts with its window at the size in the schema, a NES or SNES one with rewind on too; one that
/// finds the file, even holding only a few global values, takes what it lacks as 2 and off, and keeps that. So before its first
/// launch the file gets what the port would have started with. These are the port's own from then on: `restore_overrides` leaves
/// them. Genesis and PC Engine ports start the same either way.
pub fn first_settings(settings: &Path, family: &str) -> Result<(), String> {
    if matches!(family, "pce" | "genesis" | "pc") || settings.exists() {
        return Ok(());
    }
    let rewind = matches!(family, "nes" | "snes");
    let scale = port_defaults(family, family).get("video").and_then(|m| m.get("window_scale")).cloned().unwrap_or_default();
    if !rewind && matches!(scale.as_str(), "" | "2") {
        return Ok(());
    }
    let mut doc = IniDoc::parse("");
    doc.set("video", "window_scale", &scale);
    if rewind {
        doc.set("rewind", "enabled", "1");
    }
    doc.save(settings).map_err(|e| format!("cannot write settings.ini: {e}"))
}

/// Write the global layer into a port's settings.ini where the port has no choice of its own, noting what it replaced in the
/// restore file.
pub fn apply_overrides(settings: &Path, global: &IniMap, defaults: &IniMap) -> Result<(), String> {
    let mut doc = IniDoc::load(settings);
    let mut entries = Vec::new();
    let own = own_settings(settings);
    let family = family_of(settings);
    for (section, keys) in global {
        for (k, v) in keys {
            let name = name_in(&doc, &family, section, k);
            let original = doc.get(section, &name);
            if port_wins(&own, defaults, section, k, original.as_deref()) {
                continue;
            }
            if original.as_deref().map_or(false, |o| same_value(o, v)) {
                continue;
            }
            entries.push(RestoreEntry { section: section.clone(), key: k.clone(), original, applied: v.clone() });
            doc.set(section, &name, v);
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

/// Put back what a launch replaced; what the player changed in the game meanwhile stays, and is the game's own from then on.
pub fn restore_overrides(settings: &Path) {
    let restore = settings.with_file_name(RESTORE_FILE);
    let Ok(text) = fs::read_to_string(&restore) else { return };
    let entries: Vec<RestoreEntry> = serde_json::from_str(&text).unwrap_or_default();
    let mut doc = IniDoc::load(settings);
    let mut own = own_settings(settings);
    let mut chosen = false;
    let family = family_of(settings);
    for e in &entries {
        // The port may have written a button under its new name since.
        let key = new_name(&family, &e.section, &e.key).unwrap_or_else(|| e.key.clone());
        let name = name_in(&doc, &family, &e.section, &key);
        let current = doc.get(&e.section, &name);
        if current.as_deref().map_or(true, |c| same_value(c, &e.applied)) {
            match &e.original {
                Some(v) => doc.set(&e.section, &name, v),
                None => doc.remove(&e.section, &name),
            }
        } else if let Some(c) = current {
            own.entry(e.section.clone()).or_default().insert(key, c);
            chosen = true;
        }
    }
    if chosen {
        let _ = set_own_file(settings, own);
    }
    if doc.save(settings).is_ok() {
        let _ = fs::remove_file(restore);
    }
}

// ---------------------------------------------------------------------------------------------------- commands

/// Everything the window shows. An error when portbox.json cannot be read; the games known before stay known.
pub fn library(state: &AppState) -> Result<Library, String> {
    let cfg = state.config()?;
    let (mut games, folders) = scan(state, &cfg);
    // Without its favorites and play times the library can still be played.
    let (stats, warning) = match state.stats() {
        Ok(s) => (s, None),
        Err(e) => (HashMap::new(), Some(e)),
    };
    let running = state.running.lock().unwrap().clone();
    for g in &mut games {
        g.stats = stats.get(&g.id).cloned().unwrap_or_default();
        g.running = running.contains(&g.id);
        if g.family == "pc" {
            continue;
        }
        let plain = |s: &String, none: &str| if s == none { String::new() } else { s.clone() };
        g.own = Details {
            title: g.title.clone(),
            year: g.year.clone(),
            platform: g.platform.clone(),
            developer: plain(&g.developer, "Unknown"),
            genre: plain(&g.genre, "Other"),
        };
        if let Some(d) = cfg.port_details.get(&g.id) {
            g.edited = true;
            for (to, v) in [&mut g.title, &mut g.year, &mut g.platform, &mut g.developer, &mut g.genre].into_iter().zip(d.fields()) {
                if !v.is_empty() {
                    *to = v.clone();
                }
            }
        }
    }
    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    // A tab's name: a machine's own, PC Ports, or one made with "New category…".
    let mut names: BTreeMap<String, String> = games.iter().map(|g| (g.family.clone(), g.family_name.clone())).collect();
    names.insert("pc".into(), "PC Ports".into());
    for (id, n) in &cfg.platform_names {
        names.entry(id.clone()).or_insert_with(|| n.clone());
    }
    names.extend(cfg.category_names.clone());
    for g in &mut games {
        if let Some(t) = cfg.platform_moves.get(&g.id) {
            g.tab = t.clone();
        }
        g.tab_name = names.get(&g.tab).cloned().or_else(|| machines::family_name(&g.tab)).unwrap_or_else(|| g.tab.clone());
    }
    let group = |key: fn(&Game) -> (&String, &String)| {
        let mut ms: BTreeMap<String, MachineInfo> = BTreeMap::new();
        for g in &games {
            let (id, name) = key(g);
            let m = ms.entry(id.clone()).or_insert_with(|| MachineInfo {
                id: id.clone(),
                name: name.clone(),
                count: 0,
                boards: Vec::new(),
                hidden: cfg.hidden_tabs.contains(id),
            });
            m.count += 1;
            if !m.boards.iter().any(|b| b.0 == g.board) {
                m.boards.push((g.board.clone(), g.board_name.clone()));
            }
        }
        let mut ms: Vec<MachineInfo> = ms.into_values().collect();
        for m in &mut ms {
            m.boards.sort();
        }
        let mut extra = |id: String, name: String, count: usize| {
            let hidden = cfg.hidden_tabs.contains(&id);
            ms.push(MachineInfo { id, name, count, boards: Vec::new(), hidden });
        };
        // One category alone is all games already.
        if games.iter().any(|g| g.tab != games[0].tab) {
            extra(ALL.into(), names.get(ALL).cloned().unwrap_or_else(|| "All Games".into()), games.len());
        }
        for (n, ids) in &cfg.collections {
            extra(format!("{COLLECTION}{n}"), n.clone(), games.iter().filter(|g| ids.contains(&g.id)).count());
        }
        // Until they are put elsewhere, All Games comes first and the collections last.
        ms.sort_by_key(|m| {
            let pos = cfg.tab_order.iter().position(|t| *t == m.id);
            let free = if m.id == ALL { (0, 0) } else { (2, m.id.starts_with(COLLECTION) as usize) };
            (pos.map_or(free, |p| (1, p)), m.name.to_lowercase())
        });
        ms
    };
    let machines = group(|g| (&g.tab, &g.tab_name));
    *state.games.lock().unwrap() = games.iter().map(|g| (g.id.clone(), g.clone())).collect();
    let old = crate::saves::old_records(&cfg, &stats, &games);
    Ok(Library {
        sure: crate::saves::sure_records(&games, &old),
        old,
        collections: cfg.collections,
        text_size: cfg.text_size.clamp(70, 250),
        dailies: dailies(&state.data),
        warning,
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
    })
}

/// global.ini as it is now. A file that is not there holds nothing; one that cannot be read is an error, so nothing is saved over it.
fn global_doc(state: &AppState) -> Result<IniDoc, String> {
    match fs::read(state.data.join("global.ini")) {
        Ok(b) => String::from_utf8(b).map(|t| IniDoc::parse(&t)).map_err(|_| "data\\global.ini is not saved as UTF-8 text. PortBox changes nothing in it until it is.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(IniDoc::default()),
        Err(e) => Err(format!("data\\global.ini cannot be read: {e}")),
    }
}

/// The global layer as global.ini holds it now, edits by hand included: absent keys are "use each game's setting".
pub fn read_global(state: &AppState) -> Result<IniMap, String> {
    migrate_global(state)?;
    global_doc(state).map(|d| d.to_map())
}

/// Write what changed from `old` to `new` into global.ini; every other line, one written by hand meanwhile too, stays.
pub fn change_global(state: &AppState, old: &IniMap, new: &IniMap) -> Result<(), String> {
    let mut doc = global_doc(state)?;
    if doc.is_empty() {
        doc = IniDoc::with_header(&[
            "# PortBox global settings: each key here is used by every game that has not its own.",
            "# Plain sections are for every platform; [<platform>/<section>] for one platform's (neogeo, nes, cps) or board's (cps2).",
            "# A key left out lets each game use its own. Written by PortBox's GLOBAL SETTINGS page.",
        ]);
    }
    let get = |m: &IniMap, s: &str, k: &str| m.get(s).and_then(|m| m.get(k)).filter(|v| !v.is_empty()).cloned();
    for (section, keys) in old {
        for k in keys.keys().filter(|k| get(new, section, k).is_none()) {
            while doc.get(section, k).is_some() {
                doc.remove(section, k);
            }
        }
    }
    for (section, keys) in new {
        for (k, v) in keys.iter().filter(|(k, v)| !v.is_empty() && get(old, section, k).as_ref() != Some(*v)) {
            doc.set(section, k, v);
        }
    }
    doc.save(&state.data.join("global.ini")).map_err(|e| e.to_string())
}

pub fn get_game_settings(state: &AppState, id: String) -> Result<IniMap, String> {
    let g = state.game(&id)?;
    if g.family == "pc" {
        return Ok(IniMap::new()); // a PC game's settings are its own business
    }
    Ok(with_new_names(&g.family, IniDoc::load(&g.exe.with_file_name("settings.ini")).to_map()))
}

/// Change some of a game's own settings (a value of "" removes the key: the port's default).
pub fn set_game_settings(state: &AppState, id: String, values: IniMap) -> Result<(), String> {
    if state.running.lock().unwrap().contains(&id) {
        return Err("The game is running: change its settings in its ESC menu, or after it quits.".into());
    }
    let g = state.game(&id)?;
    if g.family == "pc" {
        return Err("PC games keep their own settings.".into());
    }
    let path = g.exe.with_file_name("settings.ini");
    let mut doc = IniDoc::load(&path);
    let mut own = own_settings(&path);
    for (section, keys) in &values {
        for (k, v) in keys {
            let name = name_in(&doc, &g.family, section, k);
            if v.is_empty() {
                doc.remove(section, &name);
                own.get_mut(section).map(|m| m.remove(k)); // the global one again, if there is one
            } else {
                doc.set(section, &name, v);
                own.entry(section.clone()).or_default().insert(k.clone(), v.clone());
            }
        }
    }
    doc.save(&path).map_err(|e| e.to_string())?;
    set_own_file(&path, own).map_err(|e| e.to_string())
}

/// A game's `own_settings`, for its panel.
pub fn get_own_settings(state: &AppState, id: &str) -> IniMap {
    state.game(id).map(|g| own_settings(&g.exe.with_file_name("settings.ini"))).unwrap_or_default()
}

pub fn toggle_favorite(state: &AppState, id: String) -> Result<bool, String> {
    let _g = state.lock.lock().unwrap();
    let mut stats = state.stats()?;
    let s = stats.entry(id).or_default();
    s.favorite = !s.favorite;
    let fav = s.favorite;
    state.save_stats(&stats);
    Ok(fav)
}

pub fn open_folder(state: &AppState, id: Option<String>, path: Option<String>) -> Result<(), String> {
    let dir = match (id, path) {
        (Some(id), _) => state.game(&id)?.exe.parent().map(Path::to_path_buf).unwrap_or_default(),
        (None, Some(p)) => PathBuf::from(p),
        (None, None) => state.data.clone(),
    };
    Command::new("explorer").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Open a port's log in Notepad.
pub fn open_log(state: &AppState, id: &str) -> Result<(), String> {
    let log = state.game(id)?.exe.with_file_name(LOG_FILE);
    if !log.is_file() {
        return Err("It has no log yet: one is written each time it is started from here.".into());
    }
    Command::new("notepad").arg(log).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[derive(Default)]
pub struct Added {
    pub kind: String,
    pub counts: BTreeMap<String, usize>,
    pub names: BTreeMap<String, String>,
    /// PC games that were not where PortBox had them and are now taken from here.
    pub moved: usize,
}

/// The program names many games share: alone, such a name does not tell which game it is.
const COMMON_PROGRAMS: [&str; 10] = ["game", "launcher", "start", "main", "app", "play", "run", "client", "win64", "shipping"];

/// How many names two paths share, counted from their ends.
fn same_tail(a: &Path, b: &Path) -> usize {
    a.components().rev().zip(b.components().rev()).take_while(|(x, y)| x.as_os_str().eq_ignore_ascii_case(y.as_os_str())).count()
}

/// The missing PC game this program is: the one whose old path ends most like the new one. The program's name alone is
/// enough only when one missing game has it and it is not a common one.
fn missing_twin(cfg: &Config, exe: &Path) -> Option<usize> {
    let mut like: Vec<(usize, usize)> = cfg.pc_games.iter().enumerate()
        .map(|(i, g)| (same_tail(Path::new(&g.exe), exe), i))
        .filter(|&(n, i)| n > 0 && !Path::new(&cfg.pc_games[i].exe).is_file())
        .collect();
    like.sort_by(|a, b| b.cmp(a));
    let common = exe.file_stem().map_or(true, |s| COMMON_PROGRAMS.contains(&s.to_string_lossy().to_lowercase().as_str()));
    match like[..] {
        [(1, i)] if !common => Some(i),
        [(n, i)] if n > 1 => Some(i),
        [(n, i), (m, _), ..] if n > 1 && n > m => Some(i),
        _ => None,
    }
}

/// Missing PC game `i` is now `exe`. Its details, category, title screen, favorite and play times come along, also into an
/// entry the program already has.
pub fn move_pc_game(state: &AppState, cfg: &mut Config, i: usize, exe: &str) {
    let (was, now) = (cfg.pc_games[i].exe.clone(), exe.to_string());
    let (old_key, new_key) = (pc_key(&was), pc_key(&now));
    let (old_id, new_id) = (format!("pc/{old_key}"), format!("pc/{new_key}"));
    match cfg.pc_games.iter().position(|g| g.exe.eq_ignore_ascii_case(exe)) {
        None => cfg.pc_games[i].exe = now,
        Some(j) => {
            let old = cfg.pc_games[i].clone();
            let g = &mut cfg.pc_games[j];
            // One only just added has nothing but a guessed platform.
            let fresh = [&g.title, &g.year, &g.genre, &g.args].iter().all(|s| s.is_empty());
            for (to, from) in [(&mut g.title, old.title), (&mut g.year, old.year), (&mut g.genre, old.genre), (&mut g.args, old.args), (&mut g.developer, old.developer)] {
                if !from.is_empty() && (fresh || to.is_empty()) {
                    *to = from;
                }
            }
            cfg.pc_games.remove(i);
        }
    }
    if let Some(tab) = cfg.platform_moves.remove(&old_id) {
        cfg.platform_moves.entry(new_id.clone()).or_insert(tab);
    }
    for c in cfg.collections.values_mut() {
        if c.remove(&old_id) {
            c.insert(new_id.clone());
        }
    }
    let pics = state.data.join("titlescreens").join("pc");
    let pic = |key: &str| IMAGE_EXTS.iter().map(|e| pics.join(format!("{key}.{e}"))).find(|p| p.is_file());
    if let (Some(p), None) = (pic(&old_key), pic(&new_key)) {
        // Copied: going back to an earlier day brings the old path back.
        let _ = fs::copy(&p, pics.join(&new_key).with_extension(p.extension().unwrap_or_default()));
    }
    let _l = state.lock.lock().unwrap();
    if let Ok(mut stats) = state.stats() {
        if let Some(old) = stats.remove(&old_id) {
            stats.entry(new_id).or_default().add(old);
            state.save_stats(&stats);
        }
    }
}

/// Look under a folder for the PC games that are missing, by the ends of their old paths: the game's own folder will do, and
/// so will the one that holds them all. Returns how many were found.
fn find_missing_pc(state: &AppState, cfg: &mut Config, root: &Path) -> usize {
    let missing: Vec<String> = cfg.pc_games.iter().map(|g| g.exe.clone()).filter(|e| !Path::new(e).is_file()).collect();
    let mut n = 0;
    for was in missing {
        let names: Vec<_> = Path::new(&was).components().filter(|c| matches!(c, std::path::Component::Normal(_))).collect();
        // The longest end first: the surest.
        let at = (0..names.len()).map(|k| root.join(names[k..].iter().collect::<PathBuf>())).find(|p| {
            p.is_file() && missing_twin(cfg, p).is_some_and(|i| cfg.pc_games[i].exe == was)
        });
        if let Some(p) = at {
            let i = cfg.pc_games.iter().position(|g| g.exe == was).unwrap();
            move_pc_game(state, cfg, i, &p.to_string_lossy());
            n += 1;
        }
    }
    n
}

/// Add a folder: a game (either layout) is added on its own; any other folder is added as a ports folder, its games
/// sorted into machines by their programs. A folder with no port in it is refused.
pub fn add_path(state: &AppState, path: String) -> Result<Added, String> {
    let mut p = PathBuf::from(path.trim().trim_matches('"'));
    if crate::pcrun::is_program(&p) {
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
        return Err(format!("{} is not a folder, a program or a shortcut", p.display()));
    }
    let p = p.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(p);
    let key = p.to_string_lossy().into_owned();
    let mut cfg = state.config()?;
    // Adding a folder again brings back the games in it that were removed from PortBox.
    let under = format!("{}\\", key.trim_end_matches('\\').to_lowercase());
    cfg.removed_games.retain(|r| {
        let r = r.to_lowercase();
        r != key.to_lowercase() && !r.starts_with(&under)
    });
    let moved = find_missing_pc(state, &mut cfg, &p);
    let mut counts = BTreeMap::new();
    let mut names = BTreeMap::new();
    if port_exe(&p).is_some() {
        let m = machine_of(&port_exe(&p).unwrap());
        counts.insert(m.family.clone(), 1);
        names.insert(m.family, m.family_name);
        // The same port at a place it is no longer at is this one. And this one is wanted now, so it comes before any other
        // copy of it (the first of a name is the one shown).
        cfg.games.retain(|g| {
            let g = Path::new(g);
            let twin = g.file_name().zip(p.file_name()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b));
            !(g.to_string_lossy().eq_ignore_ascii_case(&key) || twin && port_exe(g).is_none())
        });
        cfg.games.insert(0, key);
        state.save_config(&cfg)?;
        return Ok(Added { kind: "game".into(), counts, names, moved });
    }
    let found = find_games(&p);
    if found.is_empty() && moved > 0 {
        state.save_config(&cfg)?;
        return Ok(Added { kind: "moved".into(), counts, names, moved });
    }
    if found.is_empty() {
        return Err(format!("No ports in {}. A PC game is added by its .exe; a port is a folder with a *Port.exe in it, in Release\\ or in b\\Release\\, or a PC Engine port (pce-dragdrop-port.json).", p.display()));
    }
    for d in &found {
        if let Some(exe) = port_exe(d) {
            let m = machine_of(&exe);
            *counts.entry(m.family.clone()).or_insert(0) += 1;
            names.insert(m.family, m.family_name);
        }
    }
    if !cfg.ports_dirs.iter().any(|g| g.eq_ignore_ascii_case(&key)) {
        cfg.ports_dirs.push(key);
    }
    state.save_config(&cfg)?;
    recover_in(&found);
    Ok(Added { kind: "ports".into(), counts, names, moved })
}

pub fn add_pc(state: &AppState, exe: &Path) -> Result<Added, String> {
    let kind = crate::pcrun::ending(exe);
    if kind == "url" {
        crate::pcrun::address(exe)?;
    }
    let exe = exe.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(exe.to_path_buf());
    let key = exe.to_string_lossy().into_owned();
    let mut cfg = state.config()?;
    let twin = missing_twin(&cfg, &exe);
    if let Some(i) = twin {
        move_pc_game(state, &mut cfg, i, &key);
    } else if !cfg.pc_games.iter().any(|g| g.exe.eq_ignore_ascii_case(&key)) {
        // Its original machine, when what lies beside it tells (the Platform field; the user can change it).
        // A shortcut lies anywhere: what is beside it is not the game's.
        let developer = if matches!(kind.as_str(), "lnk" | "url") { None } else { origin::detect(&exe) }.map(|o| o.machine).unwrap_or_default();
        cfg.pc_games.push(PcGame { exe: key.clone(), developer, ..Default::default() });
    }
    state.save_config(&cfg)?;
    Ok(Added {
        kind: if twin.is_some() { "moved" } else { "pc" }.into(),
        moved: twin.is_some() as usize,
        counts: BTreeMap::from([("pc".to_string(), 1)]),
        names: BTreeMap::from([("pc".to_string(), "PC Ports".to_string())]),
    })
}

/// A missing PC game's program, found again by the player.
pub fn find_pc(state: &AppState, id: &str, exe: &Path) -> Result<(), String> {
    let mut cfg = state.config()?;
    let i = cfg.pc_games.iter().position(|g| format!("pc/{}", pc_key(&g.exe)) == id).ok_or("no such PC game")?;
    let exe = exe.canonicalize().map(|c| PathBuf::from(c.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(exe.to_path_buf());
    if !crate::pcrun::is_program(&exe) {
        return Err(format!("{} is not a program or a shortcut.", exe.display()));
    }
    if !cfg.pc_games[i].exe.eq_ignore_ascii_case(&exe.to_string_lossy()) {
        move_pc_game(state, &mut cfg, i, &exe.to_string_lossy());
        state.save_config(&cfg)?;
    }
    Ok(())
}

/// Change what PortBox knows of a PC game (title, year, developer, genre, launch options); "" is the default.
pub fn set_pc_game(state: &AppState, id: String, info: PcGame) -> Result<(), String> {
    let mut cfg = state.config()?;
    let g = cfg.pc_games.iter_mut().find(|g| format!("pc/{}", pc_key(&g.exe)) == id).ok_or("no such PC game")?;
    *g = PcGame { exe: g.exe.clone(), ..info };
    state.save_config(&cfg)
}

/// What to change on the games given, by field: title, year, platform, developer, genre; None leaves a field as
/// each game has it. For a port "" is PortBox's own value again. A PC game has no developer beside its platform.
pub type Edit = [Option<String>; 5];
/// Games' details as they were before an edit, for `put_info`.
#[derive(Clone, Default)]
pub struct Before {
    pub pc: Vec<PcGame>,
    pub ports: Vec<(String, Option<Details>)>,
    /// The games moved to another tab, each with the tab it was moved to before; the tabs' names then; the new tab's name.
    pub moves: Vec<(String, Option<String>)>,
    pub names: BTreeMap<String, String>,
    pub moved_to: String,
}
impl Before {
    pub fn len(&self) -> usize {
        self.pc.len() + self.ports.len()
    }
}

/// The tab a typed platform names (its id and name), whatever the case of the letters.
fn tab_named(games: &HashMap<String, Game>, typed: &str) -> Option<(String, String)> {
    let is = |n: &str| n.to_lowercase() == typed.trim().to_lowercase();
    if is("PC Ports") {
        return Some(("pc".into(), "PC Ports".into()));
    }
    games.values().find(|g| is(&g.tab_name)).map(|g| (g.tab.clone(), g.tab_name.clone()))
        .or_else(|| games.values().find(|g| is(&g.family_name)).map(|g| (g.family.clone(), g.family_name.clone())))
}

/// A new tab's id, made from its name.
fn tab_id(name: &str) -> Result<String, String> {
    let slug: String = name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if slug.is_empty() || slug == "settings" {
        return Err(format!("\"{name}\" cannot be a category name."));
    }
    Ok(slug)
}

/// Change several games' details, ports' and PC games' alike; gives them as they were. `tab` moves them to the tab of that
/// name, a new one if there is none; "" puts each back under its own platform's.
pub fn edit_info(state: &AppState, ids: &HashSet<String>, e: &Edit, tab: Option<&str>) -> Result<Before, String> {
    let mut cfg = state.config()?;
    let mut old = Before::default();
    let games = state.games.lock().unwrap();
    if let Some(name) = tab.map(str::trim) {
        old.names = cfg.platform_names.clone();
        let to = if name.is_empty() {
            None
        } else if let Some(t) = tab_named(&games, name) {
            Some(t)
        } else {
            let id = tab_id(name)?;
            // "Coin-Op" beside "Coin Op" is the same tab, under the name it has.
            let there = games.values().find(|g| g.tab == id).map(|g| g.tab_name.clone())
                .or_else(|| games.values().find(|g| g.family == id).map(|g| g.family_name.clone()));
            if there.is_none() {
                cfg.platform_names.insert(id.clone(), name.to_string());
            }
            Some((id, there.unwrap_or_else(|| name.to_string())))
        };
        let mut going: Vec<&Game> = ids.iter().filter_map(|id| games.get(id)).collect();
        going.sort_by(|a, b| a.id.cmp(&b.id));
        for g in going {
            let t = to.as_ref().map_or(&g.family, |t| &t.0);
            if *t == g.tab {
                continue;
            }
            old.moves.push((g.id.clone(), cfg.platform_moves.get(&g.id).cloned()));
            if *t == g.family {
                cfg.platform_moves.remove(&g.id);
            } else {
                cfg.platform_moves.insert(g.id.clone(), t.clone());
            }
        }
        old.moved_to = to.map_or("their own categories".into(), |t| t.1);
        drop_unused_names(&mut cfg);
    }
    for g in cfg.pc_games.iter_mut().filter(|g| ids.contains(&format!("pc/{}", pc_key(&g.exe)))) {
        old.pc.push(g.clone());
        let [title, year, platform, _, genre] = e;
        for (to, v) in [(&mut g.title, title), (&mut g.year, year), (&mut g.developer, platform), (&mut g.genre, genre)] {
            if let Some(v) = v {
                *to = v.clone();
            }
        }
    }
    let mut ports: Vec<&Game> = ids.iter().filter_map(|id| games.get(id)).filter(|g| g.family != "pc").collect();
    ports.sort_by(|a, b| a.id.cmp(&b.id));
    for g in ports {
        old.ports.push((g.id.clone(), cfg.port_details.get(&g.id).cloned()));
        let mut d = cfg.port_details.remove(&g.id).unwrap_or_default();
        let own = g.own.fields();
        for (i, to) in d.fields_mut().into_iter().enumerate() {
            if let Some(v) = &e[i] {
                // What PortBox knows by itself is not kept, so a better meta.json still reaches the game.
                *to = if v == own[i] { String::new() } else { v.clone() };
            }
        }
        if d != Details::default() {
            cfg.port_details.insert(g.id.clone(), d);
        }
    }
    drop(games);
    state.save_config(&cfg)?;
    Ok(old)
}
/// Put games' details back as `edit_info` found them; a PC game removed since stays removed.
pub fn put_info(state: &AppState, old: Before) -> Result<(), String> {
    let mut cfg = state.config()?;
    for o in old.pc {
        if let Some(g) = cfg.pc_games.iter_mut().find(|g| g.exe == o.exe) {
            *g = o;
        }
    }
    for (id, d) in old.ports {
        match d {
            Some(d) => cfg.port_details.insert(id, d),
            None => cfg.port_details.remove(&id),
        };
    }
    for (id, tab) in old.moves {
        match tab {
            Some(t) => cfg.platform_moves.insert(id, t),
            None => cfg.platform_moves.remove(&id),
        };
    }
    for (tab, name) in old.names {
        cfg.platform_names.entry(tab).or_insert(name);
    }
    drop_unused_names(&mut cfg);
    state.save_config(&cfg)
}

/// Guess a PC game's original machine from what lies beside its program (the properties pane's Detect).
pub fn detect_origin(state: &AppState, id: String) -> Result<Option<origin::Origin>, String> {
    let cfg = state.config()?;
    let g = cfg.pc_games.iter().find(|g| format!("pc/{}", pc_key(&g.exe)) == id).ok_or("no such PC game")?;
    Ok(origin::detect(Path::new(&g.exe)))
}

/// Take a PC game out of PortBox (its program and files stay).
pub fn remove_pc_game(state: &AppState, id: String) -> Result<(), String> {
    let mut cfg = state.config()?;
    cfg.pc_games.retain(|g| format!("pc/{}", pc_key(&g.exe)) != id);
    state.save_config(&cfg)
}

/// Take a game out of PortBox; no file is touched. A PC game or a game added on its own is forgotten; a port found in a
/// ports folder is listed in removed_games, so the scan passes it by (Global Settings › Ports & Games can bring it back).
pub fn remove_game(state: &AppState, id: String) -> Result<(), String> {
    state.game(&id)?;
    match remove_games(state, &HashSet::from([id]))? {
        (0, _) => Err("The game is running: remove it after it quits.".into()),
        _ => Ok(()),
    }
}

/// remove_game for several at once, saved in one go. A running game stays. Returns how many were removed, and how many stayed.
pub fn remove_games(state: &AppState, ids: &HashSet<String>) -> Result<(usize, usize), String> {
    let mut cfg = state.config()?;
    let (mut gone, mut stayed) = (0, 0);
    for id in ids {
        if state.running.lock().unwrap().contains(id) {
            stayed += 1;
            continue;
        }
        let Ok(g) = state.game(id) else { continue };
        if g.family == "pc" {
            cfg.pc_games.retain(|p| format!("pc/{}", pc_key(&p.exe)) != *id);
        } else if g.added {
            cfg.games.retain(|p| !p.eq_ignore_ascii_case(&g.dir));
        } else if !cfg.removed_games.iter().any(|r| r.eq_ignore_ascii_case(&g.dir)) {
            cfg.removed_games.push(g.dir.clone());
        }
        gone += 1;
    }
    if gone > 0 {
        state.save_config(&cfg)?;
    }
    Ok((gone, stayed))
}

/// Why a port's folder may not be deleted, if so: it must be that port's alone, nothing else PortBox knows of (or is) in it.
fn keep_folder(state: &AppState, cfg: &Config, g: &Game, home: &Path) -> Option<String> {
    let parts = |p: &Path| -> Vec<String> {
        std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect()
    };
    let dir = Path::new(&g.dir);
    let own = parts(dir);
    let holds = |p: &Path| parts(p).starts_with(&own);
    let no = |why: &str| Some(format!("{} was not deleted: {why}.", g.dir));
    if g.family == "pc" {
        return no("PortBox does not know which folder is a PC game's");
    }
    if !dir.is_absolute() || dir.parent().is_none() || !dir.is_dir() || port_exe(dir).is_none() {
        return no("there is no port in it");
    }
    if fs::symlink_metadata(dir).map_or(true, |m| m.file_type().is_symlink()) {
        return no("it is a link to another folder");
    }
    if dir.join(".git").exists() {
        return no("it is a project, not only a port");
    }
    if holds(home) || holds(&state.data) {
        return no("PortBox itself is in it");
    }
    if cfg.ports_dirs.iter().any(|p| holds(Path::new(p))) {
        return no("it is, or holds, one of the ports folders");
    }
    let others = state.games.lock().unwrap().values().any(|o| o.id != g.id && holds(&o.exe));
    if others || cfg.games.iter().any(|p| parts(Path::new(p)) != own && holds(Path::new(p))) || cfg.pc_games.iter().any(|p| holds(Path::new(&p.exe))) {
        return no("another game is in it");
    }
    None
}

/// Delete a port's folder, which `recycle` puts in the Recycle Bin, and forget the port. `dir` is the folder the player was
/// asked about. Its play time, favorite and details stay in PortBox, for when the folder is put back.
pub fn delete_port(state: &AppState, id: &str, dir: &str, recycle: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    let mut cfg = state.config()?;
    let g = state.game(id)?;
    if g.dir != dir {
        return Err(format!("{} was not deleted: its folder has changed. Try again.", g.title));
    }
    if let Some(why) = keep_folder(state, &cfg, &g, &home_dir()) {
        return Err(why);
    }
    // Counted as running meanwhile, so it cannot be started while its files go.
    if !state.running.lock().unwrap().insert(id.to_string()) {
        return Err(format!("{} is running: delete it after it quits.", g.title));
    }
    let done = if in_use(&g.exe) {
        Err(format!("{} is running, though not from this window. Quit it first.", g.title))
    } else {
        recycle(Path::new(dir))
    };
    state.running.lock().unwrap().remove(id);
    done?;
    if g.added {
        cfg.games.retain(|p| !p.eq_ignore_ascii_case(dir));
        state.save_config(&cfg).map_err(|e| format!("The folder was deleted, but PortBox's list could not be saved: {e}"))?;
    }
    Ok(())
}

/// delete_port for several (id, folder), each checked on its own: one that cannot go stays, and the others still go.
/// Returns how many were deleted, and why the rest were not.
pub fn delete_ports(state: &AppState, ports: &[(String, String)], recycle: impl Fn(&Path) -> Result<(), String>) -> (usize, Vec<String>) {
    let kept: Vec<String> = ports.iter().filter_map(|(id, dir)| delete_port(state, id, dir, &recycle).err()).collect();
    (ports.len() - kept.len(), kept)
}

/// Put a folder in Windows' Recycle Bin. Where it cannot go there (too large, a drive without one), Windows itself asks
/// whether to delete it for good; `window` is the one that question belongs to.
#[cfg(windows)]
pub fn recycle(dir: &Path, window: isize) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_NO_CONNECTED_ELEMENTS, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW};
    let full = std::path::absolute(dir).map_err(|e| e.to_string())?;
    // A list of paths, ended by an empty one.
    let from: Vec<u16> = full.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    op.hwnd = window as _;
    op.wFunc = FO_DELETE;
    op.pFrom = from.as_ptr();
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT | FOF_NO_CONNECTED_ELEMENTS) as u16;
    let code = unsafe { SHFileOperationW(&mut op) };
    if code == 0 && op.fAnyOperationsAborted == 0 && !full.exists() {
        return Ok(());
    }
    Err(if op.fAnyOperationsAborted != 0 { format!("{} was not deleted, or not all of it: it was cancelled.", full.display()) }
        else { format!("{} could not be deleted, or not all of it (Windows' error {code}). A file in it may be open in another program.", full.display()) })
}
#[cfg(not(windows))]
pub fn recycle(_: &Path, _: isize) -> Result<(), String> {
    Err("Deleting a port needs Windows' Recycle Bin.".into())
}

/// Show a game under another tab (`tab`: a tab's id, or its own machine's to put it back). `name` names a new tab
/// ("New platform…"); its id is made from the name.
pub fn set_platform(state: &AppState, id: String, tab: String, name: Option<String>) -> Result<String, String> {
    let g = state.game(&id)?;
    let mut cfg = state.config()?;
    let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    // A category that is there already under that name, its own or a given one, is meant.
    let known = name.as_ref().and_then(|n| tab_named(&state.games.lock().unwrap(), n));
    let name = name.filter(|_| known.is_none());
    let tab = match &name {
        _ if known.is_some() => known.unwrap().0,
        Some(n) => tab_id(n)?,
        None if tab.trim().is_empty() => return Err("No category given.".into()),
        None => tab,
    };
    if tab == g.family {
        cfg.platform_moves.remove(&id);
    } else {
        cfg.platform_moves.insert(id, tab.clone());
    }
    if let Some(n) = name {
        let taken = state.games.lock().unwrap().values().any(|x| x.family == tab) || tab == "pc";
        if !taken {
            cfg.platform_names.insert(tab.clone(), n);
        }
    }
    drop_unused_names(&mut cfg);
    state.save_config(&cfg)?;
    Ok(tab)
}

/// Names of tabs no game is moved to any more go.
fn drop_unused_names(cfg: &mut Config) {
    let used: HashSet<String> = cfg.platform_moves.values().cloned().collect();
    cfg.platform_names.retain(|t, _| used.contains(t));
}

/// Give a category, All Games or a collection another name; "" gives a category its own back.
pub fn rename_category(state: &AppState, tab: &str, name: &str) -> Result<(), String> {
    let name = name.trim();
    let mut cfg = state.config()?;
    let games = state.games.lock().unwrap();
    let same = |a: &str| a.to_lowercase() == name.to_lowercase();
    let taken = games.values().any(|g| g.tab != tab && same(&g.tab_name)) || cfg.category_names.iter().any(|(t, n)| t != tab && same(n)) || cfg.collections.keys().any(|c| format!("{COLLECTION}{c}") != tab && same(c)) || same("Settings");
    if taken {
        return Err(format!("There is a category named {name} already."));
    }
    if let Some(old) = tab.strip_prefix(COLLECTION) {
        if name.is_empty() {
            return Err("A collection needs a name.".into());
        }
        let ids = cfg.collections.remove(old).ok_or("no such collection")?;
        cfg.collections.insert(name.to_string(), ids);
        // It keeps its place among the tabs.
        for t in cfg.tab_order.iter_mut().chain(cfg.hidden_tabs.iter_mut()).filter(|t| *t == tab) {
            *t = format!("{COLLECTION}{name}");
        }
    } else if name.is_empty() {
        cfg.category_names.remove(tab);
    } else {
        cfg.category_names.insert(tab.to_string(), name.to_string());
    }
    state.save_config(&cfg)
}

/// Put games in a collection, made if there is none of that name, or take them out. Returns the collections as they were.
pub fn collect(state: &AppState, name: &str, ids: &HashSet<String>, add: bool) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A collection needs a name.".into());
    }
    let mut cfg = state.config()?;
    let old = cfg.collections.clone();
    let key = cfg.collections.keys().find(|k| k.to_lowercase() == name.to_lowercase()).cloned().unwrap_or_else(|| name.to_string());
    let c = cfg.collections.entry(key).or_default();
    if add {
        c.extend(ids.iter().cloned());
    } else {
        c.retain(|i| !ids.contains(i));
    }
    state.save_config(&cfg)?;
    Ok(old)
}
/// Forget a collection; its games stay. Returns the collections as they were.
pub fn drop_collection(state: &AppState, name: &str) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let mut cfg = state.config()?;
    let old = cfg.collections.clone();
    cfg.collections.remove(name);
    let tab = format!("{COLLECTION}{name}");
    cfg.tab_order.retain(|t| *t != tab);
    cfg.hidden_tabs.retain(|t| *t != tab);
    state.save_config(&cfg)?;
    Ok(old)
}
pub fn put_collections(state: &AppState, old: BTreeMap<String, BTreeSet<String>>) -> Result<(), String> {
    let mut cfg = state.config()?;
    cfg.collections = old;
    state.save_config(&cfg)
}

// ---------------------------------------------------------------------------------------------------- export / import

/// What an export holds: everything of PortBox's own in data\ (not backups\), and the library's view choices
/// (ui-prefs.json).
pub const DATA_FILES: [&str; 3] = ["portbox.json", "library.json", "global.ini"];
pub const UI_PREFS: &str = "ui-prefs.json";
pub const EXPORT_NOTE: &str = "portbox-export.json";

/// Today's date where this PC is.
pub fn today() -> String {
    #[cfg(windows)]
    {
        let t = unsafe {
            let mut t = std::mem::zeroed();
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
            t
        };
        return format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay);
    }
    #[cfg(not(windows))]
    date_of(now())
}

/// How many days' copies are kept in data\\backups\\daily\\.
const DAILY_KEPT: usize = 10;

fn daily_files() -> impl Iterator<Item = &'static str> {
    DATA_FILES.into_iter().chain([UI_PREFS])
}
/// The days there is a copy of, newest first.
pub fn dailies(data: &Path) -> Vec<String> {
    let day = |n: &String| n.len() == 10 && n.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    let mut l: Vec<String> = fs::read_dir(data.join("backups").join("daily")).into_iter().flatten().flatten()
        .filter(|e| e.path().join("portbox.json").is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(day).collect();
    l.sort_by(|a, b| b.cmp(a));
    l
}
/// Once a day, before anything is changed that day: a copy of the data (not the title screens, which are big and seldom change).
/// Not while a file has a mistake in it, so a bad day never pushes out the good ones.
pub fn daily_copy(state: &AppState, day: &str) -> Result<bool, String> {
    let root = state.data.join("backups").join("daily");
    let to = root.join(day);
    if to.is_dir() || !state.data.join("portbox.json").is_file() || state.config().is_err() || state.stats().is_err() {
        return Ok(false);
    }
    let err = |e: std::io::Error| format!("Today's backup could not be made: {e}");
    // Made under another name first: a copy cut short is never taken for a whole one.
    let part = root.join(format!("{day}.part"));
    let _ = fs::remove_dir_all(&part);
    fs::create_dir_all(&part).map_err(err)?;
    for f in daily_files().filter(|f| state.data.join(f).is_file()) {
        fs::copy(state.data.join(f), part.join(f)).map_err(err)?;
    }
    fs::rename(&part, &to).map_err(err)?;
    for old in dailies(&state.data).into_iter().skip(DAILY_KEPT) {
        let _ = fs::remove_dir_all(root.join(old));
    }
    Ok(true)
}
/// Go back to a day's copy. What is there now is kept in data\\backups\\ first (the folder returned).
pub fn restore_daily(state: &AppState, day: &str) -> Result<PathBuf, String> {
    if !state.running.lock().unwrap().is_empty() {
        return Err("A game is running: go back after it quits.".into());
    }
    if !dailies(&state.data).iter().any(|d| d == day) {
        return Err(format!("There is no copy of {day}."));
    }
    let _l = state.lock.lock().unwrap();
    let from = state.data.join("backups").join("daily").join(day);
    serde_json::from_slice::<Config>(&fs::read(from.join("portbox.json")).map_err(|e| e.to_string())?).map_err(|e| format!("that copy cannot be read: {e}"))?;
    let backup = state.data.join("backups").join(format!("{}-{}", today(), now()));
    fs::create_dir_all(&backup).map_err(|e| e.to_string())?;
    for f in daily_files().filter(|f| state.data.join(f).is_file()) {
        fs::copy(state.data.join(f), backup.join(f)).map_err(|e| e.to_string())?;
    }
    for f in daily_files() {
        if from.join(f).is_file() {
            fs::copy(from.join(f), state.data.join(f)).map_err(|e| e.to_string())?;
        } else {
            let _ = fs::remove_file(state.data.join(f)); // that day had none
        }
    }
    migrate_global(state)?; // (a copy from before)
    Ok(backup)
}

/// "2026-12-14" for a Unix time (days to a civil date, after Howard Hinnant).
#[cfg_attr(windows, allow(dead_code))] // there, `today` asks Windows
pub fn date_of(secs: u64) -> String {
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

pub fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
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

/// Pictures a game shows that live outside data\ — a port's own `.titlescreen`, a PC game's — as
/// `(zip name, source)`: `titlescreens/<family>/<key>.<ext>`, the very place `title_image` looks up under
/// data\titlescreens (the game's folder for ports, its hash for PC games). An import puts them back there, so the
/// library shows the same pictures even where the port's own folder has none.
pub fn external_titlescreens(data: &Path, games: &HashMap<String, Game>) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for g in games.values() {
        let Some(img) = g.image_path.as_ref() else { continue };
        if img.starts_with(data) {
            continue; // data\titlescreens itself; the export already carries that folder.
        }
        let ext = img.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
        let key = g.id.split_once('/').map_or(g.folder.as_str(), |(_, k)| k);
        let name = format!("titlescreens/{}/{key}.{ext}", g.family);
        if seen.insert(name.clone()) {
            out.push((name, img.clone()));
        }
    }
    out.sort();
    out
}

/// Write PortBox's data to a .zip: data\'s files and title screens, the pictures the library shows that live in the
/// ports\' own folders (`extra`), and `ui_prefs` (the UI's own choices) as ui-prefs.json.
pub fn write_export(data: &Path, ui_prefs: &str, to: &Path, extra: &[(String, PathBuf)]) -> Result<usize, String> {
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
    // A game's own picture stands in for the common folder's, which it hides: an import has one place for both.
    let stem = |n: &str| n.rsplit_once('.').map_or(n, |(s, _)| s).to_lowercase();
    let shown: HashSet<String> = extra.iter().map(|(n, _)| stem(n)).collect();
    for p in pics {
        let rel = p.strip_prefix(data).map_err(|e| err(&e))?.to_string_lossy().replace('\\', "/");
        if shown.contains(&stem(&rel)) {
            continue;
        }
        put(&rel, &fs::read(&p).map_err(|e| err(&e))?)?;
        n += 1;
    }
    for (name, from) in extra {
        put(name, &fs::read(from).map_err(|e| err(&e))?)?;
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
pub fn read_import(data: &Path, from: &Path) -> Result<(Option<String>, PathBuf), String> {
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
    let backup = data.join("backups").join(format!("{}-{}", today(), now()));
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

    // All of the export is written beside them first, so a full disk or a bad file changes nothing.
    let part = data.join("import.part");
    let _ = fs::remove_dir_all(&part);
    fs::create_dir_all(part.join("titlescreens")).map_err(|e| err(&e))?;
    let mut ui = None;
    let mut from_home = String::new();
    let written = entries.into_iter().try_for_each(|(name, bytes)| {
        if name == UI_PREFS {
            ui = Some(String::from_utf8_lossy(&bytes).into_owned());
            return Ok(());
        }
        if name == EXPORT_NOTE {
            let from = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|v| Some(v.get("from")?.as_str()?.to_string()));
            from_home = from.and_then(|f| Some(Path::new(&f).parent()?.to_string_lossy().into_owned())).unwrap_or_default();
            return Ok(());
        }
        let to = part.join(&name);
        fs::create_dir_all(to.parent().unwrap())?;
        fs::write(&to, bytes)
    });
    // Where its PortBox was, for finding the folders around this one.
    let written = written.map_err(|e| err(&e)).and_then(|_| {
        let file = part.join("portbox.json");
        let mut cfg: Config = read_json(&file)?;
        if cfg.home.is_empty() {
            cfg.home = from_home;
        }
        write_json(&file, &cfg)
    });
    // Then it takes their place, each by one rename. Should one fail, what was there comes back.
    let old_pics = data.join("titlescreens.old");
    let pics = data.join("titlescreens");
    let swapped = written.and_then(|_| {
        let _ = fs::remove_dir_all(&old_pics);
        let swap = || -> std::io::Result<()> {
            if pics.is_dir() {
                fs::rename(&pics, &old_pics)?;
            }
            fs::rename(part.join("titlescreens"), &pics)?;
            for name in DATA_FILES {
                if part.join(name).is_file() {
                    fs::rename(part.join(name), data.join(name))?;
                } else if data.join(name).is_file() {
                    fs::remove_file(data.join(name))?; // what the export lacks is not kept
                }
            }
            Ok(())
        };
        swap().map_err(|e| {
            if old_pics.is_dir() {
                let _ = fs::remove_dir_all(&pics);
                let _ = fs::rename(&old_pics, &pics);
            }
            for name in DATA_FILES.iter().filter(|n| backup.join(n).is_file()) {
                let _ = fs::copy(backup.join(name), data.join(name));
            }
            format!("{e}. Nothing was changed.")
        })
    });
    let _ = fs::remove_dir_all(&part);
    let _ = fs::remove_dir_all(&old_pics);
    swapped?;
    Ok((ui, backup))
}

/// Save PortBox's data as one .zip. `ui_prefs`: the library's view choices, carried along.
pub fn export_data(state: &AppState, ui_prefs: &str, to: &Path) -> Result<String, String> {
    let extra = external_titlescreens(&state.data, &state.games.lock().unwrap());
    let n = write_export(&state.data, ui_prefs, to, &extra)?;
    Ok(format!("{} ({n} files)", to.display()))
}

/// Take PortBox's data from an export (.zip); what was there is kept in data\\backups\\ (the folder returned).
/// Its folders are looked for around this PortBox where they are not at their old places; how many were found there comes too.
pub fn import_data(state: &AppState, from: &Path) -> Result<(PathBuf, usize), String> {
    if !state.running.lock().unwrap().is_empty() {
        return Err("A game is running: import after it quits.".into());
    }
    let l = state.lock.lock().unwrap();
    let prefs = state.data.join(UI_PREFS);
    let old = fs::read(&prefs).ok();
    let (ui, backup) = read_import(&state.data, from)?;
    if let Some(old) = old {
        let _ = fs::write(backup.join(UI_PREFS), old);
    }
    if let Some(ui) = ui {
        fs::write(&prefs, ui).map_err(|e| e.to_string())?;
    }
    drop(l);
    migrate_global(state)?; // (an export from before)
    Ok((backup, settle(state, &home_dir())))
}

/// PortBox was elsewhere when it last wrote its list (it was moved, or the list is another PC's): take the folders that lay around
/// it from around `home`. Returns how many were found there.
pub fn settle(state: &AppState, home: &Path) -> usize {
    let Ok(cfg) = state.config() else { return 0 };
    let n = crate::saves::follow(state, &crate::saves::around(Path::new(&cfg.home), home)).unwrap_or(0);
    if let Ok(mut cfg) = state.config() {
        let home = home.to_string_lossy().into_owned();
        if cfg.home != home {
            cfg.home = home;
            let _ = state.save_config(&cfg);
        }
    }
    n
}

/// The library's view choices (grouping, sorting, tile size...), as JSON.
pub fn load_prefs(state: &AppState) -> String {
    fs::read_to_string(state.data.join(UI_PREFS)).unwrap_or_default()
}
pub fn save_prefs(state: &AppState, json: &str) {
    let tmp = state.data.join("ui-prefs.json.tmp");
    if fs::write(&tmp, json).is_ok() {
        let _ = fs::rename(tmp, state.data.join(UI_PREFS));
    }
}

/// Choose PortBox's colours (Global Settings › PortBox › Appearance).
pub fn set_theme(state: &AppState, theme: String) -> Result<(), String> {
    let mut cfg = state.config()?;
    cfg.theme = theme;
    state.save_config(&cfg)
}

/// How strongly a tile's play button shows, 0-100 % (Global Settings › PortBox › Appearance).
pub fn set_play_button_opacity(state: &AppState, opacity: u8) -> Result<(), String> {
    let mut cfg = state.config()?;
    cfg.play_button_opacity = opacity.min(100);
    state.save_config(&cfg)
}

/// What shows beside a picture narrower than its tile, and the size of PortBox's text (Settings › PortBox › Appearance).
pub fn set_looks(state: &AppState, image_fill: String, text_size: u16) -> Result<(), String> {
    let mut cfg = state.config()?;
    (cfg.image_fill, cfg.text_size) = (image_fill, text_size);
    state.save_config(&cfg)
}

/// Remember which cards on the settings pane are folded shut (by card id).
pub fn set_folded(state: &AppState, sections: Vec<String>) -> Result<(), String> {
    let mut cfg = state.config()?;
    cfg.folded_sections = sections;
    state.save_config(&cfg)
}

/// Bring back a port removed from PortBox.
pub fn restore_game(state: &AppState, dir: String) -> Result<(), String> {
    let mut cfg = state.config()?;
    cfg.removed_games.retain(|r| !r.eq_ignore_ascii_case(&dir));
    state.save_config(&cfg)
}

pub fn remove_path(state: &AppState, path: String) -> Result<(), String> {
    let mut cfg = state.config()?;
    cfg.ports_dirs.retain(|p| !p.eq_ignore_ascii_case(&path));
    cfg.games.retain(|p| !p.eq_ignore_ascii_case(&path));
    state.save_config(&cfg)
}

pub fn set_tabs(state: &AppState, order: Vec<String>, hidden: Vec<String>) -> Result<(), String> {
    let mut cfg = state.config()?;
    cfg.tab_order = order;
    cfg.hidden_tabs = hidden;
    state.save_config(&cfg)
}

/// The name of a picture chosen in PortBox for a port that has pictures of its own.
const CHOSEN: &str = "portbox-title";

/// Take a picture for a game's tile; it is copied to data/titlescreens/<machine>/<folder>.<ext>. A port with a picture
/// in its own `.titlescreen` shows that one first, so there it goes beside it, as the newest (the others are kept).
pub fn set_title_image(state: &AppState, id: &str, file: &Path) -> Result<(), String> {
    let g = state.game(id)?;
    let ext = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "png".into());
    let own = if g.family == "pc" { None } else { own_titlescreen(Path::new(&g.dir)) };
    let (dir, name) = match own.as_ref().and_then(|p| p.parent()) {
        Some(d) => (d.to_path_buf(), CHOSEN),
        None => (state.data.join("titlescreens").join(&g.family), g.folder.as_str()),
    };
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let bytes = fs::read(file).map_err(|e| e.to_string())?; // before the old one goes: it may be the very file chosen
    for old in IMAGE_EXTS {
        let _ = fs::remove_file(dir.join(format!("{name}.{old}")));
    }
    fs::write(dir.join(format!("{name}.{ext}")), bytes).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn launch(state: &Arc<AppState>, id: String) -> Result<(), String> {
    let g = state.game(&id)?;
    if !state.running.lock().unwrap().insert(id.clone()) {
        return Err(format!("{} is already running", g.title));
    }
    let fail = |state: &AppState, msg: String| {
        state.running.lock().unwrap().remove(&id);
        Err(msg)
    };
    if !g.exe.is_file() {
        return fail(state, format!("{} is not there. If the game was moved, drop its folder{} on this window.", g.exe.display(), if g.family == "pc" { " or its .exe" } else { "" }));
    }
    let folder = match if g.family == "pc" { Ok(None) } else { game_folder(Path::new(&g.dir), &g.exe) } {
        Ok(f) => f,
        Err(e) => return fail(state, e),
    };
    let dir = g.exe.parent().unwrap().to_path_buf();
    let settings = dir.join("settings.ini");
    let is_pc = g.family == "pc"; // a PC game's files are its own: no settings layer, no log
    if is_pc {
        return match crate::pcrun::start(&g.exe, g.args.trim()) {
            Ok(Some(mut run)) => {
                watch_with(state, id, run.pid, move |now| run.wait(now), None);
                Ok(())
            }
            // An address given to another program (Steam): it was played, but when it ends cannot be known.
            Ok(None) => {
                count_play(state, &id, now());
                state.running.lock().unwrap().remove(&id);
                (state.notify)(Event::Started);
                Ok(())
            }
            Err(e) => fail(state, e),
        };
    }
    // Its settings.ini belongs to the launch it runs from. It may have just quit: a moment for Windows to let go of it.
    let mut tries = 0;
    while in_use(&g.exe) {
        tries += 1;
        if tries == 10 {
            return fail(state, format!("{} is already running, though not from this window. Quit it first.", g.title));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    restore_overrides(&settings); // a launch that never finished
    if let Err(e) = first_settings(&settings, &g.family)
        .and_then(|_| apply_overrides(&settings, &global_for(&state.global(), &g.family, &g.board), &defaults_of(state, &g)))
    {
        return fail(state, e);
    }

    let mut cmd = if is_pce_marker(&g.exe) {
        match pce_command(&dir) {
            Ok(c) => c,
            Err(e) => {
                restore_overrides(&settings);
                return fail(state, e);
            }
        }
    } else {
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut c = Command::new(&g.exe);
        #[cfg_attr(not(windows), allow(unused_variables))]
        if let Some(args) = port_args(Path::new(&g.dir), &g.exe) {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.raw_arg(args);
            }
        }
        if let Some(f) = folder {
            c.arg(f);
        }
        c
    };
    cmd.current_dir(&dir).stdin(Stdio::null());
    match fs::File::create(dir.join(LOG_FILE)).and_then(|f| Ok((f.try_clone()?, f))) {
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
            return fail(state, format!("cannot start {}: {e}", g.exe.display()));
        }
    };
    watch(state, id, child, Some(settings));
    Ok(())
}

fn count_play(state: &AppState, id: &str, started: u64) {
    let _l = state.lock.lock().unwrap();
    // Not counted while library.json cannot be read.
    if let Ok(mut stats) = state.stats() {
        let s = stats.entry(id.to_string()).or_default();
        s.play_count += 1;
        s.last_played = started;
        state.save_stats(&stats);
    }
}

pub fn watch(state: &Arc<AppState>, id: String, mut child: std::process::Child, settings: Option<PathBuf>) {
    watch_with(state, id, child.id(), move |_| child.wait().ok().and_then(|s| s.code()).unwrap_or(-1), settings);
}

/// Count the play, then wait for the game to quit: put the game's own settings back (`settings`), add the play time and
/// bring PortBox back. `wait` gives its exit code, and tells which program is the game once a launcher hands over to it.
pub fn watch_with(state: &Arc<AppState>, id: String, pid: u32, mut wait: impl FnMut(&dyn Fn(u32)) -> i32 + Send + 'static, settings: Option<PathBuf>) {
    let started = now();
    count_play(state, &id, started);
    state.programs.lock().unwrap().insert(id.clone(), (pid, false));
    (state.notify)(Event::Started);
    let state = state.clone();
    std::thread::spawn(move || {
        let status = wait(&|pid| if let Some(p) = state.programs.lock().unwrap().get_mut(&id) { p.0 = pid });
        // `wait` still holds the program's handle here, so until this line no other program could have its number.
        let closed = state.programs.lock().unwrap().remove(&id).map_or(false, |p| p.1);
        if let Some(settings) = &settings {
            restore_overrides(settings);
        }
        {
            let _l = state.lock.lock().unwrap();
            if let Ok(mut stats) = state.stats() {
                stats.entry(id.clone()).or_default().playtime_secs += now().saturating_sub(started);
                state.save_stats(&stats);
            }
        }
        state.running.lock().unwrap().remove(&id);
        // One closed from here did not fail, whatever it says.
        let code = if closed { 0 } else { status };
        drop(wait);
        (state.notify)(Event::Exited { id, code });
    });
}

/// Wait until every game started here has quit and `watch` has put its settings back: PortBox, closed, ends only then.
pub fn wait_for_games(state: &AppState) {
    while !state.running.lock().unwrap().is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// Close a running game: ask its windows first, as their X does, so it can save its settings; end it (and what it started)
/// if it is still there after `patience`. What follows is as after any game: settings put back, play time counted.
pub fn close_game(state: &AppState, id: &str, patience: std::time::Duration) -> Result<(), String> {
    let end = |force: bool| -> Result<bool, String> {
        // The lock keeps the number the game's: `watch` cannot let go of the program meanwhile.
        let mut programs = state.programs.lock().unwrap();
        let Some(p) = programs.get_mut(id) else { return Ok(false) };
        p.1 = true;
        let mut cmd = if cfg!(windows) { Command::new("taskkill") } else { Command::new("kill") };
        if cfg!(windows) {
            cmd.args(["/PID", &p.0.to_string(), "/T"]);
            if force {
                cmd.arg("/F");
            }
        } else {
            cmd.args([if force { "-KILL" } else { "-INT" }, &p.0.to_string()]);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|_| true).map_err(|e| format!("cannot close it: {e}"))
    };
    if !end(false)? {
        return Err("The game is not running.".into());
    }
    let until = std::time::Instant::now() + patience;
    while std::time::Instant::now() < until {
        if !state.programs.lock().unwrap().contains_key(id) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    end(true)?;
    for _ in 0..20 {
        if !state.programs.lock().unwrap().contains_key(id) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err("It could not be closed. A game that runs as administrator can only be closed from itself.".into())
}

/// A program that runs cannot be opened for writing (a sharing violation, not a folder that may not be written to): its
/// game may have been started by another PortBox, which puts its settings back itself.
pub fn in_use(exe: &Path) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    cfg!(windows) && fs::OpenOptions::new().write(true).open(exe).err().and_then(|e| e.raw_os_error()) == Some(SHARING_VIOLATION)
}

/// Restore files left by launches that never finished (PortBox closed or crashed while a game ran).
pub fn recover_in(dirs: &[PathBuf]) {
    for d in dirs {
        if let Some(exe) = port_exe(d) {
            let settings = exe.with_file_name("settings.ini");
            if settings.with_file_name(RESTORE_FILE).is_file() && !in_use(&exe) {
                restore_overrides(&settings);
            }
        }
    }
}

/// PortBox's state, with its data folder in place. The slow part of a start is `prepare`.
pub fn open(notify: impl Fn(Event) + Send + Sync + 'static) -> Arc<AppState> {
    let data = home_dir().join("data");
    let _ = fs::create_dir_all(&data);
    Arc::new(AppState { data, meta: Meta::load(), games: Mutex::default(), running: Mutex::default(), programs: Mutex::default(), lock: Mutex::default(), notify: Box::new(notify) })
}

/// First start's list, and settings left behind by launches that never finished. Gives how many folders and programs were found at
/// a new place, when PortBox was moved with them.
pub fn prepare(state: &AppState) -> usize {
    let file = state.data.join("portbox.json");
    if !file.is_file() {
        let _ = write_json(&file, &default_config(&home_dir()));
    }
    // A file that cannot be read is left alone, for its mistake to be mended.
    let Ok(cfg) = state.config() else { return 0 };
    let _ = daily_copy(state, &today()); // as they were before this
    // Written back so a setting added in a newer PortBox (play_button_opacity...) shows in the file, to be edited there.
    let _ = write_json(&file, &cfg);
    let found = settle(state, &home_dir());
    let _ = migrate_global(state);
    let cfg = state.config().unwrap_or(cfg);
    let mut dirs: Vec<PathBuf> = cfg.games.iter().map(PathBuf::from).collect();
    for root in &cfg.ports_dirs {
        dirs.extend(find_games(Path::new(root)));
    }
    recover_in(&dirs);
    found
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn test_state(name: &str) -> Arc<AppState> {
        let root = std::env::temp_dir().join(format!("pb-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Arc::new(AppState { data: root, meta: Meta::load(), games: Mutex::default(), running: Mutex::default(), programs: Mutex::default(), lock: Mutex::default(), notify: Box::new(|_| {}) })
    }

    #[test]
    fn daily_copies() {
        let s = test_state("daily");
        assert!(!daily_copy(&s, "2026-12-01").unwrap(), "nothing to copy yet");
        set_theme(&s, "Amber".into()).unwrap();
        toggle_favorite(&s, "nes/x".into()).unwrap();
        assert!(daily_copy(&s, "2026-12-01").unwrap());
        // The day's first state is the one kept.
        set_theme(&s, "Gold".into()).unwrap();
        fs::write(s.data.join("global.ini"), "[video]\nfullscreen = 1\n").unwrap();
        assert!(!daily_copy(&s, "2026-12-01").unwrap());
        for d in 2..=13 {
            assert!(daily_copy(&s, &format!("2026-12-{d:02}")).unwrap());
        }
        let l = dailies(&s.data);
        assert_eq!((l.len(), l[0].as_str(), l[9].as_str()), (10, "2026-12-13", "2026-12-04"));
        // A damaged file makes no copy, so the good ones stay.
        let good = fs::read(s.data.join("portbox.json")).unwrap();
        fs::write(s.data.join("portbox.json"), "{ oops").unwrap();
        assert!(!daily_copy(&s, "2026-12-14").unwrap());
        // Going back works even then, and keeps what was there.
        let kept = restore_daily(&s, "2026-12-13").unwrap();
        assert_eq!(fs::read(s.data.join("portbox.json")).unwrap(), good);
        assert_eq!(fs::read_to_string(kept.join("portbox.json")).unwrap(), "{ oops");
        assert!(s.stats().unwrap()["nes/x"].favorite);
        assert!(restore_daily(&s, "2026-12-01").is_err() && restore_daily(&s, "..").is_err());
        let _ = fs::remove_dir_all(&s.data);
    }

    #[test]
    fn edit_several_pc_games_and_undo() {
        let s = test_state("bulk");
        let pc = |n: &str, dev: &str| PcGame { exe: format!("X:\\{n}\\{n}.exe"), title: n.into(), developer: dev.into(), args: "-w".into(), ..Default::default() };
        s.save_config(&Config { pc_games: vec![pc("a", "Playstation"), pc("b", "Wii"), pc("c", "Wii")], ..Default::default() }).unwrap();
        let ids: HashSet<String> = ["a", "b"].iter().map(|n| format!("pc/{}", pc_key(&format!("X:\\{n}\\{n}.exe")))).collect();
        let old = edit_info(&s, &ids, &[None, None, None, Some("nobody".into()), Some("Racing".into())], None).unwrap();
        let g = s.config().unwrap().pc_games;
        assert_eq!(g.iter().map(|g| (g.genre.as_str(), g.developer.as_str())).collect::<Vec<_>>(), [("Racing", "Playstation"), ("Racing", "Wii"), ("", "Wii")]);
        assert!(g.iter().all(|g| g.args == "-w" && !g.title.is_empty()));
        put_info(&s, old).unwrap();
        assert!(s.config().unwrap().pc_games.iter().all(|g| g.genre.is_empty()));
        let _ = fs::remove_dir_all(&s.data);
    }

    /// Several games picked and a Platform typed: they move to that tab, new or not, keep their labels, and Undo puts them back.
    #[test]
    fn a_typed_platform_moves_the_games() {
        let s = test_state("typed-tab");
        let dir = s.data.join("ports").join("Black Tiger");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("BlktigerPort.exe"), b"").unwrap();
        let pc = PcGame { exe: "X:\\a\\a.exe".into(), title: "a".into(), developer: "Arcade".into(), ..Default::default() };
        s.save_config(&Config { pc_games: vec![pc], ports_dirs: vec![s.data.join("ports").to_string_lossy().into_owned()], ..Default::default() }).unwrap();
        let shown = || { let mut v: Vec<_> = library(&s).unwrap().games.into_iter().map(|g| (g.title, g.tab_name, g.platform)).collect(); v.sort(); v };
        let ids: HashSet<String> = library(&s).unwrap().games.into_iter().map(|g| g.id).collect();
        assert_eq!(ids.len(), 2);
        let go = |to: &str| edit_info(&s, &ids, &Edit::default(), Some(to));
        // A name no tab has makes one; the labels stay.
        let own = shown();
        let old = go("Coin Op").unwrap();
        assert_eq!((old.moves.len(), old.moved_to.as_str()), (2, "Coin Op"));
        let before = shown();
        assert!(before.iter().all(|g| g.1 == "Coin Op"));
        assert_eq!(before.iter().map(|g| &g.2).collect::<Vec<_>>(), own.iter().map(|g| &g.2).collect::<Vec<_>>());
        put_info(&s, old).unwrap();
        assert_eq!(shown(), own);
        assert!(s.config().unwrap().platform_names.is_empty());
        go("Coin Op").unwrap();
        assert!(shown() == before && go("coin-op").unwrap().moves.is_empty() && shown() == before);
        assert!(go("!!").is_err() && shown() == before);
        let old = go("pc ports").unwrap();
        assert_eq!((old.moves.len(), old.moved_to.as_str()), (2, "PC Ports"));
        let after = shown();
        assert!(after.iter().all(|g| g.1 == "PC Ports"));
        assert_eq!(after.iter().map(|g| &g.2).collect::<Vec<_>>(), before.iter().map(|g| &g.2).collect::<Vec<_>>());
        assert!(s.config().unwrap().platform_names.is_empty());
        put_info(&s, old).unwrap();
        assert_eq!(shown(), before);
        // The label alone moves nothing; an emptied Platform puts each back under its own.
        let mut e = Edit::default();
        e[2] = Some("Williams".into());
        assert!(edit_info(&s, &ids, &e, None).unwrap().moves.is_empty());
        assert!(shown().iter().all(|g| g.1 == "Coin Op" && g.2 == "Williams"));
        go("").unwrap();
        assert!(shown().iter().map(|g| &g.1).eq(own.iter().map(|g| &g.1)));
        let _ = fs::remove_dir_all(&s.data);
    }

    /// PortBox and its games copied to another computer: what is dropped takes the place of what is missing.
    #[test]
    fn dropped_games_replace_missing_ones() {
        let s = test_state("moved");
        let real = fs::canonicalize(&s.data).unwrap();
        let real = PathBuf::from(real.to_string_lossy().trim_start_matches(r"\\?\"));
        let make = |at: &str| { let p = real.join(at.replace('/', "\\")); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(&p, b"").unwrap(); p };
        let pc = |exe: &str, title: &str| PcGame { exe: exe.into(), title: title.into(), args: "-w".into(), ..Default::default() };
        let old = |g: &PcGame| format!("pc/{}", pc_key(&g.exe));
        let (a, b, c, d) = (pc(r"Q:\old\Alpha\Alpha.exe", "A"), pc(r"Q:\old\Beta\bin\Beta.exe", "B"), pc(r"Q:\old\Gamma\game.exe", "C"), pc(r"Q:\old\Delta\game.exe", "D"));
        s.save_config(&Config { pc_games: vec![a.clone(), b.clone(), c.clone(), d.clone()], games: vec![r"Q:\old\Black Tiger".into()],
            platform_moves: BTreeMap::from([(old(&a), "coinop".into())]), platform_names: BTreeMap::from([("coinop".into(), "Coin Op".into())]), ..Default::default() }).unwrap();
        toggle_favorite(&s, old(&a)).unwrap();
        make(&format!("titlescreens/pc/{}.png", pc_key(&a.exe)));
        let add = |p: &Path| add_path(&s, p.to_string_lossy().into_owned());
        let exe = |t: &str| PathBuf::from(&s.config().unwrap().pc_games.iter().find(|g| g.title == t).unwrap().exe);
        library(&s).unwrap();

        // Its program dropped, from a renamed folder: the same tile, with all it had.
        let at = make("new/Alpha 2/Alpha.exe");
        assert_eq!(add(&at).unwrap().kind, "moved");
        assert_eq!((exe("A"), s.config().unwrap().pc_games.len()), (at.clone(), 4));
        let g = library(&s).unwrap().games.into_iter().find(|g| g.title == "A").unwrap();
        assert!(g.stats.favorite && g.tab == "coinop" && g.args == "-w" && g.image_path.is_some());
        assert_eq!(add(&at).unwrap().kind, "pc", "nothing is missing any more");

        // A name many games have needs its folder too.
        assert_eq!(add(&make("new/Other/game.exe")).unwrap().kind, "pc");
        let at = make("new/games/Gamma/game.exe");
        assert_eq!(add(at.parent().unwrap()).unwrap().kind, "moved");
        assert_eq!((exe("C"), exe("D")), (at, PathBuf::from(&d.exe)));

        // Added a second time by an older PortBox: dropped again, the two become one. The folder of folders finds the rest.
        let (at_b, at_d) = (make("new/games/Beta/bin/Beta.exe"), make("new/games/Delta/game.exe"));
        let mut cfg = s.config().unwrap();
        cfg.pc_games.push(PcGame { exe: at_b.to_string_lossy().into_owned(), developer: "Wii".into(), ..Default::default() });
        s.save_config(&cfg).unwrap();
        assert_eq!(add(&real.join("new").join("games")).unwrap().moved, 2);
        assert_eq!((exe("B"), exe("D"), s.config().unwrap().pc_games.len()), (at_b, at_d, 5));
        assert!(add(&real.join("new").join("games")).is_err());

        // A port: the old place is forgotten, the new one is played.
        let port = make("ports here/Black Tiger/BlktigerPort.exe");
        assert_eq!(add(port.parent().unwrap()).unwrap().kind, "game");
        assert_eq!(s.config().unwrap().games, [port.parent().unwrap().to_string_lossy()]);
        assert_eq!(library(&s).unwrap().games.iter().find(|g| g.family == "blktiger").unwrap().exe, port);
        let _ = fs::remove_dir_all(&s.data);
    }

    #[test]
    fn a_copied_type_x_port_finds_its_game() {
        let s = test_state("game-path");
        let port = s.data.join("ports").join("Raiden IV");
        let exe = port.join("b").join("Release").join("TypeXPort.exe");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        assert_eq!(game_folder(&port, &exe), Ok(None));
        fs::write(exe.with_file_name("game.path"), b"Q:\\old\\games\\Raiden IV [Type X\xb2]\n").unwrap();
        assert!(game_folder(&port, &exe).unwrap_err().contains("Raiden IV [Type X²]"));
        let game = s.data.join("games").join("Raiden IV [Type X²]");
        fs::create_dir_all(&game).unwrap();
        assert_eq!(game_folder(&port, &exe), Ok(Some(game.clone())));
        fs::write(exe.with_file_name("game.path"), game.to_string_lossy().as_bytes()).unwrap();
        assert_eq!(game_folder(&port, &exe), Ok(None), "it is where the port looks");

        // A port called what its game folder is: the port's own folder is not the game's, with or without port.json.
        let port = s.data.join("ports").join("Street Fighter IV");
        let exe = port.join("b").join("Release").join("TypeXPort.exe");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, b"").unwrap();
        fs::write(exe.with_file_name("game.path"), b"Q:\\old\\games\\Street Fighter IV\n").unwrap();
        assert!(game_folder(&port, &exe).is_err());
        fs::write(port.join("port.json"), r#"{"executable": "launcher.exe"}"#).unwrap();
        assert!(game_folder(&port, &exe).unwrap_err().contains("launcher.exe"));
        let game = s.data.join("games").join("Street Fighter IV");
        fs::create_dir_all(&game).unwrap();
        assert!(game_folder(&port, &exe).is_err(), "an empty folder is not the game");
        fs::write(game.join("launcher.exe"), b"").unwrap();
        assert_eq!(game_folder(&port, &exe), Ok(Some(game)));
        let inside = port.join("Street Fighter IV");
        fs::create_dir_all(&inside).unwrap();
        fs::write(inside.join("launcher.exe"), b"").unwrap();
        assert_eq!(game_folder(&port, &exe), Ok(Some(inside)));
        let _ = fs::remove_dir_all(&s.data);
    }

    /// Several games picked and removed: each kind goes its own way, a running one stays, and no file is touched.
    #[test]
    fn remove_several_games() {
        let s = test_state("remove-several");
        let port = |at: &str| {
            let dir = s.data.join(at);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("BlktigerPort.exe"), b"").unwrap();
            dir
        };
        let (found, added) = (port("ports/Black Tiger"), port("own/Black Tiger Too"));
        let pc = |n: &str| PcGame { exe: format!("X:\\{n}\\{n}.exe"), title: n.into(), ..Default::default() };
        s.save_config(&Config { pc_games: vec![pc("a"), pc("b"), pc("c")], games: vec![added.to_string_lossy().into_owned()],
            ports_dirs: vec![s.data.join("ports").to_string_lossy().into_owned()], ..Default::default() }).unwrap();
        let games = library(&s).unwrap().games;
        assert_eq!(games.len(), 5);
        let id = |t: &str| games.iter().find(|g| g.title == t).unwrap().id.clone();
        s.running.lock().unwrap().insert(id("b"));
        let ids: HashSet<String> = games.iter().map(|g| g.id.clone()).filter(|i| *i != id("c")).collect();
        assert_eq!(remove_games(&s, &ids).unwrap(), (3, 1));
        let mut left: Vec<_> = library(&s).unwrap().games.into_iter().map(|g| g.title).collect();
        left.sort();
        assert_eq!(left, ["b", "c"]);
        let cfg = s.config().unwrap();
        assert!(cfg.games.is_empty() && cfg.removed_games.len() == 1);
        assert!(found.join("BlktigerPort.exe").exists() && added.join("BlktigerPort.exe").exists());
        assert!(remove_game(&s, id("b")).is_err() && remove_game(&s, id("c")).is_ok());
        let _ = fs::remove_dir_all(&s.data);
    }

    /// A deleted port's folder goes and is forgotten; nothing else goes with it, and a folder that is more than a port stays.
    #[test]
    fn deleting_ports() {
        let s = test_state("delete");
        let port = |at: &str| {
            // Joined part by part, for the separators a scan gives.
            let dir = at.split('/').fold(s.data.clone(), |d, part| d.join(part));
            fs::create_dir_all(dir.join("Release")).unwrap();
            fs::write(dir.join("Release").join("NesPort.exe"), b"").unwrap();
            dir.to_string_lossy().into_owned()
        };
        let (found, twin, added) = (port("ports/Game"), port("ports/Game 2"), port("own/Added"));
        let (outer, inner, project, root) = (port("own/Outer"), port("own/Outer/more/Inner"), port("own/Project"), port("root"));
        fs::create_dir_all(Path::new(&project).join(".git")).unwrap();
        let pc = PcGame { exe: s.data.join("pc").join("x.exe").to_string_lossy().into_owned(), ..Default::default() };
        s.save_config(&Config { ports_dirs: vec![s.data.join("ports").to_string_lossy().into_owned(), root.clone()],
            games: vec![added.clone(), outer.clone(), inner.clone(), project.clone()], pc_games: vec![pc], ..Default::default() }).unwrap();
        let id = |dir: &str| library(&s).unwrap().games.into_iter().find(|g| g.dir == dir).unwrap().id;
        let rm = |d: &Path| fs::remove_dir_all(d).map_err(|e| e.to_string());
        let never = |_: &Path| -> Result<(), String> { panic!("must not be deleted") };

        for (dir, why) in [(&outer, "another game"), (&project, "a project"), (&root, "ports folders")] {
            let e = delete_port(&s, &id(dir), dir, never).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
        let pc = library(&s).unwrap().games.into_iter().find(|g| g.family == "pc").unwrap();
        assert!(delete_port(&s, &pc.id, &pc.dir, never).is_err());
        assert!(delete_port(&s, &id(&found), &twin, never).is_err(), "not the folder asked about");
        let running = id(&found); // before the lock, which reading the library takes too
        s.running.lock().unwrap().insert(running.clone());
        assert!(delete_port(&s, &id(&found), &found, never).unwrap_err().contains("is running"));
        assert!(s.running.lock().unwrap().remove(&running), "still running");

        // One that fails stays in the library, and can be started again.
        assert!(delete_port(&s, &id(&added), &added, |_| Err("no".into())).is_err());
        assert!(s.config().unwrap().games.contains(&added) && s.running.lock().unwrap().is_empty());

        delete_port(&s, &id(&added), &added, rm).unwrap();
        delete_port(&s, &id(&found), &found, rm).unwrap();
        assert!(!Path::new(&added).exists() && !Path::new(&found).exists() && Path::new(&twin).exists());
        let cfg = s.config().unwrap();
        assert!(!cfg.games.contains(&added) && cfg.games.len() == 3 && cfg.removed_games.is_empty());
        // Put back, a port of a ports folder is found again.
        assert!(!library(&s).unwrap().games.iter().any(|g| g.dir == found));
        port("ports/Game");
        assert!(library(&s).unwrap().games.iter().any(|g| g.dir == found));
        let _ = fs::remove_dir_all(&s.data);
    }

    /// Several at once: one that may not go, or fails, does not keep the others.
    #[test]
    fn deleting_several_ports() {
        let s = test_state("delete-several");
        let dirs: Vec<String> = ["A", "B", "C", "D", "E"].iter().map(|n| {
            let dir = s.data.join("own").join(n);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("NesPort.exe"), b"").unwrap();
            dir.to_string_lossy().into_owned()
        }).collect();
        fs::create_dir_all(Path::new(&dirs[1]).join(".git")).unwrap();
        s.save_config(&Config { games: dirs.clone(), ..Default::default() }).unwrap();
        let games = library(&s).unwrap().games;
        let picked: Vec<(String, String)> = dirs[..4].iter().map(|d| (games.iter().find(|g| g.dir == *d).unwrap().id.clone(), d.clone())).collect();
        let (gone, kept) = delete_ports(&s, &picked, |d| if d.ends_with("C") { Err("held open".into()) } else { fs::remove_dir_all(d).map_err(|e| e.to_string()) });
        assert_eq!((gone, kept.len()), (2, 2), "{kept:?}");
        assert!(kept[0].contains("a project") && kept[1] == "held open");
        assert_eq!(dirs.iter().map(|d| Path::new(d).exists()).collect::<Vec<_>>(), [false, true, true, false, true]);
        assert_eq!(s.config().unwrap().games, [dirs[1].clone(), dirs[2].clone(), dirs[4].clone()]);
        assert!(s.running.lock().unwrap().is_empty());
        let _ = fs::remove_dir_all(&s.data);
    }

    /// cargo test -- --ignored recycle: leaves a small folder in this PC's Recycle Bin.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn recycle_a_folder() {
        let s = test_state("recycle");
        let (dir, beside) = (s.data.join("PortBox test é"), s.data.join("PortBox test é 2"));
        for d in [&dir, &beside] {
            fs::create_dir_all(d.join("Release")).unwrap();
            fs::write(d.join("Release").join("NesPort.exe"), b"test").unwrap();
        }
        // A file held open by another: an error, and nothing lost.
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("Release").join("NesPort.exe")).unwrap();
        let e = recycle(&dir, 0).unwrap_err();
        println!("{e}");
        drop(held);
        assert!(dir.join("Release").join("NesPort.exe").is_file());
        recycle(&dir, 0).unwrap();
        assert!(!dir.exists() && beside.join("Release").join("NesPort.exe").is_file());
        let _ = fs::remove_dir_all(&s.data);
    }

    #[test]
    fn edit_ports() {
        let s = test_state("ports");
        let dir = s.data.join("ports").join("Sonic The Hedgehog (USA, Europe)");
        fs::create_dir_all(dir.join("Release")).unwrap();
        fs::write(dir.join("Release").join("GenesisPort.exe"), b"").unwrap();
        s.save_config(&Config { ports_dirs: vec![s.data.join("ports").to_string_lossy().into_owned()], ..Default::default() }).unwrap();
        let game = || library(&s).unwrap().games.remove(0);
        let g = game();
        let ids = HashSet::from([g.id.clone()]);
        let set = |i: usize, v: &str| { let mut e = Edit::default(); e[i] = Some(v.into()); e };
        let mut e = set(0, "Sonic 1");
        (e[1], e[2], e[3]) = (Some("1991".into()), Some("Mega Drive".into()), Some("Sonic Team".into()));
        let old = edit_info(&s, &ids, &e, None).unwrap();
        let n = game();
        assert_eq!((n.title.as_str(), n.year.as_str(), n.platform.as_str(), n.developer.as_str()), ("Sonic 1", "1991", "Mega Drive", "Sonic Team"));
        // Nothing but its words changed: the same game, board, picture and settings.
        assert_eq!((&n.id, &n.board, &n.board_name, &n.full_title, &n.genre), (&g.id, &g.board, &g.board_name, &g.full_title, &g.genre));
        // Emptied, or typed as it was: PortBox's own again.
        edit_info(&s, &ids, &set(0, ""), None).unwrap();
        edit_info(&s, &ids, &set(2, &g.platform), None).unwrap();
        let n = game();
        assert_eq!((&n.title, &n.platform, n.developer.as_str(), n.edited), (&g.title, &g.platform, "Sonic Team", true));
        put_info(&s, old).unwrap();
        assert!(s.config().unwrap().port_details.is_empty() && !game().edited && game().title == g.title);
        let _ = fs::remove_dir_all(&s.data);
    }

    /// Closing a game that does not react ends it, and what follows a quit follows: here, that it is no longer known to run.
    #[test]
    fn close_a_running_game() {
        let s = test_state("close");
        let child = if cfg!(windows) { Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn() } else { Command::new("sleep").arg("60").spawn() }.unwrap();
        s.running.lock().unwrap().insert("pc/x".into());
        watch(&s, "pc/x".into(), child, None);
        close_game(&s, "pc/x", std::time::Duration::from_millis(600)).unwrap();
        for _ in 0..50 {
            if s.running.lock().unwrap().is_empty() { break }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(s.running.lock().unwrap().is_empty() && s.programs.lock().unwrap().is_empty());
        assert!(close_game(&s, "pc/x", std::time::Duration::ZERO).is_err());
        let _ = fs::remove_dir_all(&s.data);
    }

    /// Editing global.ini by hand while PortBox is open: a change in Settings writes that change alone.
    #[test]
    fn global_ini_edited_by_hand_is_kept() {
        let s = test_state("handedit");
        let file = s.data.join("global.ini");
        let map = |v: &[(&str, &str, &str)]| v.iter().fold(IniMap::new(), |mut m, (s, k, v)| { m.entry(s.to_string()).or_default().insert(k.to_string(), v.to_string()); m });
        let first = map(&[("video", "fullscreen", "1"), ("audio", "volume", "50")]);
        change_global(&s, &IniMap::new(), &first).unwrap();
        assert!(fs::read_to_string(&file).unwrap().starts_with("# PortBox global settings"));
        // By hand: one value changed, one added, one comment, and a byte order mark.
        let by_hand = fs::read_to_string(&file).unwrap().replace("volume = 50", "volume = 70 ; quieter at night\r\nmute = 0") + "# mine\r\n[cps2/board]\r\nregion = 2\r\n";
        fs::write(&file, format!("\u{feff}{by_hand}")).unwrap();
        // Settings, which has not seen that, changes one value and clears none.
        let mut second = first.clone();
        second.get_mut("video").unwrap().insert("fullscreen".into(), "2".into());
        change_global(&s, &first, &second).unwrap();
        assert_eq!(read_global(&s).unwrap(), map(&[("video", "fullscreen", "2"), ("audio", "volume", "70"), ("audio", "mute", "0"), ("cps2/board", "region", "2")]));
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("# mine") && text.contains("; quieter at night"), "{text}");
        // One set back to "Game setting" goes, written twice or not.
        fs::write(&file, text.replace("fullscreen = 2", "fullscreen = 2\r\nfullscreen = 1")).unwrap();
        change_global(&s, &second, &first.iter().filter(|x| x.0 == "audio").map(|(a, b)| (a.clone(), b.clone())).collect()).unwrap();
        assert!(!fs::read_to_string(&file).unwrap().contains("fullscreen"));
        // A file that cannot be read as text is left alone, not taken for an empty one.
        let bad = [0xffu8, 0xfe, b'[', 0, b'v', 0];
        fs::write(&file, bad).unwrap();
        assert!(read_global(&s).is_err() && change_global(&s, &IniMap::new(), &first).is_err());
        assert_eq!(fs::read(&file).unwrap(), bad);
        // Deleted by hand: nothing is set.
        fs::remove_file(&file).unwrap();
        assert!(read_global(&s).unwrap().is_empty());
        let _ = fs::remove_dir_all(&s.data);
    }

    /// A port that runs already, started by another PortBox or by hand, is not started again, and its files are left alone.
    #[cfg(windows)]
    #[test]
    fn a_port_running_elsewhere_is_left_alone() {
        let s = test_state("elsewhere");
        let dir = s.data.join("ports").join("Some Game").join("b").join("Release");
        fs::create_dir_all(&dir).unwrap();
        let (exe, settings) = (dir.join("TypeXPort.exe"), dir.join("settings.ini"));
        // Windows' own ping stands in: it runs for as long as it is told to, and ends at once when told nothing.
        fs::copy(Path::new(&std::env::var("SystemRoot").unwrap()).join("System32").join("PING.EXE"), &exe).unwrap();
        fs::write(&settings, "[video]\r\nwindow_scale = 2\r\n").unwrap();
        change_global(&s, &IniMap::new(), &IniMap::from([("video".into(), BTreeMap::from([("window_scale".to_string(), "4".to_string())]))])).unwrap();
        add_path(&s, s.data.join("ports").to_string_lossy().into_owned()).unwrap();
        let id = library(&s).unwrap().games[0].id.clone();
        // The other launch, with Settings' value in the port's file and a note of what it replaced.
        apply_overrides(&settings, &s.global(), &port_defaults("typex", "typex")).unwrap();
        let files = || (fs::read_to_string(&settings).unwrap(), fs::read_to_string(settings.with_file_name(RESTORE_FILE)).unwrap());
        let before = files();
        assert!(!in_use(&exe));
        let mut other = Command::new(&exe).args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        assert!(in_use(&exe));
        let e = launch(&s, id.clone()).unwrap_err();
        assert!(e.contains("already running"), "{e}");
        assert!(s.running.lock().unwrap().is_empty());
        assert_eq!(files(), before);
        // Once it has quit, the port starts, and closing waits until its settings are back and its play is counted.
        other.kill().unwrap();
        other.wait().unwrap();
        launch(&s, id.clone()).unwrap();
        wait_for_games(&s);
        assert_eq!(IniDoc::load(&settings).get("video", "window_scale").unwrap(), "2");
        assert!(!settings.with_file_name(RESTORE_FILE).exists());
        assert_eq!(s.stats().unwrap()[&id].play_count, 1);
        let _ = fs::remove_dir_all(&s.data);
    }

    /// A mistake in a file edited by hand must not cost what it holds.
    #[test]
    fn damaged_files_are_not_saved_over() {
        let root = std::env::temp_dir().join(format!("pb-damaged-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let s = AppState { data: root.clone(), meta: Meta::load(), games: Mutex::default(), running: Mutex::default(), programs: Mutex::default(), lock: Mutex::default(), notify: Box::new(|_| {}) };
        let (cfg, lib) = (root.join("portbox.json"), root.join("library.json"));
        // No file yet: the defaults, and it can be saved.
        assert!(library(&s).is_ok());
        set_theme(&s, "Amber".into()).unwrap();
        // A stray comma: every change is refused, and the file stays as it is, also at a start.
        let bad = "{\n  \"theme\": \"Amber\",\n  \"ports_dirs\": [\"X:\\\\ports\",]\n}";
        fs::write(&cfg, bad).unwrap();
        let e = set_theme(&s, "Gold".into()).unwrap_err();
        assert!(e.contains("portbox.json") && e.contains("line 3"), "{e}");
        assert!(set_folded(&s, vec![]).is_err() && set_tabs(&s, vec![], vec![]).is_err() && remove_path(&s, "X".into()).is_err());
        assert!(add_pc(&s, &cfg).is_err() && restore_game(&s, "X".into()).is_err());
        assert!(library(&s).is_err());
        prepare(&s);
        assert_eq!(fs::read_to_string(&cfg).unwrap(), bad);
        // Mended, and saved by an editor that adds a byte order mark.
        fs::write(&cfg, format!("\u{feff}{}", bad.replace(",]", "]"))).unwrap();
        set_theme(&s, "Gold".into()).unwrap();
        let c = s.config().unwrap();
        assert_eq!((c.theme.as_str(), c.ports_dirs.len()), ("Gold", 1));
        // Favorites and play times: the library still opens, says so, and leaves the file alone.
        fs::write(&lib, "{ \"pc/x\": { \"favorite\": true }").unwrap();
        assert!(toggle_favorite(&s, "pc/y".into()).is_err());
        assert!(library(&s).unwrap().warning.unwrap().contains("library.json"));
        assert_eq!(fs::read_to_string(&lib).unwrap(), "{ \"pc/x\": { \"favorite\": true }");
        let _ = fs::remove_dir_all(root);
    }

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
        // It wins over the common folder's, which is used when the port has none of its own.
        fs::create_dir_all(data.join("titlescreens").join("snes")).unwrap();
        fs::write(data.join("titlescreens").join("snes").join("Some Game (USA).jpg"), b"jpg").unwrap();
        assert_eq!(title_image(&data, "snes", &port, "Some Game (USA)"), Some(port.join(".titlescreen").join("shot.PNG")));
        fs::remove_file(port.join(".titlescreen").join("shot.PNG")).unwrap();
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

    #[test]
    fn a_chosen_title_screen_shows() {
        let s = test_state("chosen-title");
        let root = s.data.join("ports-here");
        let port = root.join("Some Game (USA)");
        fs::create_dir_all(&port).unwrap();
        fs::write(port.join("SnesPort.exe"), b"").unwrap();
        let (one, two) = (root.join("one.png"), root.join("two.jpg"));
        fs::write(&one, b"one").unwrap();
        fs::write(&two, b"two").unwrap();
        s.save_config(&Config { ports_dirs: vec![root.to_string_lossy().into_owned()], ..Default::default() }).unwrap();
        let id = "snes/Some Game (USA)";
        let shown = || library(&s).unwrap().games.into_iter().find(|g| g.id == id).unwrap().image_path;
        assert_eq!(shown(), None);
        // No picture of its own: the common folder.
        set_title_image(&s, id, &one).unwrap();
        assert_eq!(shown(), Some(s.data.join("titlescreens").join("snes").join("Some Game (USA).png")));
        // One of its own: the chosen one goes beside it and shows; the port's is kept.
        let own = port.join(".titlescreen").join("Some Game (USA).png");
        fs::create_dir_all(own.parent().unwrap()).unwrap();
        fs::write(&own, b"own").unwrap();
        fs::File::options().write(true).open(&own).unwrap().set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1_000_000)).unwrap();
        assert_eq!(shown(), Some(own.clone()));
        set_title_image(&s, id, &one).unwrap();
        assert_eq!(shown(), Some(port.join(".titlescreen").join("portbox-title.png")));
        set_title_image(&s, id, &two).unwrap();
        assert_eq!(shown(), Some(port.join(".titlescreen").join("portbox-title.jpg")));
        assert!(!port.join(".titlescreen").join("portbox-title.png").exists());
        assert_eq!(fs::read(&own).unwrap(), b"own");
        let _ = fs::remove_dir_all(&s.data);
    }

    #[test]
    fn dashed_titlescreen_names() {
        let root = std::env::temp_dir().join(format!("pb-dashed-title-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let data = root.join("data");
        let pics = data.join("titlescreens").join("genesis");
        fs::create_dir_all(&pics).unwrap();
        let find = |folder: &str| title_image(&data, "genesis", &root.join("ports").join(folder), folder);
        let pic = |name: &str| {
            fs::write(pics.join(name), b"png").unwrap();
            Some(pics.join(name))
        };
        let plain = pic("Air-Diver-Japan.png");
        assert_eq!(find("Air Diver (Japan)"), plain);
        assert_eq!(find("Air Diver (USA)"), None); // another region's is not taken
        // Cut at 40 characters, also where that leaves a dash at the end; the whole name comes first.
        let cut = pic("Earth-Defense-Earth-Defend-The-USA-Asia-.png");
        assert_eq!(find("Earth Defense ~ Earth Defend, The (USA, Asia) (Unl)"), cut);
        let whole = pic("Earth-Defense-Earth-Defend-The-USA-Asia-Unl.png");
        assert_eq!(find("Earth Defense ~ Earth Defend, The (USA, Asia) (Unl)"), whole);
        // The game's own picture, then one under the folder's exact name, win over a dashed one.
        let port = root.join("ports").join("Air Diver (Japan)");
        fs::create_dir_all(&port).unwrap();
        fs::write(port.join("title.png"), b"png").unwrap();
        assert_eq!(find("Air Diver (Japan)"), Some(port.join("title.png")));
        let exact = pic("Air Diver (Japan).png");
        assert_eq!(find("Air Diver (Japan)"), exact);
        assert_eq!(find("~ ()"), None);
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

    pub fn test_game(id: &str, family: &str, folder: &str, image: Option<PathBuf>) -> Game {
        Game {
            id: id.into(),
            folder: folder.into(),
            title: folder.into(),
            full_title: folder.into(),
            family: family.into(),
            family_name: family.into(),
            tab: family.into(),
            tab_name: family.into(),
            board: family.into(),
            board_name: family.into(),
            platform: family.into(),
            own: Details::default(),
            edited: false,
            set: String::new(),
            year: String::new(),
            developer: "Unknown".into(),
            genre: "Other".into(),
            dir: String::new(),
            added: false,
            has_settings: false,
            has_log: false,
            missing: false, since: 0, running: false,
            program: String::new(),
            args: String::new(),
            stats: Stats::default(),
            exe: PathBuf::new(),
            image_path: image,
        }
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
        assert_eq!(write_export(&a, r#"{"tile":300}"#, &zip, &[]).unwrap(), 3);
        let (ui, backup) = read_import(&b, &zip).unwrap();
        assert_eq!(ui.as_deref(), Some(r#"{"tile":300}"#));
        assert!(fs::read_to_string(b.join("portbox.json")).unwrap().contains("Amber"));
        assert!(b.join("titlescreens").join("pc").join("abc.png").is_file());
        assert!(!b.join("global.ini").exists(), "what the export lacks is not kept");
        assert!(fs::read_to_string(backup.join("portbox.json")).unwrap().contains("Cobalt"));
        assert!(backup.join("global.ini").is_file());
        // A picture a port shows from its own folder rides along, and comes back under data\titlescreens.
        let port = root.join("ports").join("Some Game (USA)");
        fs::create_dir_all(port.join(".titlescreen")).unwrap();
        fs::write(port.join(".titlescreen").join("shot.png"), b"own").unwrap();
        fs::create_dir_all(a.join("titlescreens").join("snes")).unwrap();
        fs::write(a.join("titlescreens").join("snes").join("In Data.png"), b"indata").unwrap();
        let mut games = HashMap::new();
        games.insert("snes/Some Game (USA)".into(), test_game("snes/Some Game (USA)", "snes", "Some Game (USA)", Some(port.join(".titlescreen").join("shot.png"))));
        // One whose picture is already in data\ is not carried twice; one without a picture is not carried.
        games.insert("snes/In Data".into(), test_game("snes/In Data", "snes", "In Data", Some(a.join("titlescreens").join("snes").join("In Data.png"))));
        games.insert("snes/No Pic".into(), test_game("snes/No Pic", "snes", "No Pic", None));
        // The common folder's picture of the same game, hidden by the port's own, would take the same place: left out.
        fs::write(a.join("titlescreens").join("snes").join("Some Game (USA).png"), b"hidden").unwrap();
        fs::write(a.join("titlescreens").join("snes").join("Some Game (USA).jpg"), b"hidden").unwrap();
        let extra = external_titlescreens(&a, &games);
        assert_eq!(extra.len(), 1);
        assert_eq!(extra[0].0, "titlescreens/snes/Some Game (USA).png");
        let zip = root.join("out2.zip");
        assert_eq!(write_export(&a, "", &zip, &extra).unwrap(), 5); // the two json, pc/abc.png, snes/In Data.png, the port's own
        let _ = fs::remove_dir_all(&b);
        fs::create_dir_all(&b).unwrap();
        read_import(&b, &zip).unwrap();
        assert_eq!(fs::read(b.join("titlescreens").join("snes").join("Some Game (USA).png")).unwrap(), b"own");
        assert!(!b.join("titlescreens").join("snes").join("Some Game (USA).jpg").exists());
        assert!(b.join("titlescreens").join("snes").join("In Data.png").is_file());
        assert!(b.join("titlescreens").join("pc").join("abc.png").is_file());
        // Where it lands is where title_image looks, so the tile shows without the port's own picture.
        assert_eq!(title_image(&b, "snes", &root.join("elsewhere").join("Some Game (USA)"), "Some Game (USA)"), Some(b.join("titlescreens").join("snes").join("Some Game (USA).png")));
        // Not an export.
        fs::write(root.join("junk.zip"), b"nope").unwrap();
        assert!(read_import(&b, &root.join("junk.zip")).is_err());
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(1_797_206_400), "2026-12-14");
        let _ = fs::remove_dir_all(root);
    }

    /// How long reading this library and its games' own settings takes (run by hand; it only reads).
    #[test]
    #[ignore]
    fn real_times() {
        let s = AppState { data: home_dir_for_tests().join("data"), ..Arc::try_unwrap(test_state("times")).ok().unwrap() };
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let l = library(&s).unwrap();
            let a = t.elapsed();
            let t = std::time::Instant::now();
            let k = crate::choices::kept(&s);
            println!("{} games in {a:?}; {} settings kept by games in {:?}; {} old records, {} sure; {} missing", l.games.len(), k.len(), t.elapsed(), l.old.len(), l.sure.len(), l.games.iter().filter(|g| g.missing).count());
        }
    }
    fn home_dir_for_tests() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    /// An import that cannot be taken whole changes nothing.
    #[test]
    fn a_failed_import_changes_nothing() {
        use std::io::Write;
        let s = test_state("half");
        fs::write(s.data.join("portbox.json"), r#"{"theme":"Cobalt"}"#).unwrap();
        fs::create_dir_all(s.data.join("titlescreens").join("nes")).unwrap();
        fs::write(s.data.join("titlescreens").join("nes").join("a.png"), b"a").unwrap();
        let from = s.data.join("x.zip");
        let mut z = zip::ZipWriter::new(fs::File::create(&from).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        // A file and a folder of one name: the second cannot be written.
        for (n, b) in [("portbox.json", "{}"), ("titlescreens/nes", "x"), ("titlescreens/nes/b.png", "b")] {
            z.start_file(n, o).unwrap();
            z.write_all(b.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        assert!(read_import(&s.data, &from).is_err());
        assert!(fs::read_to_string(s.data.join("portbox.json")).unwrap().contains("Cobalt"));
        assert!(s.data.join("titlescreens").join("nes").join("a.png").is_file());
        assert!(!s.data.join("import.part").exists());
        let _ = fs::remove_dir_all(&s.data);
    }

    /// All Games, collections and given names among the tabs.
    #[test]
    fn tabs_of_ones_own() {
        let s = test_state("tabs");
        let pc = |n: &str| PcGame { exe: format!("X:\\{n}\\{n}.exe"), title: n.into(), ..Default::default() };
        s.save_config(&Config { pc_games: vec![pc("a"), pc("b")], ..Default::default() }).unwrap();
        let tabs = || library(&s).unwrap().machines.into_iter().map(|m| (m.id, m.name, m.count)).collect::<Vec<_>>();
        let id = |n: &str| format!("pc/{}", pc_key(&format!("X:\\{n}\\{n}.exe")));
        let t = |a: &str, b: &str, n: usize| (a.to_string(), b.to_string(), n);
        assert_eq!(tabs(), [t("pc", "PC Ports", 2)], "one category is all games already");
        set_platform(&s, id("a"), String::new(), Some("Coin Op".into())).unwrap();
        collect(&s, "To finish", &HashSet::from([id("a"), id("b")]), true).unwrap();
        collect(&s, "to finish", &HashSet::from([id("b")]), false).unwrap();
        assert_eq!(tabs(), [t("*all", "All Games", 2), t("coinop", "Coin Op", 1), t("pc", "PC Ports", 1), t("*c:To finish", "To finish", 1)]);
        rename_category(&s, "pc", "My PC").unwrap();
        rename_category(&s, "*c:To finish", "Later").unwrap();
        assert!(rename_category(&s, "coinop", "my pc").is_err(), "a name is one category's");
        assert_eq!(tabs(), [t("*all", "All Games", 2), t("coinop", "Coin Op", 1), t("pc", "My PC", 1), t("*c:Later", "Later", 1)]);
        // A game goes to a category by the name it was given.
        set_platform(&s, id("a"), String::new(), Some("My PC".into())).unwrap();
        assert_eq!(tabs(), [t("pc", "My PC", 2), t("*c:Later", "Later", 1)]);
        rename_category(&s, "pc", "").unwrap();
        let old = drop_collection(&s, "Later").unwrap();
        assert_eq!(tabs(), [t("pc", "PC Ports", 2)]);
        put_collections(&s, old).unwrap();
        assert_eq!(tabs().len(), 2);
        assert!(library(&s).unwrap().games.iter().all(|g| g.missing));
        let _ = fs::remove_dir_all(&s.data);
    }

    /// A PC game moved to another tab shows the platform it was given, and a change to it shows too.
    #[test]
    fn moved_pc_game_keeps_its_platform() {
        let s = test_state("moved-pc");
        let pc = PcGame { exe: "X:\\a\\a.exe".into(), title: "a".into(), developer: "Arcade".into(), ..Default::default() };
        let id = format!("pc/{}", pc_key(&pc.exe));
        s.save_config(&Config { pc_games: vec![pc.clone()], ..Default::default() }).unwrap();
        let game = || library(&s).unwrap().games.into_iter().find(|g| g.id == id).unwrap();
        game();
        set_platform(&s, id.clone(), String::new(), Some("Coin Op".into())).unwrap();
        let g = game();
        assert_eq!((g.tab.as_str(), g.tab_name.as_str(), g.platform.as_str()), ("coinop", "Coin Op", "Arcade"));
        set_pc_game(&s, id.clone(), PcGame { developer: "Williams".into(), ..pc.clone() }).unwrap();
        assert_eq!(game().platform, "Williams");
        set_pc_game(&s, id.clone(), PcGame { developer: String::new(), ..pc }).unwrap();
        assert_eq!(game().platform, "PC");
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
    fn global_fills_in_then_game_values_come_back() {
        let dir = std::env::temp_dir().join(format!("pb-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let settings = dir.join("settings.ini");
        fs::write(&settings, "[video]\r\nfullscreen = 0      ; 0 window\r\nwindow_scale = 3\r\n\r\n[audio]\r\nvolume = 80\r\n").unwrap();
        let mut global = IniMap::new();
        global.entry("video".into()).or_default().insert("fullscreen".into(), "1".into());
        global.entry("audio".into()).or_default().insert("volume".into(), "50".into());
        global.entry("input.p1".into()).or_default().insert("key.A".into(), "4".into());
        apply_overrides(&settings, &global, &IniMap::new()).unwrap();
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

    /// What was chosen in a port wins over Settings, at every launch; what was not follows Settings.
    #[test]
    fn a_ports_own_settings_win() {
        let dir = std::env::temp_dir().join(format!("pb-own-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let settings = dir.join("settings.ini");
        // As a Type X port writes it: load state was chosen long ago (L3), the rest are the port's defaults.
        fs::write(&settings, "[video]\nwindow_scale = 2\n\n[audio]\nvolume = 100\n\n[controller.states]\nsave = original\nload = 7\nmenu = 5\n").unwrap();
        let defaults = port_defaults("typex", "typex");
        let map = |save: &str| -> IniMap {
            [("video", "window_scale", "4"), ("audio", "volume", "50"), ("controller.states", "save", save), ("controller.states", "load", "10")]
                .into_iter().fold(IniMap::new(), |mut m, (s, k, v)| { m.entry(s.into()).or_default().insert(k.into(), v.into()); m })
        };
        let now = || {
            let d = IniDoc::load(&settings);
            [("video", "window_scale"), ("audio", "volume"), ("controller.states", "save"), ("controller.states", "load")].map(|(s, k)| d.get(s, k).unwrap())
        };
        apply_overrides(&settings, &map("9"), &defaults).unwrap();
        assert_eq!(now(), ["4", "50", "9", "7"]);
        // The player changes the save button to R3, and the volume back to what is the port's default.
        let mut doc = IniDoc::load(&settings);
        doc.set("controller.states", "save", "8");
        doc.set("audio", "volume", "100");
        doc.save(&settings).unwrap();
        restore_overrides(&settings);
        assert_eq!(now(), ["2", "100", "8", "7"]);
        // The next launches keep both, also when Settings gets another value.
        for save in ["9", "9", "3"] {
            apply_overrides(&settings, &map(save), &defaults).unwrap();
            assert_eq!(now(), ["4", "100", "8", "7"]);
            restore_overrides(&settings);
            assert_eq!(now(), ["2", "100", "8", "7"]);
        }
        let _ = fs::remove_dir_all(dir);
    }

    /// A NES or SNES port's first launch keeps what it starts with when it has no settings.ini: rewind on, window at 3.
    #[test]
    fn a_first_launch_keeps_the_ports_starting_values() {
        let dir = std::env::temp_dir().join(format!("pb-first-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let settings = dir.join("settings.ini");
        let now = || {
            let d = IniDoc::load(&settings);
            [("video", "window_scale"), ("rewind", "enabled")].map(|(s, k)| d.get(s, k))
        };
        let some = |a: &str, b: &str| [Some(a.to_string()), Some(b.to_string())];
        let mut global = IniMap::new();
        global.entry("video".into()).or_default().insert("window_scale".into(), "5".into());
        for family in ["nes", "snes"] {
            let defaults = port_defaults(family, family);
            first_settings(&settings, family).unwrap();
            apply_overrides(&settings, &global, &defaults).unwrap();
            assert_eq!(now(), some("5", "1"), "{family}: the global scale applies, rewind stays on");
            restore_overrides(&settings);
            assert_eq!(now(), some("3", "1"), "{family}");
            // Rewind turned off in the game stays off: a file that is there is not touched.
            let mut doc = IniDoc::load(&settings);
            doc.set("rewind", "enabled", "0");
            doc.save(&settings).unwrap();
            first_settings(&settings, family).unwrap();
            assert_eq!(now(), some("3", "0"), "{family}");
            fs::remove_file(&settings).unwrap();
        }
        for family in ["pce", "genesis", "typex", "cv1000"] {
            first_settings(&settings, family).unwrap();
            assert!(!settings.exists(), "{family}: starts the same with a file as without");
        }
        // The other runners' windows are at 3, but at 2 when they find a file without a size.
        for family in ["neogeo", "cps", "toaplan"] {
            first_settings(&settings, family).unwrap();
            assert_eq!(now(), [Some("3".to_string()), None], "{family}");
            fs::remove_file(&settings).unwrap();
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn port_defaults_are_known() {
        for (family, board, scale) in [("cps", "cps2", "3"), ("neogeo", "neogeo", "3"), ("pce", "pce", "3"), ("ajax", "ajax", "3"), ("typex", "typex", "2"),
            ("genesis", "genesis", "2"), ("cv1000", "cv1000", "2"), ("model2", "model2", "2"), ("atomiswave", "atomiswave", "2"), ("globalvr", "globalvr", "2"), ("nes", "nes", "3")] {
            let d = port_defaults(family, board);
            assert_eq!(d["video"]["window_scale"], scale, "{family}");
            assert!(d["controller.states"].contains_key("save"), "{family}");
            assert!(d["video"].contains_key("shader_mask") && d["input.p1"].keys().any(|k| k.starts_with("pad")), "{family}: shader and controls");
            let turns = !matches!(family, "nes" | "snes" | "genesis" | "pce" | "model2");
            assert_eq!(d["video"].contains_key("rotate"), turns, "{family}");
        }
    }

    /// Every button row has the name the ports write (an old one is read, but never written back), and rewind starts as it does there.
    #[test]
    fn the_schema_has_the_ports_names_and_defaults() {
        let schema = crate::schema::Schema::load();
        for (family, buttons) in [("neogeo", "B1 B2 B3 B4 Start Coin Up Down Left Right X1 X2 X3 X4"), ("nes", "B1 B2 Coin Start"), ("snes", "B1 B2 B3 B4 B5 B6 Coin Start")] {
            let d = port_defaults(family, family);
            for b in buttons.split(' ') {
                for p in ["input.p1", "input.p2"] {
                    assert!(d[p].contains_key(&format!("key.{b}")) && d[p].contains_key(&format!("pad.{b}")), "{family} {b}");
                }
            }
            let f = schema.family(family);
            for c in f.own.iter().chain(&f.common).chain(f.boards.values().flatten()) {
                for r in &c.rows {
                    assert_eq!(new_name(family, &r.s, &r.k), None, "{family} {}", r.label);
                    if let Some(p) = &r.pad {
                        assert_eq!(new_name(family, &p.s, &p.k), None, "{family} {}", r.label);
                    }
                }
            }
        }
        assert_eq!(port_defaults("neogeo", "neogeo")["input.p1"]["pad.B2"], "button:0");
        assert_eq!(["globalvr", "typex"].map(|f| port_defaults(f, f)["input.p1"]["deadzone"].clone()), ["12", "25"]);
        assert_eq!(port_defaults("snes", "snes")["input.p1"]["pad.B5"], "button:9");
        assert_eq!(port_defaults("cps", "cps3")["input.p1"]["pad.B1"], "button:0");
        for (family, board, want) in [("neogeo", "neogeo", ["0", "10", "60"]), ("cps", "cps2", ["0", "10", "60"]), ("typex", "typex", ["0", "10", "60"]),
            ("nes", "nes", ["1", "10", "60"]), ("snes", "snes", ["1", "10", "60"]), ("genesis", "genesis", ["1", "60", "6"])] {
            let d = port_defaults(family, board);
            assert_eq!(["enabled", "depth", "interval"].map(|k| d["rewind"][k].as_str()), want, "{family}");
        }
        // A, B and C are the Genesis ports' own names.
        assert_eq!(new_name("genesis", "input.p1", "pad.A"), None);
        assert_eq!(new_name("snes", "rapid_fire", "X").as_deref(), Some("B3"));
        assert_eq!(new_name("neogeo", "dips", "A"), None);
    }

    /// A Neo Geo port in the library, its settings.ini holding `ini`.
    fn neogeo_port(s: &AppState, ini: &str) -> (Game, PathBuf) {
        let dir = s.data.join("ports").join("Metal Slug");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("NeoGeoPort.exe"), b"").unwrap();
        fs::write(dir.join("settings.ini"), ini).unwrap();
        let g = make_game(s, &dir, true).unwrap();
        s.games.lock().unwrap().insert(g.id.clone(), g.clone());
        (g, dir.join("settings.ini"))
    }

    #[test]
    fn old_button_names_in_global_ini_are_renamed() {
        let s = test_state("names");
        write_json(&s.data.join("portbox.json"), &Config::default()).unwrap();
        let file = s.data.join("global.ini");
        fs::write(&file, "# mine\n[neogeo/input.p1]\npad.A = button:3 ; top\npad.Select = button:4\npad.Start = button:6\n\n[genesis/input.p1]\npad.A = button:2\n\n[snes/rapid_fire]\nX = 20\nB3 = 15\n").unwrap();
        let g = read_global(&s).unwrap();
        assert_eq!(g["neogeo/input.p1"], [("pad.B1", "button:3"), ("pad.Coin", "button:4"), ("pad.Start", "button:6")].map(|(k, v)| (k.to_string(), v.to_string())).into());
        assert_eq!(g["genesis/input.p1"]["pad.A"], "button:2");
        assert_eq!(g["snes/rapid_fire"], [("B3".to_string(), "15".to_string())].into(), "the new name counts where both are there");
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# mine") && text.contains("pad.B1 = button:3    ; top"), "{text}");
        assert_eq!(s.config().unwrap().button_leftovers["neogeo/input.p1"]["pad.B1"], "button:3");
        // Once is enough: nothing is written again.
        let before = (text, fs::read_to_string(s.data.join("portbox.json")).unwrap());
        read_global(&s).unwrap();
        assert_eq!(before, (fs::read_to_string(&file).unwrap(), fs::read_to_string(s.data.join("portbox.json")).unwrap()));
        let _ = fs::remove_dir_all(&s.data);
    }

    /// A button an old global setting left in a port follows Settings again; one chosen in the port wins.
    #[test]
    fn buttons_left_in_a_port_follow_settings_again() {
        let s = test_state("left");
        write_json(&s.data.join("portbox.json"), &Config::default()).unwrap();
        fs::write(s.data.join("global.ini"), "[neogeo/input.p1]\npad.A = button:3\npad.B = button:1\n").unwrap();
        let (g, ini) = neogeo_port(&s, "[input.p1]\npad.B1 = button:3\npad.B2 = button:9\n");
        let old = read_global(&s).unwrap();
        let mut new = old.clone();
        for k in ["pad.B1", "pad.B2"] { new.get_mut("neogeo/input.p1").unwrap().insert(k.into(), "button:10".into()); }
        change_global(&s, &old, &new).unwrap();
        let pads = || { let d = IniDoc::load(&ini); ["pad.B1", "pad.B2"].map(|k| d.get("input.p1", k).unwrap()) };
        let launch = || apply_overrides(&ini, &global_for(&s.global(), "neogeo", "neogeo"), &defaults_of(&s, &g)).unwrap();
        launch();
        assert_eq!(pads(), ["button:10", "button:9"]);
        restore_overrides(&ini);
        assert_eq!(pads(), ["button:3", "button:9"]);
        // Rewind as an older runner left it is no choice either; changed in one place, it is.
        for (own, wins) in [("enabled = 1\ndepth = 60\ninterval = 6", false), ("enabled = 0\ndepth = 10\ninterval = 60", false), ("enabled = 1\ndepth = 10\ninterval = 60", true)] {
            let (g, ini) = neogeo_port(&s, &format!("[rewind]\n{own}\n"));
            let on = IniDoc::load(&ini).get("rewind", "enabled");
            assert_eq!(port_wins(&IniMap::new(), &defaults_of(&s, &g), "rewind", "enabled", on.as_deref()), wins, "{own}");
        }
        fs::write(&ini, "[input.p1]\npad.B1 = button:3\npad.B2 = button:9\n").unwrap();
        // Chosen in the port during a game: kept at the next launch.
        launch();
        let mut d = IniDoc::load(&ini);
        d.set("input.p1", "pad.B1", "button:2");
        d.save(&ini).unwrap();
        restore_overrides(&ini);
        launch();
        assert_eq!(pads(), ["button:2", "button:9"]);
        let _ = fs::remove_dir_all(&s.data);
    }

    /// A file from an older runner keeps its names, unless the port writes the new ones while it runs.
    #[test]
    fn a_port_with_old_button_names() {
        let s = test_state("oldport");
        write_json(&s.data.join("portbox.json"), &Config::default()).unwrap();
        fs::write(s.data.join("global.ini"), "[neogeo/input.p1]\npad.B1 = button:10\n").unwrap();
        let (g, ini) = neogeo_port(&s, "[input.p1]\npad.A = button:2\npad.B = button:0\n");
        let map = || IniDoc::load(&ini).to_map()["input.p1"].clone();
        let launch = || apply_overrides(&ini, &global_for(&s.global(), "neogeo", "neogeo"), &defaults_of(&s, &g)).unwrap();
        launch();
        assert_eq!(map()["pad.A"], "button:10");
        assert!(!map().contains_key("pad.B1"));
        restore_overrides(&ini);
        assert_eq!(map()["pad.A"], "button:2");
        launch();
        fs::write(&ini, "[input.p1]\npad.B1 = button:10\npad.B2 = button:0\n").unwrap();
        restore_overrides(&ini);
        assert_eq!(map()["pad.B1"], "button:2", "put back under the name the port has now");
        // Its panel: new names shown, the file's own written.
        fs::write(&ini, "[input.p1]\npad.A = button:2\n").unwrap();
        assert_eq!(get_game_settings(&s, g.id.clone()).unwrap()["input.p1"]["pad.B1"], "button:2");
        set_game_settings(&s, g.id.clone(), [("input.p1".to_string(), [("pad.B1".to_string(), "button:7".to_string())].into())].into()).unwrap();
        assert_eq!(map(), [("pad.A".to_string(), "button:7".to_string())].into());
        assert_eq!(get_own_settings(&s, &g.id)["input.p1"]["pad.B1"], "button:7");
        // A restore file from before the names changed.
        fs::write(ini.with_file_name(OWN_FILE), "{}").unwrap();
        fs::write(&ini, "[input.p1]\npad.B1 = button:10\n").unwrap();
        fs::write(ini.with_file_name(RESTORE_FILE), r#"[{"section":"input.p1","key":"pad.A","original":null,"applied":"button:10"}]"#).unwrap();
        restore_overrides(&ini);
        assert!(IniDoc::load(&ini).get("input.p1", "pad.B1").is_none());
        let _ = fs::remove_dir_all(&s.data);
    }

    /// cargo test real_settings -- --ignored --nocapture: what the real ports' settings.ini files have otherwise than the schema. Of each
    /// setting, the value most ports hold: one or two ports may just have had it changed.
    #[test]
    #[ignore]
    fn real_settings() {
        let cfg: Config = read_json(&std::env::current_dir().unwrap().join("data").join("portbox.json")).unwrap();
        let mut dirs: std::collections::BTreeSet<PathBuf> = cfg.games.iter().map(PathBuf::from).collect();
        for r in &cfg.ports_dirs { dirs.extend(find_games(Path::new(r))) }
        let mut held: BTreeMap<(String, String), (usize, BTreeMap<String, BTreeMap<String, usize>>)> = BTreeMap::new();
        for exe in dirs.iter().filter_map(|d| port_exe(d)) {
            let (m, ini) = (machine_of(&exe), exe.with_file_name("settings.ini"));
            if !ini.is_file() { continue }
            let h = held.entry((m.family, m.board)).or_default();
            h.0 += 1;
            for (s, keys) in IniDoc::load(&ini).to_map() {
                for (k, v) in keys { *h.1.entry(format!("{s}.{k}")).or_default().entry(v).or_default() += 1; }
            }
        }
        for ((family, board), (n, held)) in held {
            println!("{board}: {n} ports");
            for (s, keys) in port_defaults(&family, &board) {
                for (k, def) in keys {
                    match held.get(&format!("{s}.{k}")).and_then(|v| v.iter().max_by_key(|v| v.1)) {
                        None => println!("  {s}.{k}: in no port"),
                        Some((v, c)) if !same_value(v, &def) => println!("  {s}.{k}: {v} in {c}, the schema has {def}"),
                        _ => {}
                    }
                }
            }
        }
    }

    /// The whole launch path with machine-scoped settings, as `launch` runs it: a global.ini like the Settings page
    /// writes, loaded the way `state.global()` loads it, then `global_for` + `apply_overrides` for one machine. The
    /// machine's scoped sections must reach the game's settings.ini, other machines' must not, and quitting restores.
    #[test]
    fn machine_scoped_settings_reach_the_game_at_launch() {
        let dir = std::env::temp_dir().join(format!("pb-scoped-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let global_ini = dir.join("global.ini");
        fs::write(&global_ini, "[nes/input.p1]\npad.B1 = button:2\nkey.Coin = 56\n\n[snes/console]\nno_sprite_limit = 1\n\n[cps2/board]\nfast_timing = 1\n").unwrap();
        let global = IniDoc::load(&global_ini).to_map(); // exactly state.global()

        // A NES port's own settings.ini, holding values that differ from the global layer.
        let settings = dir.join("settings.ini");
        fs::write(&settings, "[input.p1]\npad.B1 = button:0\npad.B2 = button:1\nkey.Coin = 229\n\n[console]\nno_sprite_limit = 0\n").unwrap();

        apply_overrides(&settings, &global_for(&global, "nes", "nes"), &IniMap::new()).unwrap();
        let during = IniDoc::load(&settings).to_map();
        assert_eq!(during["input.p1"]["pad.B1"], "button:2", "the machine's scoped binding reaches the game");
        assert_eq!(during["input.p1"]["key.Coin"], "56");
        assert_eq!(during["input.p1"]["pad.B2"], "button:1", "a key global leaves out keeps the game's own");
        assert_eq!(during["console"]["no_sprite_limit"], "0", "another machine's scoped section does not leak in");

        restore_overrides(&settings); // quitting
        let after = IniDoc::load(&settings).to_map();
        assert_eq!(after["input.p1"]["pad.B1"], "button:0");
        assert_eq!(after["input.p1"]["key.Coin"], "229");
        assert!(!dir.join(RESTORE_FILE).exists());
        let _ = fs::remove_dir_all(dir);
    }
}
