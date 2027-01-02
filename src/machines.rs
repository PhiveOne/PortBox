//! Which machine a port is for, and where a port's program is.
//!
//! Every recompiler project here builds one program per game named `<Machine>Port.exe` (NeoGeoPort.exe, NesPort.exe, SnesPort.exe,
//! CPS1Port.exe, CPS2Port.exe, Cps3Port.exe...). That name says the machine, wherever the port lies and whatever its
//! folder is called, so a ports folder is sorted into machines without asking.
//!
//! pcenginerecomp's ports are `b/Release/PcePort.exe` too. Ports it made before that layout ran a shared
//! `pce-consumer.exe` through its drag-and-drop script (`dragdrop/pce_dragdrop.py launch <port>`); such a port is known
//! by the `pce-dragdrop-port.json` that script leaves in it, which stands for its program here until it is repackaged.

use std::fs;
use std::path::{Path, PathBuf};

pub struct Machine {
    /// The library tab ("cps" holds CPS-1, CPS-2 and CPS-3).
    pub family: String,
    pub family_name: String,
    /// The board within the family ("cps2"); the family's id when it has one board.
    pub board: String,
    pub board_name: String,
}

const KNOWN: &[(&str, &str, &str, &str, &str)] = &[
    ("neogeoport.exe", "neogeo", "Neo Geo", "neogeo", "Neo Geo"),
    ("nesport.exe", "nes", "Nintendo NES", "nes", "NES"),
    ("snesport.exe", "snes", "Super Nintendo", "snes", "SNES"),
    ("cps1port.exe", "cps", "Capcom CPS", "cps1", "CPS-1"),
    ("cps2port.exe", "cps", "Capcom CPS", "cps2", "CPS-2"),
    ("cps3port.exe", "cps", "Capcom CPS", "cps3", "CPS-3"),
    ("genesisport.exe", "genesis", "Sega Genesis", "genesis", "Genesis"),
    ("pceport.exe", "pce", "PC Engine", "pce", "PC Engine"),
    // Ids are what the exe name alone gave them before these rows, so moves, settings and title screens keep their keys.
    ("toaplanport.exe", "toaplan", "Toaplan", "toaplan", "Toaplan"),
    ("ajaxport.exe", "ajax", "Konami", "ajax", "Konami"),
    ("stvport.exe", "stv", "Sega ST-V", "stv", "ST-V"),
    ("typexport.exe", "typex", "Taito Type X", "typex", "Type X"), // taitox2-recomp-fork (Type X and Type X2 games)
    ("cv1000port.exe", "cv1000", "Cave CV1000", "cv1000", "CV1000"),
    ("model2port.exe", "model2", "Sega Model 2", "model2", "Model 2"),
    ("atomiswaveport.exe", "atomiswave", "Sammy Atomiswave", "atomiswave", "Atomiswave"),
    ("globalvrport.exe", "globalvr", "Global VR", "globalvr", "Global VR"),
    ("nmk16port.exe", "nmk16", "NMK16", "nmk16", "NMK16"),
    ("blktigerport.exe", "blktiger", "Capcom Black Tiger", "blktiger", "Black Tiger"),
    (PCE_MARKER, "pce", "PC Engine", "pce", "PC Engine"),
];

/// A known machine family's name ("nes" -> "Nintendo NES").
pub fn family_name(id: &str) -> Option<String> {
    KNOWN.iter().find(|k| k.1 == id).map(|k| k.2.to_string())
}

/// The file pcenginerecomp's drag-and-drop script leaves in each port it makes.
pub const PCE_MARKER: &str = "pce-dragdrop-port.json";

/// For a machine whose ports keep different settings, the shared (unscoped) global settings that mean the same there;
/// None: all of them.
pub fn shared_keys(family: &str) -> Option<&'static [(&'static str, &'static str)]> {
    match family {
        "pce" => Some(&[
            ("video", "fullscreen"), ("video", "window_scale"), ("video", "pacing_mode"),
            ("video", "perf_overlay"), ("video", "perf_overlay_position"), ("video", "shader"),
            ("video", "shader_scanline"), ("video", "shader_mask"), ("video", "shader_grid"), ("video", "shader_vignette"),
            ("video", "shader_brightness"), ("video", "shader_saturation"), ("video", "softness"), ("video", "persistence"),
            ("audio", "enabled"), ("audio", "volume"),
            ("menu", "opacity"), ("menu", "mouse_hide"),
            // [controller.states], as every other runner has it (pause and overlay: the PC Engine's own two hotkeys)
            ("controller.states", "enabled"), ("controller.states", "activation"), ("controller.states", "load_hold"),
            ("controller.states", "menu_key"), ("controller.states", "menu"), ("controller.states", "save_key"),
            ("controller.states", "save"), ("controller.states", "load_key"), ("controller.states", "load"),
            ("controller.states", "states_key"), ("controller.states", "states"), ("controller.states", "rewind_key"),
            ("controller.states", "rewind"), ("controller.states", "ff_key"), ("controller.states", "ff"),
            ("controller.states", "fullscreen_key"), ("controller.states", "fullscreen"),
            ("controller.states", "pause_key"), ("controller.states", "pause"), ("controller.states", "overlay_key"),
            ("controller.states", "overlay"),
        ]),
        _ => None,
    }
}

