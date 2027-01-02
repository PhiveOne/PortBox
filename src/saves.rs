//! What a port keeps beside its settings, and what PortBox keeps of a port: its saves in a .zip and back, its history when
//! its folder gets another name, and the folders themselves when they lie elsewhere (another PC, another drive).
use crate::core::{files_under, now, title_image, today, AppState, Config, Game, Stats, IMAGE_EXTS};
use crate::meta::{clean_title, norm};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------------------------------------ saves
/// Is this a save, by its place beside the port's program ("saves/game.srm", "states/1.bin", "native_save_1.bin")?
fn is_save(rel: &str) -> bool {
    let r = rel.to_lowercase();
    if r.starts_with("saves/") || r.starts_with("states/") { return true }
    !r.contains('/') && (r.starts_with("native_save_") || [".srm", ".sav", ".brm"].iter().any(|e| r.ends_with(e)))
}
fn place(g: &Game) -> PathBuf { g.exe.parent().map(Path::to_path_buf).unwrap_or_default() }
/// A port's save files, each with its path from the program's folder. None for a PC game: PortBox does not know where its saves are.
pub fn save_files(g: &Game) -> Vec<(String, PathBuf)> {
    if g.family == "pc" { return Vec::new() }
    let dir = place(g);
    let mut all = Vec::new();
    for d in ["saves", "states"] { files_under(&dir.join(d), &mut all); }
    all.extend(fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()));
    let mut out: Vec<(String, PathBuf)> = all.into_iter().filter_map(|p| Some((p.strip_prefix(&dir).ok()?.to_string_lossy().replace('\\', "/"), p)))
        .filter(|(r, _)| is_save(r)).collect();
    out.sort();
    out
}
/// The folder to show for *Open saves folder*.
pub fn saves_folder(g: &Game) -> PathBuf {
    let dir = place(g);
    ["saves", "states"].iter().map(|d| dir.join(d)).find(|d| fs::read_dir(d).is_ok_and(|mut r| r.next().is_some())).unwrap_or(dir)
}
const NOTE: &str = "portbox-saves.json";

/// Write games' saves to a .zip, each under `saves/<game id>/`. Returns how many games and files it holds.
pub fn write_saves(games: &[Game], to: &Path) -> Result<(usize, usize), String> {
    use std::io::Write;
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let part = to.with_extension("zip.part");
    let (mut with, mut n) = (0, 0);
    let done = (|| {
        let mut zip = zip::ZipWriter::new(fs::File::create(&part).map_err(|e| err(&e))?);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(NOTE, opts).map_err(|e| err(&e))?;
        zip.write_all(serde_json::json!({ "app": "PortBox", "saves": 1, "made": now() }).to_string().as_bytes()).map_err(|e| err(&e))?;
        for g in games {
            let files = save_files(g);
            with += !files.is_empty() as usize;
            for (rel, p) in files {
                zip.start_file(format!("saves/{}/{rel}", g.id), opts).map_err(|e| err(&e))?;
                zip.write_all(&fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?).map_err(|e| err(&e))?;
                n += 1;
            }
        }
        zip.finish().map(|_| ()).map_err(|e| err(&e))
    })();
    // A backup cut short is never taken for a whole one.
    let done = done.and_then(|_| if n == 0 { Err("There are no saves to back up yet.".into()) } else { fs::rename(&part, to).map_err(|e| err(&e)) });
    if done.is_err() { let _ = fs::remove_file(&part); }
    done.map(|_| (with, n))
}

