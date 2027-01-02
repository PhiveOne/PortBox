//! The settings games keep for themselves: which they are, taking them back, and giving them to other games.
use crate::core::{defaults_of, own_settings, port_defaults, port_wins, set_own_file, AppState, Game};
use crate::ini::{same_value, IniDoc, IniMap};
use crate::machines::shared_keys;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// (scope, section, key) -> the games whose own value wins over one set there, each with that value. The scope is "" for a
/// setting of every platform, or a platform or board, as in global.ini.
pub type Kept = BTreeMap<(String, String, String), Vec<(String, String)>>;

/// A game's own settings that win over those in Settings.
pub fn chosen(state: &AppState, g: &Game) -> IniMap {
    let Ok(now) = crate::core::get_game_settings(state, g.id.clone()) else { return IniMap::new() };
    let (own, def) = (own_settings(&g.exe.with_file_name("settings.ini")), defaults_of(state, g));
    let mut out = IniMap::new();
    // Only what PortBox has a row for: the rest no setting of it reaches.
    for (s, keys) in &port_defaults(&g.family, &g.board) {
        for k in keys.keys() {
            let Some(v) = now.get(s).and_then(|m| m.get(k)) else { continue };
            if port_wins(&own, &def, s, k, Some(v)) { out.entry(s.clone()).or_default().insert(k.clone(), v.clone()); }
        }
    }
    out
}
pub fn kept(state: &AppState) -> Kept {
    let games: Vec<Game> = state.games.lock().unwrap().values().filter(|g| g.family != "pc" && g.has_settings).cloned().collect();
    let mut out = Kept::new();
    for g in games {
        for (s, keys) in chosen(state, &g) {
            for (k, v) in keys {
                let shared = shared_keys(&g.family).is_none_or(|l| l.iter().any(|x| x.0 == s && x.1 == k));
                let scopes = [shared.then_some(""), Some(g.family.as_str()), (g.board != g.family).then_some(g.board.as_str())];
                for scope in scopes.into_iter().flatten() {
                    out.entry((scope.to_string(), s.clone(), k.clone())).or_default().push((g.id.clone(), v.clone()));
                }
            }
        }
    }
    for l in out.values_mut() { l.sort(); }
    out
}

/// Games' settings files as they were before a change, to put back.
#[derive(Default)]
pub struct Files(Vec<(String, PathBuf, Option<Vec<u8>>)>);
impl Files {
    pub fn put_back(self, state: &AppState) -> Result<(), String> {
        let mut stayed = 0;
        for (id, p, bytes) in self.0 {
            if state.running.lock().unwrap().contains(&id) { stayed += 1; continue }
            match bytes { Some(b) => fs::write(&p, b), None if p.is_file() => fs::remove_file(&p), None => Ok(()) }.map_err(|e| format!("{}: {e}", p.display()))?;
        }
        if stayed > 0 { Err("Games that run now kept their settings.".into()) } else { Ok(()) }
    }
}
/// What a change of several games' settings did.
#[derive(Default)]
pub struct Done { pub games: usize, pub running: usize, pub files: Files }