/// What the NES, SNES and Neo Geo ports once called their buttons in settings.ini, with the names they write now (still read by
/// their runner, never written). tools/schema.js `ids` has the same list.
fn old_buttons(family: &str) -> &'static [(&'static str, &'static str)] {
    match family {
        "neogeo" => &[("A", "B1"), ("B", "B2"), ("C", "B3"), ("D", "B4"), ("Select", "Coin"), ("AB", "X1"), ("CD", "X2"), ("BC", "X3"), ("ABC", "X4")],
        "nes" => &[("A", "B1"), ("B", "B2"), ("Select", "Coin")],
        "snes" => &[("A", "B1"), ("B", "B2"), ("X", "B3"), ("Y", "B4"), ("L", "B5"), ("R", "B6"), ("Select", "Coin")],
        _ => &[],
    }
}

/// A button setting under its other name: the one written now for an old one (`now`), or the old one for that.
fn other_name(family: &str, section: &str, key: &str, now: bool) -> Option<String> {
    let (kind, button) = match key.split_once('.') {
        Some((k @ ("key" | "pad" | "rapid"), b)) if section.starts_with("input.p") => (Some(k), b),
        None if section == "rapid_fire" => (None, key),
        _ => return None,
    };
    let (old, new) = old_buttons(family).iter().find(|(old, new)| button == if now { *old } else { *new })?;
    let b = if now { new } else { old };
    Some(kind.map_or(b.to_string(), |k| format!("{k}.{b}")))
}
/// The name written now for a button setting under its old one ("pad.A" -> "pad.B1"); None for any other.
pub fn new_name(family: &str, section: &str, key: &str) -> Option<String> { other_name(family, section, key, true) }
pub fn old_name(family: &str, section: &str, key: &str) -> Option<String> { other_name(family, section, key, false) }

/// Is this port's "program" the PC Engine marker (launched through the script) rather than an exe?
pub fn is_pce_marker(p: &Path) -> bool {
    p.file_name().map_or(false, |n| n.to_string_lossy().eq_ignore_ascii_case(PCE_MARKER))
}

pub fn machine_of(exe: &Path) -> Machine {
    let mut name = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    // A program with the game's name: what lies beside it, and what it says itself, tell the platform.
    if !name.ends_with("port.exe") && name != PCE_MARKER {
        if let Some(n) = named_after_game(exe) { name = n.into(); }
    }
    if let Some(&(_, f, fname, b, bname)) = KNOWN.iter().find(|k| k.0 == name) {
        return Machine { family: f.into(), family_name: fname.into(), board: b.into(), board_name: bname.into() };
    }
    // Another recompiler's port: its machine is the part before "Port".
    let stem = exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let shown = stem.strip_suffix("Port").or_else(|| stem.strip_suffix("port")).unwrap_or(&stem).to_string();
    let id: String = shown.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    Machine { family: id.clone(), family_name: shown.clone(), board: id, board_name: shown }
}

fn is_port_exe(p: &Path) -> bool {
    p.is_file()
        && p.file_name().map_or(false, |n| {
            let n = n.to_string_lossy().to_lowercase();
            n.ends_with("port.exe") && n.len() > "port.exe".len()
        })
}

