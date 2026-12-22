//! Searching the library: every word typed must be somewhere in a game's details, whatever its case, accents or
//! punctuation. "pacman" and "pac man" both find Pac-Man; "capcom 1994" finds Capcom's games of 1994.

/// Small letters and digits only; accents are taken off, spaces kept, other signs dropped.
fn plain(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).filter_map(|c| Some(match c {
        'à'..='å' | 'ā' => 'a', 'è'..='ë' | 'ē' => 'e', 'ì'..='ï' | 'ī' => 'i', 'ò'..='ö' | 'ø' | 'ō' => 'o', 'ù'..='ü' | 'ū' => 'u', 'ç' => 'c', 'ñ' => 'n', 'ý' | 'ÿ' => 'y',
        '_' | '/' | '\t' => ' ',
        c if c.is_alphanumeric() || c == ' ' => c,
        _ => return None,
    })).collect()
}

/// What a game can be found by, made once for each library read.
#[derive(Default)]
pub struct Hay { words: String, joined: String }
impl Hay {
    pub fn new<'a>(fields: impl IntoIterator<Item = &'a str>) -> Hay {
        let (mut words, mut joined) = (String::new(), String::new());
        for f in fields {
            let p = plain(f);
            joined.extend(p.chars().filter(|c| *c != ' '));
            words.push_str(&p);
            // Nothing is found across two fields.
            words.push('\n');
            joined.push('\n');
        }
        Hay { words, joined }
    }
}

pub struct Query(Vec<String>);
impl Query {
    pub fn new(s: &str) -> Query { Query(plain(s).split_whitespace().map(str::to_string).collect()) }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    /// A word may also run over a space ("megaman" finds Mega Man), but a short one would find too much that way.
    pub fn finds(&self, h: &Hay) -> bool {
        self.0.iter().all(|w| h.words.contains(w.as_str()) || w.chars().count() >= 5 && h.joined.contains(w.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds() {
        let hit = |q: &str, f: &[&str]| Query::new(q).finds(&Hay::new(f.iter().copied()));
        let pac = ["Pac-Man", "Namco", "1980"];
        for q in ["pacman", "pac-man", "pac man", "PAC", "namco 1980", "1980 pac", ""] { assert!(hit(q, &pac), "{q}"); }
        assert!(!hit("pac 1981", &pac) && !hit("pacmann", &pac));
        assert!(hit("megaman", &["Mega Man 2"]) && hit("mega man 2", &["Mega Man 2"]) && hit("pokemon", &["Pokémon"]));
        assert!(hit("blues journey", &["Blue's Journey"]) && hit("r type", &["R-Type III"]) && hit("rtype", &["R-Type III"]));
        // Not from the end of one word into the next for short words, nor from one field into the next.
        assert!(!hit("eon", &["The One"]) && !hit("man19", &["Pac-Man", "1980"]));
    }
}
