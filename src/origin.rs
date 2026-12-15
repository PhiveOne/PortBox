//! Which machine a PC game was first made for, guessed from what lies beside its program: a ROM or disc image, a disc's
//! header, or the folders a console's game is unpacked into. Only a guess for the Original Machine field, which the user
//! can change.

use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Origin {
    pub machine: String,
    /// What gave it away, e.g. "Super Mario 64 (USA).z64".
    pub from: String,
}

/// Folders looked through below the program's, and how many entries at most (some ports hold tens of thousands of
/// shader files).
const DEPTH: usize = 3;
const MAX_ENTRIES: usize = 20_000;

fn read_at(p: &Path, at: u64, n: usize) -> Option<Vec<u8>> {
    let mut f = fs::File::open(p).ok()?;
    f.seek(SeekFrom::Start(at)).ok()?;
    let mut b = vec![0; n];
    f.read_exact(&mut b).ok()?;
    Some(b)
}

/// A GameCube or Wii disc header (an .iso's start, or sys\boot.bin of an unpacked disc).
fn nintendo_disc(p: &Path) -> Option<&'static str> {
    let h = read_at(p, 0, 0x20)?;
    if h[0x1c..0x20] == [0xC2, 0x33, 0x9F, 0x3D] {
        return Some("GameCube");
    }
    if h[0x18..0x1c] == [0x5D, 0x1C, 0x9E, 0xA3] {
        return Some("Wii");
    }
    None
}

/// What a disc image is for, from its contents.
fn disc_image(p: &Path) -> Option<&'static str> {
    if let Some(m) = nintendo_disc(p) {
        return Some(m);
    }
    // Xbox: XDVDFS, at the start of a game-only image or of a full disc's game partition.
    for at in [0x10000u64, 0x1830_0000 + 0x10000] {
        if read_at(p, at, 20).as_deref() == Some(b"MICROSOFT*XBOX*MEDIA") {
            return Some("Xbox");
        }
    }
    // PlayStation: Sony's licence text in the first sectors of the disc.
    let head = read_at(p, 0, 0x10000).or_else(|| fs::read(p).ok().filter(|b| b.len() < 0x10000))?;
    if head.windows(27).any(|w| w == b"Sony Computer Entertainment") {
        return Some("PlayStation");
    }
    None
}

fn by_extension(ext: &str, stem: &str) -> Option<&'static str> {
    Some(match ext {
        "z64" | "n64" | "v64" => "Nintendo 64",
        "sfc" | "smc" => "Super Nintendo",
        "nes" => "NES",
        "gba" => "Game Boy Advance",
        "gbc" => "Game Boy Color",
        "gb" => "Game Boy",
        "nds" => "Nintendo DS",
        "3ds" | "cia" => "Nintendo 3DS",
        // Not .md: that is a README.
        "gen" | "smd" => "Sega Genesis",
        "sms" => "Sega Master System",
        "pce" => "PC Engine",
        "xex" => "Xbox 360",
        "xbe" => "Xbox",
        "rpx" | "wud" | "wux" | "wua" => "Wii U",
        "xci" | "nsp" => "Nintendo Switch",
        "gcm" => "GameCube",
        "wbfs" => "Wii",
        // MAME names its disks in eight lower-case letters or fewer (kinst.chd); a CD game's .chd is named for the game.
        "chd" if stem.len() <= 8 && !stem.contains(' ') && stem == stem.to_lowercase() => "Arcade",
        _ => return None,
    })
}