/// What a port's runner calls itself in its program ("usage: ... (CPS-2 recompilation)"), and the name that program has unless it
/// was named after its game.
const SAYS: &[(&str, &str)] = &[
    ("(Neo Geo recompilation)", "neogeoport.exe"), ("(CPS-1 recompilation)", "cps1port.exe"), ("(CPS-2 recompilation)", "cps2port.exe"),
    ("(CPS-3 recompilation)", "cps3port.exe"), ("(Toaplan recompilation)", "toaplanport.exe"), ("(Konami Ajax recompilation)", "ajaxport.exe"),
    ("(Sega ST-V recompilation)", "stvport.exe"), ("(Cave CV1000 board recompilation)", "cv1000port.exe"), ("(Model 2 recompilation)", "model2port.exe"),
    ("(Sammy Atomiswave board recompilation)", "atomiswaveport.exe"), ("(NMK16 recompilation)", "nmk16port.exe"),
    ("(Capcom Black Tiger board recompilation)", "blktigerport.exe"), ("(NES recompilation)", "nesport.exe"), ("(SNES recompilation)", "snesport.exe"),
    ("GenesisPort", "genesisport.exe"),
];
/// The game's data a port has beside its program.
const DATA: [&str; 6] = ["board.pack", "disc.txt", "game.nes", "game.sfc", "rom.bin", "port.args"];

/// The platform's usual program name for a port whose program is named after its game ("Metal Slug.exe"), which the recompiler apps
/// can do; None for any other program. What a program says is read once while it stays the same: it can be 20 MB.
fn named_after_game(exe: &Path) -> Option<&'static str> {
    type Read = std::collections::HashMap<PathBuf, ((u64, Option<std::time::SystemTime>), Option<&'static str>)>;
    static READ: std::sync::Mutex<Option<Read>> = std::sync::Mutex::new(None);
    if !exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) { return None }
    let data = DATA.iter().find(|d| exe.with_file_name(d).is_file())?;
    if *data == "port.args" {
        return exe.with_file_name("game.pce").is_file().then_some("pceport.exe");
    }
    let m = fs::metadata(exe).ok()?;
    let mark = (m.len(), m.modified().ok());
    if let Some(r) = READ.lock().unwrap().get_or_insert_default().get(exe).filter(|r| r.0 == mark) { return r.1 }
    let b = fs::read(exe).ok()?;
    let holds = |t: &str| b.windows(t.len()).any(|w| w == t.as_bytes());
    let is = SAYS.iter().filter(|s| (s.1 == "genesisport.exe") == (*data == "rom.bin")).find(|s| holds(s.0)).map(|s| s.1);
    READ.lock().unwrap().get_or_insert_default().insert(exe.to_path_buf(), (mark, is));
    is
}

fn exe_in(dir: &Path) -> Option<PathBuf> {
    let all: Vec<PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))).collect();
    let mut found: Vec<PathBuf> = all.iter().filter(|p| is_port_exe(p)).cloned().collect();
    found.sort();
    if let Some(f) = found.into_iter().next() { return Some(f) }
    // Only where it is the folder's one program: a game's own folder may hold any.
    match &all[..] { [one] if named_after_game(one).is_some() => Some(one.clone()), _ => None }
}

/// The port's program, in either layout: as the recompiler leaves it (`<Title>/b/Release/` or `<Title>/Release/`) or as
/// Clean-Ports.ps1 leaves it (`<Title>/` itself).
pub fn port_exe(dir: &Path) -> Option<PathBuf> {
    exe_in(dir)
        .or_else(|| exe_in(&dir.join("Release")))
        .or_else(|| exe_in(&dir.join("b").join("Release")))
        .or_else(|| Some(dir.join(PCE_MARKER)).filter(|m| m.is_file())) // an older PC Engine port, run by its script
}