/// Put saves back from a .zip of `write_saves`: one game's (`only`), or those of every game it holds that is here. What they
/// replace is first backed up the same way. Files the .zip lacks stay. Returns how many games and files, and that backup.
pub fn read_saves(state: &AppState, only: Option<&str>, from: &Path) -> Result<(usize, usize, Option<PathBuf>), String> {
    use std::io::Read;
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let mut zip = zip::ZipArchive::new(fs::File::open(from).map_err(|e| err(&e))?).map_err(|e| format!("not a backup of saves: {e}"))?;
    let mut held: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    for i in 0..zip.len() {
        let f = zip.by_index(i).map_err(|e| err(&e))?;
        let Some(name) = f.enclosed_name().map(|n| n.to_string_lossy().replace('\\', "/")) else { return Err("it holds a path outside its folder".into()) };
        let parts: Vec<&str> = name.splitn(4, '/').collect();
        if let (false, ["saves", family, folder, rel]) = (f.is_dir(), &parts[..]) {
            if is_save(rel) && !rel.split('/').any(|p| p == "..") { held.entry(format!("{family}/{folder}")).or_default().push((rel.to_string(), i)); }
        }
    }
    if held.is_empty() { return Err(format!("{} holds no saves PortBox made a backup of.", from.display())) }
    let mut todo: Vec<(Game, Vec<(String, usize)>)> = Vec::new();
    match only {
        Some(id) => {
            let g = state.game(id)?;
            // A game whose folder has another name now: its own backup holds one game of its platform.
            let alike: Vec<String> = held.keys().filter(|k| k.starts_with(&format!("{}/", g.family))).cloned().collect();
            let key = if held.contains_key(id) { id.to_string() } else if alike.len() == 1 && held.len() == 1 { alike[0].clone() } else { return Err(format!("That backup holds no saves of {}.", g.title)) };
            todo.push((g, held.remove(&key).unwrap()));
        }
        None => for (id, files) in held { if let Ok(g) = state.game(&id) { todo.push((g, files)); } },
    }
    if todo.is_empty() { return Err("None of the games in that backup is in PortBox.".into()) }
    if let Some((g, _)) = todo.iter().find(|(g, _)| state.running.lock().unwrap().contains(&g.id) || crate::core::in_use(&g.exe)) {
        return Err(format!("{} is running: put its saves back after it quits.", g.title));
    }
    let now_there: Vec<Game> = todo.iter().map(|t| t.0.clone()).filter(|g| !save_files(g).is_empty()).collect();
    let kept = if now_there.is_empty() { None } else {
        let to = state.data.join("backups").join(format!("saves-{}-{}.zip", today(), now()));
        fs::create_dir_all(to.parent().unwrap()).map_err(|e| err(&e))?;
        write_saves(&now_there, &to)?;
        Some(to)
    };
    let (games, mut n) = (todo.len(), 0);
    for (g, files) in todo {
        for (rel, i) in files {
            let mut bytes = Vec::new();
            zip.by_index(i).map_err(|e| err(&e))?.read_to_end(&mut bytes).map_err(|e| err(&e))?;
            let to = place(&g).join(rel);
            fs::create_dir_all(to.parent().unwrap()).map_err(|e| err(&e))?;
            let tmp = to.with_extension("portbox-part");
            fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, &to)).map_err(|e| format!("{}: {e}", to.display()))?;
            n += 1;
        }
    }
    Ok((games, n, kept))
}

// ------------------------------------------------------------------------------------------------ history
/// A record of a port that is not found now: its id, and how often it was played.
#[derive(Clone, Debug, PartialEq)]
pub struct Old { pub id: String, pub plays: u32, pub secs: u64 }
/// Records (play times, favorites, details, categories) of ports that are not in the library.
pub fn old_records(cfg: &Config, stats: &HashMap<String, Stats>, games: &[Game]) -> Vec<Old> {
    let here: HashSet<&str> = games.iter().map(|g| g.id.as_str()).collect();
    let mut ids: HashSet<&String> = stats.iter().filter(|(_, s)| s.favorite || s.play_count > 0 || s.playtime_secs > 0).map(|s| s.0).collect();
    ids.extend(cfg.port_details.keys().chain(cfg.platform_moves.keys()));
    let mut out: Vec<Old> = ids.into_iter().filter(|id| !here.contains(id.as_str()) && !id.starts_with("pc/"))
        .map(|id| { let s = stats.get(id); Old { id: id.clone(), plays: s.map_or(0, |s| s.play_count), secs: s.map_or(0, |s| s.playtime_secs) } }).collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}
