//! Every machine's settings: assets/schema.json, written by tools/make_schema.js from tools/schema.js.
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
pub struct Row {
    pub s: String,
    pub k: String,
    pub label: String,
    pub hint: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub def: String,
    pub none: String,
    pub opts: Vec<(String, String)>,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: String,
    pub decimals: usize,
    pub heading: String,
    pub divider: bool,
    /// A key row's controller row, bound when a controller button is pressed instead of a key.
    pub pad: Option<PadRow>,
}
#[derive(Deserialize, Clone, Default)]
pub struct PadRow {
    pub s: String,
    pub k: String,
    #[serde(rename = "type")]
    pub kind: String,
}
#[derive(Deserialize, Clone)]
pub struct Cat {
    pub id: String,
    pub title: String,
    pub scope: String,
    pub rows: Vec<Row>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub pad_names: HashMap<String, String>,
    pub common: Vec<Cat>,
    pub own: Vec<Cat>,
    pub boards: HashMap<String, Vec<Cat>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schema {
    pub families: HashMap<String, Family>,
    pub key_names: HashMap<String, String>,
    pub pad_binds: Vec<(String, String)>,
    pub shortcuts: Vec<(String, String)>,
    pub common: Vec<Cat>,
}
impl Schema {
    pub fn load() -> Schema {
        serde_json::from_str(include_str!("../assets/schema.json")).expect("schema.json")
    }
    pub fn family(&self, f: &str) -> &Family {
        self.families.get(f).unwrap_or_else(|| &self.families["_generic"])
    }
    /// A game's settings as its panel lists them, with its port's own defaults.
    pub fn game_cats(&self, family: &str, board: &str) -> Vec<Cat> {
        let f = self.family(family);
        let mut cats: Vec<Cat> = f.common.iter().cloned().map(|mut c| { c.scope.clear(); c }).collect();
        cats.extend(f.boards.get(board).unwrap_or(&f.own).iter().cloned());
        if family == "typex" { // its runner starts in a smaller window than the others
            for r in cats.iter_mut().flat_map(|c| &mut c.rows).filter(|r| r.s == "video" && r.k == "window_scale") { r.def = "2".into(); }
        }
        cats
    }
    pub fn key_name(&self, v: &str) -> String {
        let one = |v: &str| match v.trim().parse::<i64>().unwrap_or(0) {
            0 => "None".to_string(),
            n => self.key_names.get(&n.to_string()).cloned().unwrap_or_else(|| format!("Key {n}")),
        };
        if !v.contains(',') {
            return one(v);
        }
        let l: Vec<String> = v.split(',').map(one).filter(|k| k != "None").collect();
        if l.is_empty() { "None".into() } else { l.join(" / ") }
    }
    /// A stored value as its control shows it.
    pub fn display(&self, r: &Row, v: &str, names: Option<&HashMap<String, String>>) -> String {
        let find = |o: &[(String, String)]| o.iter().find(|o| o.0 == v).map(|o| o.1.clone()).unwrap_or_else(|| v.to_string());
        match r.kind.as_str() {
            "key" => self.key_name(v),
            "padbind" => match (names, v.strip_prefix("button:")) {
                (Some(n), Some(b)) if n.contains_key(b) => n[b].clone(),
                _ => find(&self.pad_binds),
            },
            "shortcut" => find(&self.shortcuts),
            "range" => match (r.decimals, v.parse::<f64>()) {
                (d, Ok(n)) if d > 0 => format!("{n:.d$}{}", r.unit),
                _ => format!("{v}{}", r.unit),
            },
            _ => find(&r.opts),
        }
    }
}
