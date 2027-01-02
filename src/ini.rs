//! settings.ini as the ports write it: `[section]` lines, `key = value ; comment` lines, `#`/`;` comment lines.
//! Edits keep every other line (and a changed key's trailing comment) as it was.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// section -> key -> value (comments stripped).
pub type IniMap = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Default, Clone)]
pub struct IniDoc {
    lines: Vec<String>,
}

fn section_name(line: &str) -> Option<&str> {
    let t = line.trim();
    if t.starts_with('[') {
        t[1..].find(']').map(|e| t[1..1 + e].trim())
    } else {
        None
    }
}

/// (key, value, comment suffix starting at ';' or "") of a `key = value` line.
fn split_entry(line: &str) -> Option<(String, String, String)> {
    let t = line.trim();
    if t.is_empty() || t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    let eq = t.find('=')?;
    let key = t[..eq].trim().to_string();
    let rest = &t[eq + 1..];
    let (val, comment) = match rest.find(';') {
        Some(c) => (rest[..c].trim().to_string(), rest[c..].to_string()),
        None => (rest.trim().to_string(), String::new()),
    };
    Some((key, val, comment))
}

impl IniDoc {
    pub fn with_header(lines: &[&str]) -> IniDoc {
        IniDoc { lines: lines.iter().map(|l| l.to_string()).collect() }
    }

    pub fn load(path: &Path) -> IniDoc {
        let text = fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        IniDoc::parse(&text)
    }

    /// Some editors begin a file with a byte order mark: it is no part of the first line.
    pub fn parse(text: &str) -> IniDoc {
        IniDoc { lines: text.trim_start_matches('\u{feff}').lines().map(|l| l.to_string()).collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.iter().all(|l| l.trim().is_empty())
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut text = self.lines.join("\r\n");
        text.push_str("\r\n");
        let tmp = path.with_extension("ini.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path)
    }

    pub fn to_map(&self) -> IniMap {
        let mut map = IniMap::new();
        let mut section = String::new();
        for line in &self.lines {
            if let Some(s) = section_name(line) {
                section = s.to_string();
                continue;
            }
            if let Some((k, v, _)) = split_entry(line) {
                map.entry(section.clone()).or_default().insert(k, v);
            }
        }
        map
    }

    /// Index of the `key` line in `section`, and the line index where the section ends (for appending).
    fn find(&self, section: &str, key: &str) -> (Option<usize>, Option<usize>) {
        let mut cur: Option<&str> = None;
        let mut found = None;
        let mut end = None;
        for (i, line) in self.lines.iter().enumerate() {
            if let Some(s) = section_name(line) {
                cur = Some(s);
                continue;
            }
            if cur == Some(section) {
                if !line.trim().is_empty() {
                    end = Some(i + 1);
                }
                if let Some((k, _, _)) = split_entry(line) {
                    if k == key {
                        found = Some(i);
                    }
                }
            }
        }
        if end.is_none() {
            // An empty section: append right after its header.
            end = self.lines.iter().position(|l| section_name(l) == Some(section)).map(|i| i + 1);
        }
        (found, end)
    }

    pub fn get(&self, section: &str, key: &str) -> Option<String> {
        let (i, _) = self.find(section, key);
        i.and_then(|i| split_entry(&self.lines[i]).map(|(_, v, _)| v))
    }

    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let (found, end) = self.find(section, key);
        match (found, end) {
            (Some(i), _) => {
                let (_, _, comment) = split_entry(&self.lines[i]).unwrap_or_default();
                self.lines[i] = if comment.is_empty() {
                    format!("{key} = {value}")
                } else {
                    format!("{key} = {value}    {comment}")
                };
            }
            (None, Some(e)) => self.lines.insert(e, format!("{key} = {value}")),
            (None, None) => {
                if self.lines.last().map_or(false, |l| !l.trim().is_empty()) {
                    self.lines.push(String::new());
                }
                self.lines.push(format!("[{section}]"));
                self.lines.push(format!("{key} = {value}"));
            }
        }
    }

    /// Gives a key another name where it stands; where the section has one of that name already, that one counts.
    pub fn rename(&mut self, section: &str, key: &str, new: &str) {
        while let (Some(i), _) = self.find(section, key) {
            if self.get(section, new).is_some() {
                self.lines.remove(i);
            } else {
                let (_, v, comment) = split_entry(&self.lines[i]).unwrap_or_default();
                self.lines[i] = format!("{new} = {v}{}{comment}", if comment.is_empty() { "" } else { "    " });
            }
        }
    }

    pub fn remove(&mut self, section: &str, key: &str) {
        if let (Some(i), _) = self.find(section, key) {
            self.lines.remove(i);
        }
    }
}

/// Values equal as the ports read them: "1.50" == "1.5", case and spaces ignored.
pub fn same_value(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() < 1e-6,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_keeps_comments() {
        let mut d = IniDoc { lines: vec!["[video]".into(), "fullscreen = 1      ; 0 window".into(), "".into(), "[audio]".into()] };
        d.set("video", "fullscreen", "2");
        assert_eq!(d.lines[1], "fullscreen = 2    ; 0 window");
        d.set("audio", "volume", "50");
        assert_eq!(d.get("audio", "volume").as_deref(), Some("50"));
        d.set("rewind", "enabled", "0");
        assert_eq!(d.to_map()["rewind"]["enabled"], "0");
        d.remove("video", "fullscreen");
        assert_eq!(d.get("video", "fullscreen"), None);
        assert!(same_value("1.50", "1.5"));
    }
}