/// How like two folder names are: 2, the same but for signs and spaces (the Genesis and PC Engine scripts' dashes, cut at 40
/// characters); 1, the same title of another region or version; 0, not.
fn alike(a: &str, b: &str) -> u8 {
    let (x, y) = (norm(a), norm(b));
    if x.is_empty() || y.is_empty() { return 0 }
    let cut = |short: &str, long: &str, s: &str| short.len() == 40 && s.len() >= 24 && long.starts_with(s);
    if x == y || cut(a, &y, &x) || cut(b, &x, &y) { return 2 }
    (norm(&clean_title(a)) == norm(&clean_title(b))) as u8
}
fn folder(id: &str) -> &str { id.split_once('/').map_or(id, |x| x.1) }
/// Has PortBox a history of this game already?
fn untouched(g: &Game) -> bool { g.stats.play_count == 0 && g.stats.playtime_secs == 0 && !g.edited }
/// The old records this game may take over, the surest first.
pub fn records_for(g: &Game, old: &[Old]) -> Vec<Old> {
    if g.family == "pc" || !untouched(g) { return Vec::new() }
    let mut l: Vec<(u8, &Old)> = old.iter().filter(|o| o.id.split('/').next() == Some(&g.family)).map(|o| (alike(folder(&o.id), &g.folder), o)).filter(|x| x.0 > 0).collect();
    l.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.secs.cmp(&a.1.secs)));
    l.into_iter().map(|x| x.1.clone()).collect()
}
/// Old records that are surely of a game here (the same name but for its signs, one record for one game): (record, game).
pub fn sure_records(games: &[Game], old: &[Old]) -> Vec<(String, String)> {
    let fits = |o: &Old, g: &Game| o.id.split('/').next() == Some(&g.family) && alike(folder(&o.id), &g.folder) == 2;
    let free: Vec<&Game> = games.iter().filter(|g| g.family != "pc" && untouched(g)).collect();
    old.iter().filter_map(|o| {
        let mut l = free.iter().filter(|g| fits(o, g));
        let g = l.next()?;
        (l.next().is_none() && old.iter().filter(|o| fits(o, g)).count() == 1).then(|| (o.id.clone(), g.id.clone()))
    }).collect()
}
/// Give games the records of other ids: (record, game). The records are theirs from then on.
pub fn take_over(state: &AppState, pairs: &[(String, String)]) -> Result<(), String> {
    let mut cfg = state.config()?;
    let _l = state.lock.lock().unwrap();
    let mut stats = state.stats()?;
    for (from, to) in pairs {
        if let Some(o) = stats.remove(from) { stats.entry(to.clone()).or_default().add(o); }
        if let Some(d) = cfg.port_details.remove(from) { cfg.port_details.entry(to.clone()).or_insert(d); }
        if let Some(t) = cfg.platform_moves.remove(from) { cfg.platform_moves.entry(to.clone()).or_insert(t); }
        for c in cfg.collections.values_mut() { if c.remove(from) { c.insert(to.clone()); } }
        // Its title screen in the common folder, which goes by the folder's name too. Copied: the old folder may come back.
        if let (Ok(g), Some((family, name))) = (state.game(to), from.split_once('/')) {
            let dir = state.data.join("titlescreens").join(family);
            let pic = IMAGE_EXTS.iter().map(|e| dir.join(format!("{name}.{e}"))).find(|p| p.is_file());
            if let (Some(p), None) = (pic, title_image(&state.data, family, Path::new(&g.dir), &g.folder)) {
                let _ = fs::copy(&p, dir.join(format!("{}.{}", g.folder, crate::pcrun::ending(&p))));
            }
        }
    }
    state.save_config(&cfg)?;
    crate::core::write_json(&state.data.join("library.json"), &stats)
}