/// Guess the original machine of the game whose program is `exe`.
pub fn detect(exe: &Path) -> Option<Origin> {
    let root = exe.parent()?;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut queue = VecDeque::from([(root.to_path_buf(), 0usize)]);
    let mut seen = 0;
    'walk: while let Some((dir, depth)) = queue.pop_front() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > MAX_ENTRIES {
                break 'walk;
            }
            let p = e.path();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                dirs.push(p.clone());
                if depth + 1 < DEPTH {
                    queue.push_back((p, depth + 1));
                }
            } else {
                files.push(p);
            }
        }
    }
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let found = |machine: &str, p: &Path| Some(Origin { machine: machine.into(), from: name(p) });
    let ext = |p: &Path| p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();

    // A ROM or a console's own program.
    for f in &files {
        let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(m) = by_extension(&ext(f), &stem) {
            return found(m, f);
        }
    }
    // A disc image, by its contents.
    for f in &files {
        if matches!(ext(f).as_str(), "iso" | "bin" | "img") {
            if let Ok(md) = f.metadata() {
                if md.len() >= 1 << 20 {
                    if let Some(m) = disc_image(f) {
                        return found(m, f);
                    }
                }
            }
        }
    }
    // An unpacked disc or cartridge, by its folders.
    let has_dir = |n: &str| dirs.iter().find(|d| name(d).eq_ignore_ascii_case(n));
    for d in &dirs {
        if name(d).eq_ignore_ascii_case("sys") {
            if let Some(m) = nintendo_disc(&d.join("boot.bin")) {
                return found(m, &d.join("boot.bin"));
            }
        }
    }
    if let (Some(e), Some(_)) = (has_dir("exefs"), has_dir("romfs")) {
        return found("Nintendo Switch", e);
    }
    if let Some(e) = has_dir("exefs") {
        return found("Nintendo Switch", e);
    }
    if let (Some(c), Some(_)) = (has_dir("code"), has_dir("content")) {
        return found("Wii U", c);
    }
    if let Some(s) = has_dir("sce_sys") {
        return found("PlayStation 4", s);
    }
    if let Some(u) = has_dir("USRDIR") {
        return found("PlayStation 3", u);
    }
    // Triforce arcade boards keep their saves as tri*.bin beside the game.
    for f in &files {
        let n = name(f).to_lowercase();
        if n.ends_with(".bin") && (n.starts_with("tridimm") || n.starts_with("tribackup")) {
            return found("Arcade (Triforce)", f);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses() {
        let root = std::env::temp_dir().join(format!("pb-origin-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let game = |name: &str| {
            let d = root.join(name);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("game.exe"), b"MZ").unwrap();
            d
        };
        let m = |d: &Path| detect(&d.join("game.exe")).map(|o| o.machine);

        let d = game("n64");
        fs::create_dir_all(d.join("rom")).unwrap();
        fs::write(d.join("rom").join("Mario (USA).z64"), b"x").unwrap();
        assert_eq!(m(&d).as_deref(), Some("Nintendo 64"));

        let d = game("gc");
        let mut iso = vec![0u8; 1 << 20];
        iso[0x1c..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
        fs::write(d.join("Luigi.iso"), &iso).unwrap();
        assert_eq!(m(&d).as_deref(), Some("GameCube"));

        let d = game("wii");
        fs::create_dir_all(d.join("DATA").join("sys")).unwrap();
        let mut boot = vec![0u8; 0x440];
        boot[0x18..0x1c].copy_from_slice(&[0x5D, 0x1C, 0x9E, 0xA3]);
        fs::write(d.join("DATA").join("sys").join("boot.bin"), &boot).unwrap();
        assert_eq!(m(&d).as_deref(), Some("Wii"));

        let d = game("switch");
        fs::create_dir_all(d.join("exefs")).unwrap();
        fs::create_dir_all(d.join("romfs")).unwrap();
        assert_eq!(m(&d).as_deref(), Some("Nintendo Switch"));

        let d = game("arcade");
        fs::write(d.join("kinst.chd"), b"x").unwrap();
        assert_eq!(m(&d).as_deref(), Some("Arcade"));

        let d = game("nothing");
        fs::write(d.join("readme.txt"), b"x").unwrap();
        assert_eq!(m(&d), None);
        let _ = fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod real {
    /// What it finds for the PC games in data\portbox.json (cargo test real_pc_games -- --ignored --nocapture).
    #[test]
    #[ignore]
    fn real_pc_games() {
        let cfg: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string("data/portbox.json").unwrap()).unwrap();
        for g in cfg["pc_games"].as_array().unwrap() {
            let exe = g["exe"].as_str().unwrap();
            let t = std::time::Instant::now();
            let o = super::detect(std::path::Path::new(exe));
            println!("{:<48} {:<22} {:<40} {:?}", exe.rsplit('\\').nth(1).unwrap_or(""), o.as_ref().map(|o| o.machine.as_str()).unwrap_or("-"),
                o.as_ref().map(|o| o.from.as_str()).unwrap_or(""), t.elapsed());
        }
    }
}