/// The game folders under `root`. A recompiler project or its `.local` stands for its `.local/ports`; a folder that is
/// not a game is looked into (two levels), so a folder of machine folders of games is found too. `root` may itself be a
/// game.
pub fn find_games(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if port_exe(root).is_some() {
        out.push(root.to_path_buf());
        return out;
    }
    let project_ports = root.join(".local").join("ports");
    let local_ports = root.join("ports");
    let start = if project_ports.is_dir() {
        project_ports
    } else if root.file_name().map_or(false, |n| n == ".local") && local_ports.is_dir() {
        local_ports
    } else {
        root.to_path_buf()
    };
    walk(&start, 2, &mut out);
    out
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut dirs: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for d in dirs {
        let name = d.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ["src", "b", "project", "work", "rom", "release", "programs", "refine", "logs", "states", "saves", "cheats", "learned", "target"].contains(&name.as_str()) {
            continue;
        }
        if port_exe(&d).is_some() {
            out.push(d);
        } else if depth > 0 {
            walk(&d, depth - 1, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machines_and_layouts() {
        assert_eq!(machine_of(Path::new("x/CPS2Port.exe")).board, "cps2");
        assert_eq!(machine_of(Path::new("x/Cps3Port.exe")).family, "cps");
        for (exe, id, name) in [("ToaplanPort.exe", "toaplan", "Toaplan"), ("AjaxPort.exe", "ajax", "Konami"), ("StvPort.exe", "stv", "Sega ST-V")] {
            let m = machine_of(Path::new("x").join(exe).as_path());
            assert_eq!((m.family.as_str(), m.family_name.as_str(), m.board.as_str()), (id, name, id));
        }
        let m = machine_of(Path::new("x/ZxSpectrumPort.exe"));
        assert_eq!((m.family.as_str(), m.family_name.as_str()), ("zxspectrum", "ZxSpectrum"));

        let root = std::env::temp_dir().join(format!("pb-layout-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let finished = root.join("Neo").join("Metal Slug").join("b").join("Release");
        let cleaned = root.join("CPS").join("Final Fight");
        let tidy = root.join("Strider").join("Release");
        for d in [&finished, &cleaned, &tidy] {
            fs::create_dir_all(d).unwrap();
        }
        fs::write(finished.join("NeoGeoPort.exe"), b"").unwrap();
        fs::write(cleaned.join("CPS1Port.exe"), b"").unwrap();
        fs::write(tidy.join("CPS1Port.exe"), b"").unwrap();
        let pce = root.join("PCE").join("Bonk-s-Revenge-USA");
        fs::create_dir_all(&pce).unwrap();
        fs::write(pce.join(PCE_MARKER), b"{}").unwrap();
        let packaged = root.join("PCE").join("Bonk-s-Adventure-USA");
        fs::create_dir_all(packaged.join("b").join("Release")).unwrap();
        fs::write(packaged.join(PCE_MARKER), b"{}").unwrap();
        fs::write(packaged.join("b").join("Release").join("PcePort.exe"), b"").unwrap();
        let games = find_games(&root);
        assert_eq!(games.len(), 5, "{games:?}");
        assert_eq!(machine_of(&port_exe(&pce).unwrap()).family, "pce");
        assert!(is_pce_marker(&port_exe(&pce).unwrap()));
        let exe = port_exe(&packaged).unwrap();
        assert!(!is_pce_marker(&exe) && exe.ends_with("b/Release/PcePort.exe"), "{exe:?}");
        assert_eq!(machine_of(&exe).family, "pce");
        assert!(port_exe(&root.join("Neo").join("Metal Slug")).is_some());
        assert_eq!(find_games(&cleaned), vec![cleaned.clone()]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_port_named_after_its_game() {
        let root = std::env::temp_dir().join(format!("pb-named-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let make = |name: &str, data: &[&str], says: &str| {
            let d = root.join(name);
            fs::create_dir_all(&d).unwrap();
            for f in data { fs::write(d.join(f), b"x").unwrap(); }
            fs::write(d.join(format!("{name}.exe")), format!("MZ....{says}....")).unwrap();
            port_exe(&d).map(|e| machine_of(&e).board)
        };
        assert_eq!(make("Metal Slug", &["board.pack"], "%s (Neo Geo recompilation)").as_deref(), Some("neogeo"));
        assert_eq!(make("Strider", &["board.pack"], "%s (CPS-1 recompilation)").as_deref(), Some("cps1"));
        assert_eq!(make("F-Zero", &["game.sfc"], "%s (SNES recompilation)").as_deref(), Some("snes"));
        assert_eq!(make("Columns", &["rom.bin"], "GenesisPort").as_deref(), Some("genesis"));
        assert_eq!(make("Raiden", &["port.args", "game.pce"], "").as_deref(), Some("pce"));
        // Any other program is not a port, nor is one that only speaks of a recompiler.
        assert_eq!(make("Doom", &["rom.bin"], "nothing"), None);
        assert_eq!(make("Quake", &[], "(NES recompilation)"), None);
        assert_eq!(find_games(&root).len(), 5);
        let _ = fs::remove_dir_all(root);
    }

    /// `shared_keys` and tools/schema.js `MACHINES.pce.shared` are kept the same by hand.
    #[test]
    fn the_pc_engines_shared_keys_match_the_schema() {
        let s = crate::schema::Schema::load();
        let mut rows = std::collections::BTreeSet::new();
        for r in s.family("pce").common.iter().flat_map(|c| &c.rows) {
            if !r.s.is_empty() { rows.insert((r.s.clone(), r.k.clone())); }
            if let Some(p) = &r.pad { rows.insert((p.s.clone(), p.k.clone())); }
        }
        let keys = shared_keys("pce").unwrap().iter().map(|k| (k.0.to_string(), k.1.to_string())).collect();
        assert_eq!(rows, keys);
    }
}