// ------------------------------------------------------------------------------------------------ folders elsewhere
/// `p` under `to` instead of `from`, if it was under that.
fn under(p: &str, from: &Path, to: &Path) -> Option<PathBuf> {
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), Path::new(p).components().collect());
    let same = a.len() <= b.len() && a.iter().zip(&b).all(|(x, y)| x.as_os_str().eq_ignore_ascii_case(y.as_os_str()));
    same.then(|| b[a.len()..].iter().fold(to.to_path_buf(), |d, c| d.join(c)))
}
/// Take the folders and programs that are gone from where `moves` (old place, new place) leads, first match first, where they are
/// found there. Returns how many.
pub fn follow(state: &AppState, moves: &[(PathBuf, PathBuf)]) -> Result<usize, String> {
    let mut cfg = state.config()?;
    let there = |p: &str, file: bool| -> Option<String> {
        let gone = if file { !Path::new(p).is_file() } else { !Path::new(p).is_dir() };
        if !gone { return None }
        moves.iter().filter_map(|(a, b)| under(p, a, b)).find(|q| if file { q.is_file() } else { q.is_dir() }).map(|q| q.to_string_lossy().into_owned())
    };
    let mut n = 0;
    for list in [&mut cfg.ports_dirs, &mut cfg.games, &mut cfg.removed_games] {
        for p in list.iter_mut() { if let Some(q) = there(p, false) { *p = q; n += 1; } }
        let mut seen = HashSet::new();
        list.retain(|p| seen.insert(p.to_lowercase()));
    }
    while let Some((i, q)) = cfg.pc_games.iter().enumerate().find_map(|(i, g)| there(&g.exe, true).map(|q| (i, q))) {
        crate::core::move_pc_game(state, &mut cfg, i, &q);
        n += 1;
    }
    if n > 0 { state.save_config(&cfg)?; }
    Ok(n)
}
/// Where things are now that PortBox's own folder is `new` and was `old`: as they lay around it, the nearest first.
pub fn around(old: &Path, new: &Path) -> Vec<(PathBuf, PathBuf)> {
    if old.as_os_str().is_empty() || old == new { return Vec::new() }
    old.ancestors().zip(new.ancestors()).map(|(a, b)| (a.to_path_buf(), b.to_path_buf())).collect()
}
/// A ports folder found again by the player: it, and what else has gone the same way.
pub fn found_folder(state: &AppState, was: &str, is: &Path) -> Result<usize, String> {
    // The names both end with say nothing of the move: what is before them is the old place and the new.
    let mut moves = vec![(PathBuf::from(was), is.to_path_buf())];
    let (mut a, mut b) = (PathBuf::from(was), is.to_path_buf());
    while a.file_name().zip(b.file_name()).is_some_and(|(x, y)| x.eq_ignore_ascii_case(y)) && a.pop() && b.pop() { moves.push((a.clone(), b.clone())); }
    follow(state, &moves)
}

