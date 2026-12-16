//! What a game is: its title, set, year, maker, genre and series, from meta/meta.json (tools/make_meta.py) by the port's
//! folder name. Arcade folders are MAME's descriptions (":" written "_"), NES and SNES folders No-Intro names, Genesis
//! and PC Engine folders the title with dashes and the region after them.

use serde::Deserialize;
use std::collections::HashMap;

const META_JSON: &str = include_str!("../meta/meta.json");

#[derive(Deserialize, Clone, Default)]
pub struct Entry {
    #[serde(default)]
    pub title: String,
    #[serde(default, deserialize_with = "year")]
    pub year: String,
    #[serde(default)]
    pub developer: String,
    #[serde(default)]
    pub machine: String,
    #[serde(default)]
    pub parent: String,
    #[serde(default)]
    pub genre: String,
    #[serde(default)]
    pub series: String,
}

fn year<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => s,
        _ => String::new(),
    })
}

#[derive(Deserialize, Default)]
struct File {
    arcade: HashMap<String, Entry>,
    nes: HashMap<String, Entry>,
    snes: HashMap<String, Entry>,
    genesis: HashMap<String, Entry>,
    pce: HashMap<String, Entry>,
}

#[derive(Clone, Default)]
pub struct Found {
    pub set: String,
    pub entry: Entry,
}

pub struct Meta {
    arcade: HashMap<String, Entry>,
    /// normalized title -> sets (exact description first)
    arcade_index: HashMap<String, Vec<String>>,
    /// normalized titles of the non-arcade games (nes/snes/genesis/pce) -> entries
    titles: HashMap<String, Entry>,
}