/// Change settings in several games: `what` gives each its own. A value is set as the game's own; None gives the setting back
/// to Settings (the port's default until it is launched). Games that run, or have nothing to change, are left.
pub fn change(state: &AppState, ids: &[String], what: impl Fn(&Game) -> Vec<(String, String, Option<String>)>) -> Result<Done, String> {
    let mut done = Done::default();
    for id in ids {
        let Ok(g) = state.game(id) else { continue };
        if g.family == "pc" { continue }
        if state.running.lock().unwrap().contains(id) { done.running += 1; continue }
        let todo = what(&g);
        if todo.is_empty() { continue }
        let ini = g.exe.with_file_name("settings.ini");
        let own_file = ini.with_file_name(crate::core::OWN_FILE);
        for p in [&ini, &own_file] { done.files.0.push((id.clone(), p.clone(), fs::read(p).ok())); }
        crate::core::first_settings(&ini, &g.family)?;
        let (mut doc, mut own, def) = (IniDoc::load(&ini), own_settings(&ini), port_defaults(&g.family, &g.board));
        for (s, k, v) in todo {
            let name = crate::core::name_in(&doc, &g.family, &s, &k);
            match v {
                Some(v) => { doc.set(&s, &name, &v); own.entry(s).or_default().insert(k, v); }
                None => {
                    match def.get(&s).and_then(|m| m.get(&k)) { Some(d) => doc.set(&s, &name, d), None => doc.remove(&s, &name) }
                    if let Some(m) = own.get_mut(&s) { m.remove(&k); }
                }
            }
        }
        doc.save(&ini).and_then(|_| set_own_file(&ini, own)).map_err(|e| format!("{}: {e}", g.title))?;
        done.games += 1;
    }
    Ok(done)
}
/// Settings decides this setting for these games again.
pub fn use_global(state: &AppState, ids: &[String], s: &str, k: &str) -> Result<Done, String> {
    change(state, ids, |_| vec![(s.to_string(), k.to_string(), None)])
}
/// Settings decides everything for this game again.
pub fn use_global_for_all(state: &AppState, id: &str) -> Result<Done, String> {
    change(state, &[id.to_string()], |g| chosen(state, g).into_iter().flat_map(|(s, m)| m.into_keys().map(move |k| (s.clone(), k, None))).collect())
}
/// Give one game's own settings to others of its platform; what else those have chosen stays.
pub fn copy_to(state: &AppState, from: &str, ids: &[String]) -> Result<Done, String> {
    let g = state.game(from)?;
    let set = chosen(state, &g);
    if set.is_empty() { return Err(format!("{} has no settings of its own to copy.", g.title)) }
    let ids: Vec<String> = ids.iter().filter(|i| *i != from && state.game(i).is_ok_and(|x| x.family == g.family)).cloned().collect();
    change(state, &ids, |to| {
        let now = crate::core::get_game_settings(state, to.id.clone()).unwrap_or_default();
        let own = own_settings(&to.exe.with_file_name("settings.ini"));
        let fits = port_defaults(&to.family, &to.board);
        let has = |m: &IniMap, s: &str, k: &str, v: &str| m.get(s).and_then(|m| m.get(k)).is_some_and(|x| same_value(x, v));
        set.iter().flat_map(|(s, m)| m.iter().map(move |(k, v)| (s, k, v)))
            .filter(|(s, k, v)| fits.get(*s).is_some_and(|m| m.contains_key(*k)) && !(has(&now, s, k, v) && has(&own, s, k, v)))
            .map(|(s, k, v)| (s.clone(), k.clone(), Some(v.clone()))).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{make_game, tests::test_state, write_json, Config};

    fn port(s: &AppState, name: &str, ini: &str) -> Game {
        let dir = s.data.join("ports").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("NeoGeoPort.exe"), b"").unwrap();
        fs::write(dir.join("settings.ini"), ini).unwrap();
        let g = make_game(s, &dir, true).unwrap();
        s.games.lock().unwrap().insert(g.id.clone(), g.clone());
        g
    }

    #[test]
    fn settings_games_keep_and_give() {
        let s = test_state("choices");
        write_json(&s.data.join("portbox.json"), &Config::default()).unwrap();
        let a = port(&s, "Metal Slug", "[video]\nwindow_scale = 5\npacing_mode = vrr\n[input.p1]\npad.B2 = button:9\n");
        let b = port(&s, "Blazing Star", "[video]\nwindow_scale = 3\n");
        let c = port(&s, "Viewpoint", "[video]\nwindow_scale = 2 ; mine\n");
        let key = |scope: &str| (scope.to_string(), "video".to_string(), "window_scale".to_string());
        let k = kept(&s);
        assert_eq!(k[&key("")], [(a.id.clone(), "5".to_string()), (c.id.clone(), "2".to_string())]);
        assert!(k.contains_key(&key("neogeo")) && !k.contains_key(&("".into(), "video".into(), "pacing_mode".into())));
        let scale = |g: &Game| IniDoc::load(&g.exe.with_file_name("settings.ini")).get("video", "window_scale").unwrap();

        // Given to the others, as their own; then taken back.
        let all = [a.id.clone(), b.id.clone(), c.id.clone()];
        let d = copy_to(&s, &a.id, &all).unwrap();
        assert_eq!((d.games, scale(&b), scale(&c)), (2, "5".into(), "5".into()));
        assert_eq!(kept(&s)[&key("")].len(), 3);
        d.files.put_back(&s).unwrap();
        assert_eq!((scale(&b), scale(&c)), ("3".into(), "2".into()));
        assert!(fs::read_to_string(c.exe.with_file_name("settings.ini")).unwrap().contains("; mine"));
        assert_eq!(copy_to(&s, &b.id, &all).err().unwrap(), "Blazing Star has no settings of its own to copy.");

        // Settings decides again, for one setting in all games, then for one game's every setting. A running game is left.
        s.running.lock().unwrap().insert(c.id.clone());
        let d = use_global(&s, &all, "video", "window_scale").unwrap();
        assert_eq!((d.games, d.running, scale(&a)), (2, 1, "3".into()));
        assert_eq!(chosen(&s, &a).keys().collect::<Vec<_>>(), ["input.p1"]);
        use_global_for_all(&s, &a.id).unwrap();
        assert!(chosen(&s, &a).is_empty());
        let _ = fs::remove_dir_all(&s.data);
    }
}