impl Stats {
    /// Another record of the same game.
    pub fn add(&mut self, o: Stats) {
        self.favorite |= o.favorite;
        self.play_count += o.play_count;
        self.last_played = self.last_played.max(o.last_played);
        self.playtime_secs += o.playtime_secs;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::tests::{test_game, test_state};
    use crate::core::{pc_key, Details};

    fn pc_id(exe: &str) -> String { format!("pc/{}", pc_key(exe)) }

    fn port(s: &AppState, id: &str) -> Game {
        let folder = folder(id).to_string();
        let dir = s.data.join("ports").join(&folder);
        fs::create_dir_all(&dir).unwrap();
        let mut g = test_game(id, id.split('/').next().unwrap(), &folder, None);
        (g.dir, g.exe) = (dir.to_string_lossy().into_owned(), dir.join("GenesisPort.exe"));
        fs::write(&g.exe, b"").unwrap();
        s.games.lock().unwrap().insert(g.id.clone(), g.clone());
        g
    }

    #[test]
    fn saves_go_to_a_zip_and_back() {
        let s = test_state("saves");
        let g = port(&s, "genesis/Shining Force (USA)");
        let d = g.exe.parent().unwrap().to_path_buf();
        for (f, t) in [("saves/a.srm", "one"), ("states/slot1.bin", "two"), ("native_save_1.bin", "three"), ("rom.bin", "rom"), ("settings.ini", "x"), ("logs/r.sav", "log")] {
            fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            fs::write(d.join(f), t).unwrap();
        }
        assert_eq!(save_files(&g).into_iter().map(|f| f.0).collect::<Vec<_>>(), ["native_save_1.bin", "saves/a.srm", "states/slot1.bin"]);
        let zip = s.data.join("s.zip");
        let empty = port(&s, "genesis/Columns (USA)");
        assert_eq!(write_saves(&[g.clone(), empty.clone()], &zip).unwrap(), (1, 3));
        assert!(write_saves(&[empty.clone()], &s.data.join("none.zip")).is_err() && !s.data.join("none.zip").exists());
        fs::write(d.join("saves/a.srm"), "later").unwrap();
        fs::remove_file(d.join("native_save_1.bin")).unwrap();
        assert!(read_saves(&s, Some(&empty.id), &zip).is_ok(), "a renamed game's only backup");
        let (games, files, kept) = read_saves(&s, None, &zip).unwrap();
        assert_eq!((games, files), (1, 3));
        assert_eq!(fs::read_to_string(d.join("saves/a.srm")).unwrap(), "one");
        assert!(d.join("native_save_1.bin").is_file());
        // What was replaced can be had back.
        read_saves(&s, None, &kept.unwrap()).unwrap();
        assert_eq!(fs::read_to_string(d.join("saves/a.srm")).unwrap(), "later");
        s.running.lock().unwrap().insert(g.id.clone());
        assert!(read_saves(&s, Some(&g.id), &zip).is_err(), "not while it runs");
        let _ = fs::remove_dir_all(&s.data);
    }

    #[test]
    fn a_renamed_port_takes_over_its_history() {
        let s = test_state("history");
        let (a, b) = (port(&s, "genesis/Air Diver (Japan)"), port(&s, "genesis/Columns (USA, Europe)"));
        let mut cfg = Config::default();
        cfg.port_details.insert("genesis/Air-Diver-Japan".into(), Details { year: "1990".into(), ..Default::default() });
        cfg.collections.insert("To finish".into(), ["genesis/Air-Diver-Japan".to_string()].into());
        s.save_config(&cfg).unwrap();
        fs::write(s.data.join("library.json"), r#"{"genesis/Air-Diver-Japan":{"play_count":3,"playtime_secs":60},"genesis/Columns-World":{"favorite":true},"genesis/Gone":{"play_count":1},"genesis/Empty":{}}"#).unwrap();
        let games = [a.clone(), b.clone()];
        let old = old_records(&cfg, &s.stats().unwrap(), &games);
        assert_eq!(old.len(), 3, "{old:?}");
        assert_eq!(sure_records(&games, &old), [("genesis/Air-Diver-Japan".to_string(), a.id.clone())]);
        assert_eq!(records_for(&a, &old)[0].id, "genesis/Air-Diver-Japan");
        take_over(&s, &sure_records(&games, &old)).unwrap();
        let (st, c) = (s.stats().unwrap(), s.config().unwrap());
        assert_eq!((st[&a.id].play_count, c.port_details[&a.id].year.as_str()), (3, "1990"));
        assert!(c.collections["To finish"].contains(&a.id) && !st.contains_key("genesis/Air-Diver-Japan"));
        assert!(st.contains_key("genesis/Gone"), "the others stay");
        assert_eq!(alike("Long-Title-Of-A-Game-That-Is-Cut-Here-By", "Long Title Of A Game That Is Cut Here By The Script (USA)"), 2);
        assert_eq!((alike("Gauntlet (USA)", "Gauntlet (Japan)"), alike("Gauntlet (USA)", "Gauntlet II (USA)")), (1, 0));
        let _ = fs::remove_dir_all(&s.data);
    }

    #[test]
    fn folders_are_found_at_their_new_place() {
        let s = test_state("moved-all");
        let new = s.data.join("D").join("dev");
        for d in ["portbox", "nes/ports", "snes/ports"] { fs::create_dir_all(new.join(d)).unwrap(); }
        fs::write(new.join("nes").join("g.exe"), b"").unwrap();
        let old = Path::new("Q:\\agent");
        let p = |r: &str| old.join(r).to_string_lossy().into_owned();
        let cfg = Config { ports_dirs: vec![p("nes\\ports"), p("lost")], pc_games: vec![crate::core::PcGame { exe: p("nes\\g.exe"), title: "G".into(), ..Default::default() }], ..Default::default() };
        s.save_config(&cfg).unwrap();
        fs::write(s.data.join("library.json"), format!("{{\"{}\":{{\"play_count\":2}}}}", pc_id(&p("nes\\g.exe")))).unwrap();
        assert_eq!(follow(&s, &around(&old.join("portbox"), &new.join("portbox"))).unwrap(), 2);
        let c = s.config().unwrap();
        assert_eq!(Path::new(&c.ports_dirs[0]), new.join("nes").join("ports"));
        assert_eq!(c.ports_dirs[1], p("lost"), "one not found keeps its old place");
        assert_eq!(s.stats().unwrap()[&pc_id(&c.pc_games[0].exe)].play_count, 2);
        // One folder shown by hand leads to the others.
        s.save_config(&Config { ports_dirs: vec![p("nes\\ports"), p("snes\\ports")], ..Default::default() }).unwrap();
        assert_eq!(found_folder(&s, &p("nes\\ports"), &new.join("nes").join("ports")).unwrap(), 2);
        let _ = fs::remove_dir_all(&s.data);
    }
}