pub fn norm(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// "Street Fighter Alpha 3 (Europe 980904)" -> "Street Fighter Alpha 3"; "Art of Fighting / Ryuuko no Ken" -> "Art of Fighting";
/// "Legend of Zelda, The (USA)" -> "The Legend of Zelda".
pub fn clean_title(t: &str) -> String {
    let first = t.split(" / ").next().unwrap_or(t);
    let mut s = first.to_string();
    while let Some(open) = s.rfind(" (") {
        if s.ends_with(')') {
            s.truncate(open);
        } else {
            break;
        }
    }
    let s = s.trim().to_string();
    for art in [", The", ", A", ", An"] {
        if let Some(i) = s.find(art) {
            let rest = &s[i + art.len()..];
            if rest.is_empty() || rest.starts_with(' ') || rest.starts_with(" -") {
                return format!("{} {}{}", &art[2..], &s[..i], rest);
            }
        }
    }
    s
}

impl Meta {
    pub fn load() -> Meta {
        let f: File = serde_json::from_str(META_JSON).unwrap_or_default();
        let mut idx: HashMap<String, Vec<String>> = HashMap::new();
        let mut sets: Vec<&String> = f.arcade.keys().collect();
        // parents before clones, so a shared short title finds the parent
        sets.sort_by_key(|s| (!f.arcade[*s].parent.is_empty(), (*s).clone()));
        for s in &sets {
            let e = &f.arcade[*s];
            idx.entry(norm(&e.title)).or_default().insert(0, (*s).clone());
        }
        for s in &sets {
            let e = &f.arcade[*s];
            let clean = clean_title(&e.title);
            let before_dash = clean.split(" - ").next().unwrap_or("").to_string();
            for k in [norm(e.title.split(" / ").next().unwrap_or("")), norm(&clean), norm(&before_dash)] {
                let v = idx.entry(k).or_default();
                if !v.contains(s) {
                    v.push((*s).clone());
                }
            }
        }
        let mut titles = HashMap::new();
        for section in [f.nes, f.snes, f.genesis, f.pce] {
            for (k, v) in section {
                titles.insert(norm(&clean_title(&k)), v.clone());
                titles.insert(norm(&k), v);
            }
        }
        Meta { arcade: f.arcade, arcade_index: idx, titles }
    }

    /// The arcade set of a port folder, among the boards of `boards` (e.g. ["cps2"]).
    fn arcade(&self, folder: &str, boards: &[&str]) -> Option<Found> {
        let fits = |s: &String| boards.contains(&self.arcade[s].machine.as_str());
        for key in [norm(folder), norm(&clean_title(folder))] {
            if let Some(sets) = self.arcade_index.get(&key) {
                if let Some(s) = sets.iter().find(|s| fits(s)) {
                    let mut entry = self.arcade[s].clone();
                    if !entry.parent.is_empty() {
                        if let Some(p) = self.arcade.get(&entry.parent) {
                            if entry.genre.is_empty() {
                                entry.genre = p.genre.clone();
                            }
                            if entry.series.is_empty() {
                                entry.series = p.series.clone();
                            }
                        }
                    }
                    return Some(Found { set: s.clone(), entry });
                }
            }
        }
        None
    }

    /// A nes or snes port folder: the title without its region parentheses ("Super Metroid (Japan, USA) (En,Ja)").
    fn titled(&self, folder: &str) -> Option<Found> {
        let t = clean_title(folder);
        self.titles.get(&norm(&t)).or_else(|| self.titles.get(&norm(&folder_no_paren(folder)))).map(|e| Found {
            set: String::new(),
            entry: Entry { title: t, ..e.clone() },
        })
    }

    /// A genesis or pce port folder, which spells the title with dashes and puts the region words after it
    /// ("Thunder-Force-IV-Japan"): try the whole folder, then drop trailing words until one matches.
    fn dashed(&self, folder: &str) -> Option<Found> {
        let words: Vec<&str> = folder.split('-').collect();
        for n in (1..=words.len()).rev() {
            let t = words[..n].join(" ");
            if let Some(e) = self.titles.get(&norm(&t)) {
                return Some(Found { set: String::new(), entry: Entry { title: t, ..e.clone() } });
            }
        }
        None
    }

    pub fn find(&self, family: &str, board: &str, folder: &str) -> Option<Found> {
        match family {
            "neogeo" => self.arcade(folder, &["neogeo"]),
            "cps" => self.arcade(folder, &[board]).or_else(|| self.arcade(folder, &["cps1", "cps2", "cps3"])),
            "nes" | "snes" => self.titled(folder),
            "genesis" | "pce" => self.dashed(folder),
            _ => None,
        }
    }
}

fn folder_no_paren(f: &str) -> String {
    f.split(" (").next().unwrap_or(f).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(clean_title("Legend of Zelda, The (USA)"), "The Legend of Zelda");
        assert_eq!(clean_title("Street Fighter Alpha 3 (Europe 980904)"), "Street Fighter Alpha 3");
        let m = Meta::load();
        let f = m.find("cps", "cps2", "Street Fighter Alpha 3 (Europe 980904)").unwrap();
        assert_eq!((f.set.as_str(), f.entry.genre.as_str()), ("sfa3", "Fighting"));
        let f = m.find("cps", "cps1", "Street Fighter II_ The World Warrior (World 910522)").unwrap();
        assert_eq!(f.set, "sf2");
        assert_eq!(m.find("neogeo", "neogeo", "Metal Slug 3").unwrap().set, "mslug3");
        assert_eq!(m.find("neogeo", "neogeo", "Crossed Swords (ALM-002 ~ ALH-002)").unwrap().set, "crsword");
        assert_eq!(m.find("nes", "nes", "Castlevania (USA)").unwrap().entry.year, "1986");
        assert_eq!(m.find("nes", "nes", "Legend of Zelda, The (USA)").unwrap().entry.genre, "Action Adventure");
        let f = m.find("snes", "snes", "Super Metroid (Japan, USA) (En,Ja)").unwrap();
        assert_eq!((f.entry.genre.as_str(), f.entry.series.as_str()), ("Action Adventure", "Metroid"));
        let f = m.find("snes", "snes", "Legend of Zelda, The - A Link to the Past (USA)").unwrap();
        assert_eq!(f.entry.genre, "Action Adventure");
        let f = m.find("genesis", "genesis", "Thunder-Force-IV-Japan").unwrap();
        assert_eq!(f.entry.genre, "Shoot 'em Up");
        let f = m.find("genesis", "genesis", "Beyond-Oasis-USA").unwrap();
        assert_eq!(f.entry.title, "Beyond Oasis");
        let f = m.find("pce", "pce", "Bonk-s-Adventure-USA").unwrap();
        assert_eq!(f.entry.genre, "Platform");
        let f = m.find("pce", "pce", "1941-Counter-Attack-Japan").unwrap();
        assert_eq!(f.entry.genre, "Shoot 'em Up");
        assert!(m.find("pce", "pce", "Some-Unlisted-Game-Japan").is_none());
    }
}
