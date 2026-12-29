//! PortBox: one library for the ports of every recompiler project, its window drawn with egui (no WebView2).
//!
//! `core.rs` is what it does (scanning, settings layer, starting games, export); this file is the window: its state, the
//! bar along the top, and what a click does. What touches the disk runs in order on one worker thread (`Worker`), which
//! answers with `Msg`s, so the window never waits.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(deprecated)]

mod core;
mod dialogs;
mod gfx;
mod ini;
mod keys;
mod library;
mod machines;
mod meta;
mod origin;
mod pads;
mod schema;
mod search;
mod settings;
mod single;
mod theme;

use crate::core::{AppState, Event as GameEvent, Library};
use dialogs::Ask;
use eframe::egui::*;
use gfx::*;
use ini::IniMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use theme::{alpha, Theme};

pub const BAR: f32 = 56.0;

/// What a click, key or button asks for; done at the end of the frame.
pub enum Act {
    View(String), Play(usize), Fav(usize), Drawer(usize), CloseDrawer, Rescan,
    AddFolder, AddExe, OpenData, OpenPath(String), OpenGame(usize),
    PickImage(usize), Move { id: String, tab: String, name: Option<String> },
    AskRemove(usize), Remove(String, String), AskDelete(usize), Delete { id: String, title: String, dir: String }, AskDeletePicked, DeletePicked(Vec<(String, String)>), AskRemovePicked, RemovePicked(HashSet<String>), RemovePath(String), RemovePc(String), Restore(String),
    SaveTabs, Theme(String), PlayOpacity(u8), Export, AskImport, Import, AskClear, Clear, SavePc(usize), Detect(String),
    PickOne, AskClose(usize), CloseGame(String, String), OpenLog(String), AskBack(String), GoBack(String),
    /// Undo: put these settings back where nothing has been set since; put games' details back.
    PutKeys(IniMap), PutInfo(crate::core::Before),
    /// Picking games to edit together: start with one, or add or take one away; edit them (or one, from its panel).
    /// ApplyEdit(true) gives ports the details PortBox knows by itself again.
    Pick(usize), PickStart, PickAll, PickEnd, EditPicked, EditOne(usize), ApplyEdit(bool),
}

/// What the worker and running games answer.
pub enum Msg {
    Library(Library), Unreadable(String), Offer(String, bool, &'static str, Act), Say(String, bool), Settings(IniMap, String), Global(IniMap), Show(Vec<String>), Detected(String, String), Game(GameEvent),
}
type Job = Box<dyn FnOnce(&Desk) + Send>;
/// What a job works with.
pub struct Desk { pub state: Arc<AppState>, out: mpsc::Sender<Msg>, ctx: Context, window: isize }
impl Desk {
    fn send(&self, m: Msg) { let _ = self.out.send(m); self.ctx.request_repaint(); }
    fn say(&self, s: impl Into<String>) { self.send(Msg::Say(s.into(), false)) }
    /// Reads the library anew; false when portbox.json cannot be read.
    fn scan(&self) -> bool {
        self.ok(crate::core::daily_copy(&self.state, &crate::core::today()));
        match crate::core::library(&self.state) {
            Ok(l) => { self.send(Msg::Library(l)); true }
            Err(e) => { self.send(Msg::Unreadable(e)); false }
        }
    }
    /// Sends global.ini as it is now, edits by hand included.
    fn global(&self) -> Result<(), String> { crate::core::read_global(&self.state).map(|g| self.send(Msg::Global(g))) }
    /// Says what went wrong, if anything did.
    fn ok<T>(&self, r: Result<T, String>) -> Option<T> { r.map_err(|e| self.send(Msg::Say(e, true))).ok() }
}
struct Worker { tx: Option<mpsc::Sender<Job>>, thread: Option<std::thread::JoinHandle<()>> }

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct LibPrefs { #[serde(rename = "groupBy")] pub group: String, #[serde(rename = "sortBy")] pub sort: String, #[serde(rename = "favOnly")] pub fav: bool, pub unplayed: bool }
impl Default for LibPrefs { fn default() -> Self { LibPrefs { group: "genre".into(), sort: "title".into(), fav: false, unplayed: false } } }

/// data\ui-prefs.json: the view choices, in the shape the WebView2 PortBox kept and exports them.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Prefs {
    tile: f64,
    lib: BTreeMap<String, LibPrefs>,
    settings_tab: String,
    nav_collapsed: bool,
    #[serde(flatten)]
    rest: BTreeMap<String, serde_json::Value>,
}
impl Default for Prefs { fn default() -> Self { Prefs { tile: 280.0, lib: BTreeMap::new(), settings_tab: "all".into(), nav_collapsed: false, rest: BTreeMap::new() } } }

/// Waiting for a key or a controller button: which row it is for.
pub struct Capture {
    pub label: String, pub s: String, pub k: String, pub none: String,
    /// The row's type: "key", "padbind", "padnum" or "shortcut".
    pub kind: String,
    /// A key row's controller row, with its section as stored.
    pub pad: Option<schema::PadRow>,
    pub drawer: bool,
    /// The buttons held when it opened, by pad: they count once let go and pressed again.
    pub held: Option<BTreeMap<u32, u32>>,
    pub note: String,
}
struct Confirm { title: String, text: String, yes: &'static str, act: Act }
struct Toast { text: String, err: bool, until: f64, act: Option<(&'static str, Act)> }
/// The form for one or several games: a field is changed only where it was touched. Fields as in `core::Edit`.
pub struct Bulk { ids: HashSet<String>, v: [String; 6], first: [String; 6], hint: [String; 6], show: [bool; 6], head: String, sub: &'static str, reset: bool }

pub struct App {
    pub t: Theme,
    pub state: Arc<AppState>,
    pub lib: Library,
    pub global: IniMap,
    /// The global settings as last read from or sent to global.ini, and how many changes are on their way there.
    global_saved: IniMap,
    global_waiting: Arc<std::sync::atomic::AtomicUsize>,
    ready: bool,
    /// Why there is no library to show: portbox.json cannot be read.
    pub problem: Option<String>,
    worker: Worker,
    rx: mpsc::Receiver<Msg>,
    pub schema: std::rc::Rc<schema::Schema>,
    pub pics: Pics,
    pub acts: Vec<Act>,
    pub view: String,
    pub prefs: BTreeMap<String, LibPrefs>,
    rest: BTreeMap<String, serde_json::Value>,
    saved_prefs: String,
    saved_folded: HashSet<String>,
    pub search: String,
    /// What each game can be found by, in the library's order.
    pub hay: Vec<search::Hay>,
    /// The games picked to be edited together, while picking.
    pub picked: Option<HashSet<String>>,
    pub bulk: Option<Bulk>,
    pub tile: f32,
    pub focus: Option<usize>,
    pub reveal: bool,
    pub to_top: bool,
    /// The tiles as last laid out, for moving between them.
    pub tiles: Vec<(usize, Rect)>,
    pub starting: Option<(String, f64)>,
    pub tab_drag: Option<(String, f32)>,
    pub set_tab: String,
    /// The Settings tab last brought into view.
    pub shown_tab: String,
    pub nav_shut: bool,
    pub folded: HashSet<String>,
    pub jump: Option<String>,
    pub cards: Vec<(String, f32)>,
    pub card_now: String,
    pub drawer: Option<usize>,
    pub drawer_open: bool,
    pub drawer_top: bool,
    pub drawer_cfg: IniMap,
    /// The settings chosen for the open game over the global ones, and its port's defaults.
    pub drawer_own: IniMap,
    pub drawer_def: IniMap,
    pub drawer_cat: String,
    pub form: [String; 5],
    pub new_tab: Option<String>,
    pub capture: Option<Capture>,
    confirm: Option<Confirm>,
    toast: Option<Toast>,
    pads: Arc<pads::Shared>,
    pad_held: BTreeMap<&'static str, f64>,
    pad_mute: bool,
}

fn main() -> eframe::Result {
    if !single::first() { return Ok(()) }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_title("PortBox").with_inner_size([1440.0, 900.0]).with_min_inner_size([960.0, 600.0])
            .with_decorations(false).with_drag_and_drop(true).with_icon(icon),
        centered: true,
        ..Default::default()
    };
    let state = Arc::new(std::sync::OnceLock::new());
    let kept = state.clone();
    let r = eframe::run_native("PortBox", opts, Box::new(move |cc| { let app = App::new(cc); let _ = kept.set(app.state.clone()); Ok(Box::new(app)) }));
    // Closed while a game runs: without a window, stay until it has quit, to put its settings back and count its play time.
    single::leave();
    if let Some(s) = state.get() { crate::core::wait_for_games(s); }
    r
}

impl App {
    fn new(cc: &eframe::CreationContext) -> App {
        let ctx = &cc.egui_ctx;
        let window = handle(cc);
        single::listen(move || front(window));
        fonts(ctx);
        ctx.options_mut(|o| { o.theme_preference = ThemePreference::Dark; o.zoom_with_keyboard = false; });
        let (out, rx) = mpsc::channel();
        let state = {
            let (out, ctx) = (out.clone(), ctx.clone());
            crate::core::open(move |e| {
                // The game is over: back to PortBox.
                if matches!(e, GameEvent::Exited { .. }) && !single::left() {
                    front(window);
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                let _ = out.send(Msg::Game(e));
                ctx.request_repaint();
            })
        };
        let (tx, jobs) = mpsc::channel::<Job>();
        let desk = Desk { state: state.clone(), out, ctx: ctx.clone(), window };
        let thread = std::thread::spawn(move || for job in jobs { job(&desk) });
        let wake = { let c = ctx.clone(); move || c.request_repaint() };
        keys::install(wake.clone());
        let theme = state.config().map_or(theme::PORTBOX, |c| theme::by_name(&c.theme)); // shown at once, before the library is read
        let a = App {
            t: theme, state, lib: Library::default(), global: IniMap::new(), global_saved: IniMap::new(), global_waiting: Default::default(), ready: false, problem: None, worker: Worker { tx: Some(tx), thread: Some(thread) }, rx,
            schema: schema::Schema::load().into(), pics: Pics::new(ctx), acts: vec![], view: String::new(), prefs: BTreeMap::new(), rest: BTreeMap::new(),
            saved_prefs: String::new(), saved_folded: HashSet::new(), search: String::new(), hay: vec![], picked: None, bulk: None, tile: 280.0, focus: None, reveal: false, to_top: false,
            tiles: vec![], starting: None, tab_drag: None, set_tab: "all".into(), shown_tab: String::new(), nav_shut: false, folded: HashSet::new(), jump: None, cards: vec![],
            card_now: String::new(), drawer: None, drawer_open: false, drawer_top: false, drawer_cfg: IniMap::new(), drawer_own: IniMap::new(), drawer_def: IniMap::new(), drawer_cat: "display".into(),
            form: Default::default(), new_tab: None, capture: None, confirm: None, toast: None, pads: pads::start(wake), pad_held: BTreeMap::new(), pad_mute: true,
        };
        a.style(ctx);
        a.job(|d| {
            let adopted = crate::core::prepare(&d.state);
            d.send(Msg::Settings(d.state.global(), crate::core::load_prefs(&d.state)));
            d.scan();
            if adopted { d.say("First start: PortBox's library, settings and title screens were copied here."); }
        });
        a
    }
    /// Runs `f` on the worker thread, after what was asked for before it.
    pub fn job(&self, f: impl FnOnce(&Desk) + Send + 'static) {
        if let Some(tx) = &self.worker.tx { let _ = tx.send(Box::new(f)); }
    }
    /// Saves what changed in Settings since the last time, then takes over what else global.ini holds.
    pub fn save_global(&mut self) {
        let new = self.global.clone();
        let old = std::mem::replace(&mut self.global_saved, new.clone());
        let waiting = self.global_waiting.clone();
        waiting.fetch_add(1, Ordering::Relaxed);
        self.job(move |d| {
            let r = crate::core::change_global(&d.state, &old, &new).and_then(|_| crate::core::read_global(&d.state));
            waiting.fetch_sub(1, Ordering::Relaxed);
            match r { Ok(g) => d.send(Msg::Global(g)), Err(e) => d.send(Msg::Say(format!("Could not save Settings: {e}"), true)) }
        });
    }
    fn prefs_json(&self) -> String {
        let p = Prefs { tile: self.tile as f64, lib: self.prefs.clone(), settings_tab: self.set_tab.clone(), nav_collapsed: self.nav_shut, rest: self.rest.clone() };
        serde_json::to_string(&p).unwrap_or_default()
    }
    /// Keeps the view choices and folded cards once they have changed.
    fn save_choices(&mut self) {
        if !self.ready { return }
        let p = self.prefs_json();
        if p != self.saved_prefs {
            self.saved_prefs = p.clone();
            self.job(move |d| crate::core::save_prefs(&d.state, &p));
        }
        if self.folded != self.saved_folded {
            self.saved_folded = self.folded.clone();
            let mut l: Vec<String> = self.folded.iter().cloned().collect();
            l.sort();
            self.job(move |d| { d.ok(crate::core::set_folded(&d.state, l)); });
        }
    }
    pub fn style(&self, ctx: &Context) {
        let t = self.t;
        ctx.all_styles_mut(|s| {
            s.interaction.selectable_labels = false;
            s.always_scroll_the_only_direction = true;
            s.interaction.tooltip_delay = 0.6;
            s.spacing.item_spacing = Vec2::ZERO;
            s.spacing.scroll = style::ScrollStyle { bar_width: 7.0, ..style::ScrollStyle::solid() };
            s.spacing.scroll.bar_inner_margin = 2.0;
            s.spacing.scroll.bar_outer_margin = 1.0;
            s.visuals = Visuals::dark();
            let v = &mut s.visuals;
            v.panel_fill = t.bg;
            v.window_fill = t.raise1;
            v.window_stroke = Stroke::new(1.0, t.raise3b);
            v.extreme_bg_color = Color32::TRANSPARENT;
            v.override_text_color = Some(t.text);
            v.selection.bg_fill = alpha(t.accent, 0.45);
            v.text_cursor.stroke = Stroke::new(1.5, t.accent);
            for (w, c) in [(&mut v.widgets.inactive, t.raise3), (&mut v.widgets.hovered, t.raise4), (&mut v.widgets.active, t.raise4)] {
                w.bg_fill = c;
                w.fg_stroke.color = c;
            }
        });
    }
    pub fn lp(&self) -> LibPrefs {
        let mut l = self.prefs.get(&self.view).cloned().unwrap_or_default();
        // Grouping by series is no more; it was used for the original platform.
        if l.group == "series" { l.group = "machine".into() }
        // Sorting by original platform (CPS-1 / CPS-2 / CPS-3) is offered for the Capcom machines only.
        if self.view != "cps" && l.sort == "machine" { l.sort = "title".into() }
        l
    }
    pub fn say(&mut self, ctx: &Context, text: impl Into<String>, err: bool) {
        self.toast = Some(Toast { text: text.into(), err, until: ctx.input(|i| i.time) + if err { 5.5 } else { 3.0 }, act: None });
    }
    /// A message with a button, shown long enough to reach it.
    pub fn offer(&mut self, ctx: &Context, text: impl Into<String>, err: bool, label: &'static str, act: Act) {
        self.toast = Some(Toast { text: text.into(), err, until: ctx.input(|i| i.time) + 10.0, act: Some((label, act)) });
    }
    pub fn ready(&self) -> bool { self.ready }
    /// Something lies over the library.
    pub fn modal(&self) -> bool { self.drawer_open || self.capture.is_some() || self.confirm.is_some() || self.bulk.is_some() }
    pub fn shown(&self) -> Vec<String> { self.lib.machines.iter().filter(|m| !m.hidden).map(|m| m.id.clone()).collect() }

    fn message(&mut self, ctx: &Context, m: Msg) {
        match m {
            Msg::Say(s, err) => self.say(ctx, s, err),
            Msg::Offer(s, err, label, act) => self.offer(ctx, s, err, label, act),
            Msg::Settings(global, prefs) => {
                self.global_saved = global.clone();
                self.global = global;
                let p: Prefs = serde_json::from_str(&prefs).unwrap_or_default();
                self.tile = (p.tile as f32).clamp(200.0, 420.0);
                (self.prefs, self.set_tab, self.nav_shut, self.rest) = (p.lib, p.settings_tab, p.nav_collapsed, p.rest);
                self.saved_prefs = self.prefs_json();
                self.ready = false; // the library that follows is taken whole
                self.view.clear();
            }
            // Not while a change made since then is still to be saved: what follows that one holds both.
            Msg::Global(g) => if self.global_waiting.load(Ordering::Relaxed) == 0 { self.global_saved = g.clone(); self.global = g; },
            Msg::Unreadable(e) => {
                // A library already on screen stays; only which games run is brought up to date.
                let running = self.state.running.lock().unwrap().clone();
                for g in &mut self.lib.games { g.running = running.contains(&g.id) }
                self.pads.released.store(!running.is_empty(), Ordering::Relaxed);
                if self.ready { self.say(ctx, e.clone(), true) }
                self.problem = Some(e);
            }
            Msg::Library(lib) => {
                self.problem = None;
                if let Some(w) = lib.warning.clone().filter(|_| self.lib.warning.is_none()) { self.say(ctx, format!("{w} Favorites and play times are not shown."), true) }
                let id = |i: Option<usize>| i.and_then(|i| self.lib.games.get(i)).map(|g| g.id.clone());
                let (focus, drawer) = (id(self.focus), id(self.drawer));
                let find = |id: Option<String>| id.and_then(|id| lib.games.iter().position(|g| g.id == id));
                (self.focus, self.drawer) = (find(focus), find(drawer));
                self.drawer_open &= self.drawer.is_some();
                self.tiles.clear();
                self.lib = lib;
                self.hay = self.lib.games.iter().map(|g| search::Hay::new([&g.title, &g.full_title, &g.developer, &g.genre, &g.year, &g.set, &g.platform, &g.board_name, &g.family_name].map(|s| s.as_str()))).collect();
                if let Some(p) = &mut self.picked { p.retain(|id| self.lib.games.iter().any(|g| g.id == *id)) }
                if !self.ready {
                    self.ready = true;
                    self.t = theme::by_name(&self.lib.theme);
                    self.style(ctx);
                    self.folded = self.lib.folded_sections.iter().cloned().collect();
                    self.saved_folded = self.folded.clone();
                }
                self.pads.released.store(self.lib.games.iter().any(|g| g.running), Ordering::Relaxed);
                let shown = self.shown();
                if self.view != "settings" && !shown.contains(&self.view) {
                    // PortBox opens on its first tab.
                    self.view = shown.first().cloned().unwrap_or(if self.lib.machines.is_empty() { String::new() } else { "settings".into() });
                    self.to_top = true;
                }
            }
            Msg::Show(tabs) => if self.view != "settings" && !tabs.is_empty() && !tabs.contains(&self.view) { self.acts.push(Act::View(tabs[0].clone())) },
            Msg::Detected(id, machine) => if self.drawer.is_some_and(|i| self.lib.games[i].id == id) { self.form[2] = machine },
            Msg::Game(GameEvent::Failed(e)) => self.say(ctx, e, true),
            Msg::Game(GameEvent::Started) => self.job(|d| { d.scan(); }),
            Msg::Game(GameEvent::Exited { id, code }) => {
                if code != 0 {
                    let g = self.lib.games.iter().find(|g| g.id == id);
                    let port = g.is_some_and(|g| g.family != "pc");
                    let s = format!("{} quit with code {code}.", g.map_or(id.as_str(), |g| &g.title));
                    if port { self.offer(ctx, s, true, "Open log", Act::OpenLog(id)) } else { self.say(ctx, s, true) }
                }
                self.job(|d| { d.scan(); });
            }
        }
    }

    fn act(&mut self, ctx: &Context, frame: &eframe::Frame, a: Act) {
        // A file dialog, whose answer goes to the worker.
        let ask = |q: Ask, then: Box<dyn FnOnce(&Desk, PathBuf) + Send>| {
            let tx = self.worker.tx.clone();
            dialogs::ask(frame, q, move |p| if let (Some(p), Some(tx)) = (p, tx) { let _ = tx.send(Box::new(move |d: &Desk| then(d, p))); });
        };
        match a {
            Act::View(v) => {
                if v != "settings" { self.search.clear(); }
                (self.view, self.focus, self.to_top, self.drawer_open) = (v, None, true, false);
                self.picked = None;
            }
            Act::Play(i) => {
                let (id, title, running) = { let g = &self.lib.games[i]; (g.id.clone(), g.title.clone(), g.running) };
                if running { return self.say(ctx, format!("{title} is already running."), false) }
                if self.starting.as_ref().is_some_and(|s| s.0 == id && s.1 > ctx.input(|i| i.time)) { return }
                self.starting = Some((id.clone(), ctx.input(|i| i.time) + 1.5));
                self.pads.released.store(true, Ordering::Relaxed); // the pads are the game's now
                self.job(move |d| {
                    match crate::core::launch(&d.state, id) { Ok(()) => d.say(format!("Starting {title}…")), Err(e) => { d.send(Msg::Say(e, true)); d.scan(); } }
                });
            }
            Act::Fav(i) => {
                let g = &mut self.lib.games[i];
                g.stats.favorite = !g.stats.favorite;
                let id = g.id.clone();
                self.job(move |d| if d.ok(crate::core::toggle_favorite(&d.state, id)).is_none() { d.scan(); });
            }
            Act::Drawer(i) => {
                let g = self.lib.games[i].clone();
                self.drawer_cfg = match crate::core::get_game_settings(&self.state, g.id.clone()) { Ok(c) => c, Err(e) => { self.say(ctx, e, true); IniMap::new() } };
                self.drawer_own = crate::core::get_own_settings(&self.state, &g.id);
                self.drawer_def = crate::core::port_defaults(&g.family, &g.board);
                self.fill_form(&g);
                (self.drawer, self.drawer_open, self.drawer_top, self.new_tab) = (Some(i), true, true, None);
                ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
            }
            Act::CloseDrawer => self.drawer_open = false,
            Act::Rescan => self.job(|d| { let read = d.global(); if d.scan() { let n = d.state.games.lock().unwrap().len(); d.say(format!("{n} games found.")); } d.ok(read); }),
            Act::AddFolder => ask(Ask::Folder { title: "Choose a game folder, or a folder of ports".into() }, Box::new(|d, p| add(d, vec![p]))),
            Act::AddExe => ask(Ask::File { title: "Choose a game's program".into(), kind: "Programs", exts: &["exe"] }, Box::new(|d, p| add(d, vec![p]))),
            Act::OpenData => self.job(|d| { d.ok(crate::core::open_folder(&d.state, None, None)); }),
            Act::OpenPath(p) => self.job(move |d| { d.ok(crate::core::open_folder(&d.state, None, Some(p))); }),
            Act::OpenGame(i) => { let id = self.lib.games[i].id.clone(); self.job(move |d| { d.ok(crate::core::open_folder(&d.state, Some(id), None)); }) }
            Act::PickImage(i) => {
                let g = &self.lib.games[i];
                let id = g.id.clone();
                ask(Ask::File { title: format!("Title screen for {}", g.title), kind: "Pictures", exts: &crate::core::IMAGE_EXTS }, Box::new(move |d, p| {
                    if d.ok(crate::core::set_title_image(&d.state, &id, &p)).is_some() { d.scan(); d.say("Title screen changed."); }
                }));
            }
            Act::Move { id, tab, name } => self.job(move |d| {
                if d.ok(crate::core::set_platform(&d.state, id.clone(), tab, name)).is_some() {
                    d.scan();
                    if let Ok(g) = d.state.game(&id) { d.say(format!("{} is now in {}.", g.title, g.tab_name)); }
                }
            }),
            Act::AskRemove(i) => {
                let g = &self.lib.games[i];
                let place = if g.family == "pc" { "Its program and files stay where they are." } else if g.added { "Its folder stays where it is." }
                    else { "Its folder stays; Settings › Ports & Games can bring it back." };
                self.confirm = Some(Confirm { title: format!("Remove {} from PortBox?", g.title), text: format!("{place} Nothing is deleted."), yes: "Remove",
                    act: Act::Remove(g.id.clone(), g.title.clone()) });
            }
            Act::Remove(id, title) => {
                self.drawer_open = false;
                self.job(move |d| if d.ok(crate::core::remove_game(&d.state, id)).is_some() { d.scan(); d.say(format!("Removed {title} from PortBox. Nothing was deleted.")); });
            }
            Act::AskDelete(i) => {
                let g = &self.lib.games[i];
                self.confirm = Some(Confirm { title: format!("Delete {}'s files?", g.title),
                    text: format!("This whole folder goes to the Recycle Bin, with any saves, save states and settings in it: {}", g.dir), yes: "Delete files",
                    act: Act::Delete { id: g.id.clone(), title: g.title.clone(), dir: g.dir.clone() } });
            }
            Act::Delete { id, title, dir } => {
                self.drawer_open = false;
                self.job(move |d| {
                    let done = d.ok(crate::core::delete_port(&d.state, &id, &dir, |p| crate::core::recycle(p, d.window))).is_some();
                    d.scan();
                    if done { d.say(format!("Deleted {title}. Its folder is no longer on the disk.")); }
                });
            }
            Act::AskDeletePicked => {
                let Some(p) = &self.picked else { return };
                let all: Vec<usize> = (0..self.lib.games.len()).filter(|i| p.contains(&self.lib.games[*i].id)).collect();
                // Only ports, as in a game's panel, and none that runs.
                let gs: Vec<usize> = all.iter().copied().filter(|i| { let g = &self.lib.games[*i]; g.family != "pc" && !g.running }).collect();
                let stay = all.len() - gs.len();
                match gs[..] {
                    [] => self.say(ctx, "Only ports that are not running can be deleted. Nothing was deleted.", true),
                    [i] if stay == 0 => self.acts.push(Act::AskDelete(i)),
                    _ => {
                        const NAMED: usize = 10;
                        let mut names: Vec<&str> = gs.iter().take(NAMED).map(|i| self.lib.games[*i].title.as_str()).collect();
                        let more = format!("and {} more", gs.len().saturating_sub(NAMED));
                        if gs.len() > NAMED { names.push(&more) }
                        let but = if stay == 0 { String::new() } else { format!("\n\nNot deleted: {stay} picked that {} a PC game or running.", if stay == 1 { "is" } else { "are" }) };
                        self.confirm = Some(Confirm { title: format!("Delete the files of {} port{}?", gs.len(), if gs.len() == 1 { "" } else { "s" }),
                            text: format!("Their whole folders go to the Recycle Bin, with any saves, save states and settings in them:\n{}{but}", names.join("\n")), yes: "Delete files",
                            act: Act::DeletePicked(gs.iter().map(|i| { let g = &self.lib.games[*i]; (g.id.clone(), g.dir.clone()) }).collect()) });
                    }
                }
            }
            Act::DeletePicked(ports) => {
                self.picked = None;
                self.job(move |d| {
                    let (gone, kept) = crate::core::delete_ports(&d.state, &ports, |p| crate::core::recycle(p, d.window));
                    d.scan();
                    let n = |n: usize| format!("{n} port{}", if n == 1 { "" } else { "s" });
                    match &kept[..] {
                        [] => d.say(format!("Deleted {}. Their folders are no longer on the disk.", n(gone))),
                        [why] => d.send(Msg::Say(format!("Deleted {}. {why}", n(gone)), true)),
                        [why, ..] => d.send(Msg::Say(format!("Deleted {}; {} stayed. The first: {why}", n(gone), n(kept.len())), true)),
                    }
                });
            }
            Act::AskRemovePicked => {
                let Some(p) = &self.picked else { return };
                let gs: Vec<usize> = (0..self.lib.games.len()).filter(|i| p.contains(&self.lib.games[*i].id)).collect();
                match gs[..] {
                    [] => {}
                    // One game is asked about by its name, as its panel does.
                    [i] => self.acts.push(Act::AskRemove(i)),
                    _ => {
                        let found = gs.iter().any(|i| { let g = &self.lib.games[*i]; g.family != "pc" && !g.added });
                        let back = if found { " Settings › Ports & Games can bring back those found in a ports folder." } else { "" };
                        self.confirm = Some(Confirm { title: format!("Remove {} games from PortBox?", gs.len()),
                            text: format!("Their folders, programs and files stay where they are.{back} Nothing is deleted."), yes: "Remove", act: Act::RemovePicked(p.clone()) });
                    }
                }
            }
            Act::RemovePicked(ids) => {
                self.picked = None;
                self.job(move |d| if let Some((gone, stayed)) = d.ok(crate::core::remove_games(&d.state, &ids)) {
                    d.scan();
                    let n = |n: usize| format!("{n} game{}", if n == 1 { "" } else { "s" });
                    let kept = if stayed == 0 { String::new() } else { format!(" {} still running stayed.", n(stayed)) };
                    d.say(format!("Removed {} from PortBox. Nothing was deleted.{kept}", n(gone)));
                });
            }
            Act::RemovePath(p) => self.job(move |d| if d.ok(crate::core::remove_path(&d.state, p)).is_some() { d.scan(); d.say("Removed from PortBox. Nothing was deleted."); }),
            Act::RemovePc(id) => self.job(move |d| if d.ok(crate::core::remove_pc_game(&d.state, id)).is_some() { d.scan(); d.say("Removed from PortBox. Nothing was deleted."); }),
            Act::Restore(dir) => self.job(move |d| if d.ok(crate::core::restore_game(&d.state, dir)).is_some() { d.scan(); d.say("Back in PortBox."); }),
            Act::SaveTabs => {
                let order = self.lib.machines.iter().map(|m| m.id.clone()).collect();
                let hidden = self.lib.machines.iter().filter(|m| m.hidden).map(|m| m.id.clone()).collect();
                self.job(move |d| if d.ok(crate::core::set_tabs(&d.state, order, hidden)).is_none() { d.scan(); });
            }
            Act::PlayOpacity(v) => {
                self.lib.play_button_opacity = v;
                self.job(move |d| { d.ok(crate::core::set_play_button_opacity(&d.state, v)); });
            }
            Act::Theme(n) => {
                self.t = theme::by_name(&n);
                self.style(ctx);
                self.job(move |d| { d.ok(crate::core::set_theme(&d.state, n)); });
            }
            Act::Export => {
                let prefs = self.prefs_json();
                let name = format!("PortBox-data-{}.zip", crate::core::today());
                ask(Ask::Save { title: "Export PortBox's data".into(), name, kind: "PortBox data", exts: &["zip"] }, Box::new(move |d, p| {
                    match crate::core::export_data(&d.state, &prefs, &p) { Ok(s) => d.say(format!("Exported to {s}.")), Err(e) => d.send(Msg::Say(format!("Export failed: {e}"), true)) }
                }));
            }
            Act::AskImport => self.confirm = Some(Confirm { title: "Import PortBox's data from an export?".into(),
                text: "It replaces the ports folders, games, category order, theme, favorites, play times, Settings and the title screens in data\\titlescreens\\. What is there now is kept in data\\backups\\ first.".into(),
                yes: "Choose the export…", act: Act::Import }),
            Act::Import => ask(Ask::File { title: "Import PortBox's data".into(), kind: "PortBox data", exts: &["zip"] }, Box::new(|d, p| {
                match crate::core::import_data(&d.state, &p) {
                    Ok(backup) => {
                        d.send(Msg::Settings(d.state.global(), crate::core::load_prefs(&d.state)));
                        d.scan();
                        d.say(format!("Imported. The data it replaced is in {}.", backup.display()));
                    }
                    Err(e) => d.send(Msg::Say(format!("Import failed: {e}"), true)),
                }
            })),
            Act::AskClear => self.confirm = Some(Confirm { title: "Clear every global setting, in every category?".into(), text: "Each game then uses its own settings again.".into(),
                yes: "Clear them", act: Act::Clear }),
            Act::Clear => {
                let old = std::mem::take(&mut self.global);
                self.save_global();
                self.offer(ctx, "Every game uses its own settings now.", false, "Undo", Act::PutKeys(old));
            }
            Act::PutKeys(old) => {
                for (s, keys) in old {
                    for (k, v) in keys { self.global.entry(s.clone()).or_default().entry(k).or_insert(v); }
                }
                self.save_global();
                self.say(ctx, "The settings are back.", false);
            }
            Act::PickOne => {
                // Among the games shown: those never played, if there are any.
                let shown: Vec<usize> = self.tiles.iter().map(|t| t.0).filter(|g| self.tiles.len() == 1 || Some(*g) != self.focus).collect();
                let new: Vec<usize> = shown.iter().copied().filter(|g| self.lib.games[*g].stats.play_count == 0).collect();
                let from = if new.is_empty() { &shown } else { &new };
                if from.is_empty() { return self.say(ctx, "There is no game here to choose from.", false) }
                let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() / 100) as usize;
                let g = from[n % from.len()];
                (self.focus, self.reveal) = (Some(g), true);
                self.acts.push(Act::Drawer(g));
            }
            Act::AskClose(i) => {
                let g = &self.lib.games[i];
                self.confirm = Some(Confirm { title: format!("Close {}?", g.title), text: "It is asked to quit first, and ended if it has not after five seconds. Progress that is not saved is lost.".into(), yes: "Close game",
                    act: Act::CloseGame(g.id.clone(), g.title.clone()) });
            }
            Act::CloseGame(id, title) => {
                self.say(ctx, format!("Closing {title}…"), false);
                // Not on the worker: it may take seconds, and what follows the end of the game is the worker's.
                let state = self.state.clone();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    if let Err(e) = crate::core::close_game(&state, &id, std::time::Duration::from_secs(5)) { (state.notify)(GameEvent::Failed(e)); ctx.request_repaint(); }
                });
            }
            Act::OpenLog(id) => self.job(move |d| { d.ok(crate::core::open_log(&d.state, &id)); }),
            Act::AskBack(day) => self.confirm = Some(Confirm { title: format!("Go back to {day}?"),
                text: "The library, favorites, play times, Settings and view choices become what they were when PortBox was first opened that day. Title screens stay. What is there now is kept in data\\backups\\ first.".into(),
                yes: "Go back", act: Act::GoBack(day) }),
            Act::GoBack(day) => self.job(move |d| if let Some(kept) = d.ok(crate::core::restore_daily(&d.state, &day)) {
                d.send(Msg::Settings(d.state.global(), crate::core::load_prefs(&d.state)));
                d.scan();
                d.say(format!("Back to {day}. What it replaced is in {}.", kept.display()));
            }),
            Act::Pick(i) => {
                let id = self.lib.games[i].id.clone();
                let p = self.picked.get_or_insert_default();
                if !p.remove(&id) { p.insert(id); }
                self.drawer_open = false;
            }
            Act::PickAll => {
                let all = self.tiles.iter().map(|t| self.lib.games[t.0].id.clone());
                self.picked.get_or_insert_default().extend(all);
            }
            Act::PickStart => { self.picked = Some(HashSet::new()); self.drawer_open = false; }
            Act::PickEnd => self.picked = None,
            Act::EditPicked => if let Some(p) = self.picked.clone() { self.open_edit(ctx, p) },
            Act::EditOne(i) => self.open_edit(ctx, HashSet::from([self.lib.games[i].id.clone()])),
            Act::ApplyEdit(reset) => {
                let Some(b) = self.bulk.take() else { return };
                let e: crate::core::Edit = std::array::from_fn(|i| { let v = b.v[i].trim().to_string(); if reset { Some(String::new()) } else { (v != b.first[i].trim()).then_some(v) } });
                // Category is the tab the games are in; its row comes last in the arrays.
                let tab = (!reset && b.v[5].trim() != b.first[5].trim()).then(|| b.v[5].trim().to_string());
                if tab.is_none() && e.iter().all(|x| x.is_none()) { return self.say(ctx, "Nothing was changed.", false) }
                self.picked = None;
                // Only ports have details of their own to go back to.
                let ids: HashSet<String> = if reset { b.ids.into_iter().filter(|i| !i.starts_with("pc/")).collect() } else { b.ids };
                self.job(move |d| if let Some(old) = d.ok(crate::core::edit_info(&d.state, &ids, &e, tab.as_deref())) {
                    d.scan();
                    let n = |n: usize| format!("{n} game{}", if n == 1 { "" } else { "s" });
                    let done = if old.moves.is_empty() { format!("Changed {}.", n(old.len())) } else { format!("Moved {} to {}.", n(old.moves.len()), old.moved_to) };
                    d.send(Msg::Offer(done, false, "Undo", Act::PutInfo(old)));
                });
            }
            Act::PutInfo(old) => self.job(move |d| if d.ok(crate::core::put_info(&d.state, old)).is_some() { d.scan(); d.say("The games are as they were."); }),
            Act::SavePc(i) => {
                let id = self.lib.games[i].id.clone();
                let [title, year, developer, genre, args] = self.form.clone().map(|s| s.trim().to_string());
                let info = crate::core::PcGame { exe: String::new(), args, title, year, developer, genre };
                self.job(move |d| if d.ok(crate::core::set_pc_game(&d.state, id, info)).is_some() { d.scan(); d.say("Saved."); });
            }
            Act::Detect(id) => self.job(move |d| match d.ok(crate::core::detect_origin(&d.state, id.clone())) {
                Some(Some(o)) => { d.say(format!("{}, from {}. Save to keep it.", o.machine, o.from)); d.send(Msg::Detected(id, o.machine)); }
                Some(None) => d.say("Nothing beside the program tells its original platform."),
                None => {}
            }),
        }
    }
    /// Open the form for these games, filled with what they have in common.
    fn open_edit(&mut self, ctx: &Context, ids: HashSet<String>) {
        let gs: Vec<&crate::core::Game> = self.lib.games.iter().filter(|g| ids.contains(&g.id)).collect();
        let ports = gs.iter().filter(|g| g.family != "pc").count();
        let (one, all_ports) = (gs.len() == 1, ports == gs.len());
        if gs.is_empty() { return }
        // A PC game's platform is kept as its developer; it has no other.
        let of = |g: &crate::core::Game| { let k = |s: &str| library::known(s).to_string(); let pc = g.family == "pc";
            [g.title.clone(), g.year.clone(), if pc { k(&g.developer) } else { g.platform.clone() }, k(&g.developer), k(&g.genre), g.tab_name.clone()] };
        let (mut first, mut hint): ([String; 6], [String; 6]) = Default::default();
        for i in 0..6 {
            let mut vals = gs.iter().filter(|g| i != 3 || g.family != "pc").map(|g| of(g)[i].clone());
            let Some(v) = vals.next() else { continue };
            if vals.all(|x| x == v) { first[i] = v; if one && all_ports { hint[i] = if i == 5 { gs[0].family_name.clone() } else { gs[0].own.fields()[i].clone() }; } } else { hint[i] = "Differs from game to game".into(); }
        }
        let head = if one { format!("Edit {}", gs[0].title) } else { format!("Edit {} games", gs.len()) };
        let sub = if one && all_ports { "An empty field takes PortBox's own value. Choose a Category, or type a new one." } else if one { "Choose a Category, or type a new one." } else { "Only what you change is changed. Choose a Category, or type a new one." };
        let reset = gs.iter().any(|g| g.edited);
        self.bulk = Some(Bulk { ids, v: first.clone(), first, hint, show: [one, true, true, ports > 0, true, true], head, sub, reset });
        ctx.memory_mut(|m| m.request_focus(Id::new(("bulk", if one { 0usize } else { 1 }))));
    }
    fn fill_form(&mut self, g: &crate::core::Game) {
        let k = |s: &str| library::known(s).to_string();
        self.form = [g.title.clone(), g.year.clone(), k(&g.developer), k(&g.genre), g.args.clone()];
    }

    // ------------------------------------------------------------------------------------------ keyboard and controller
    /// The next tile in a direction: the nearest one ahead, a step aside counting three times.
    fn move_focus(&mut self, dx: f32, dy: f32) {
        if self.tiles.is_empty() { return }
        let Some(cur) = self.focus.and_then(|f| self.tiles.iter().find(|t| t.0 == f)).map(|t| t.1.center()) else {
            self.focus = Some(self.tiles[0].0);
            self.reveal = true;
            return;
        };
        let score = |r: &Rect| {
            let d = r.center() - cur;
            let (along, across) = if dx != 0.0 { (d.x * dx, d.y.abs()) } else { (d.y * dy, d.x.abs()) };
            (along > 4.0).then_some(along + across * 3.0)
        };
        if let Some((_, g)) = self.tiles.iter().filter_map(|t| Some((score(&t.1)?, t.0))).min_by(|a, b| a.0.total_cmp(&b.0)) {
            self.focus = Some(g);
            self.reveal = true;
        }
    }
    fn cycle_tab(&mut self, by: isize) {
        let mut v = self.shown();
        v.push("settings".into());
        let i = v.iter().position(|x| *x == self.view).unwrap_or(0) as isize;
        self.acts.push(Act::View(v[(i + by).rem_euclid(v.len() as isize) as usize].clone()));
    }
    fn nav(&mut self, a: &str) {
        if let Some(c) = &self.confirm {
            match a { "accept" => { let c = self.confirm.take().unwrap(); self.acts.push(c.act) } "back" => self.confirm = None, _ => { let _ = c; } }
            return;
        }
        if self.bulk.is_some() {
            if a == "back" { self.bulk = None }
            return;
        }
        match a {
            "back" if !self.drawer_open && self.picked.is_some() => { self.picked = None; return }
            "back" => { self.drawer_open = false; return }
            "prevTab" => return self.cycle_tab(-1),
            "nextTab" => return self.cycle_tab(1),
            _ => {}
        }
        if self.drawer_open {
            if let ("accept", Some(g)) = (a, self.drawer) { self.acts.push(Act::Play(g)) }
            return;
        }
        if self.view == "settings" { return }
        let on = self.focus.filter(|f| self.tiles.iter().any(|t| t.0 == *f));
        match (a, on) {
            ("left", _) => self.move_focus(-1.0, 0.0),
            ("right", _) => self.move_focus(1.0, 0.0),
            ("up", _) => self.move_focus(0.0, -1.0),
            ("down", _) => self.move_focus(0.0, 1.0),
            ("accept", Some(g)) if self.picked.is_some() => self.acts.push(Act::Pick(g)),
            ("accept", Some(g)) => self.acts.push(Act::Play(g)),
            ("accept", None) => self.move_focus(1.0, 0.0),
            ("details", Some(g)) => self.acts.push(Act::Drawer(g)),
            ("fav", Some(g)) => self.acts.push(Act::Fav(g)),
            _ => {}
        }
    }
    fn keyboard(&mut self, ctx: &Context) {
        if self.capture.is_some() { return }
        let search = Id::new("search");
        let focused = ctx.memory(|m| m.focused());
        let typing = ctx.egui_wants_keyboard_input();
        // (key, repeated, ctrl, shift)
        let keys: Vec<(Key, bool, bool, bool)> = ctx.input(|i| i.events.iter().filter_map(|e| match e {
            Event::Key { key, pressed: true, repeat, modifiers, .. } => Some((*key, *repeat, modifiers.ctrl, modifiers.shift)), _ => None }).collect());
        for (k, repeat, ctrl, shift) in keys {
            match k {
                Key::Escape if self.confirm.is_none() && self.bulk.is_none() && !self.drawer_open && !self.search.is_empty() => { self.search.clear(); self.to_top = true; }
                Key::Escape if Popup::is_any_open(ctx) => {}
                Key::Escape => self.nav("back"),
                Key::F if ctrl => {
                    if self.view == "settings" { self.cycle_tab(1); }
                    self.drawer_open = false;
                    ctx.memory_mut(|m| m.request_focus(search));
                }
                Key::A if ctrl && !typing && self.picked.is_some() => self.acts.push(Act::PickAll),
                Key::Tab if ctrl => self.nav(if shift { "prevTab" } else { "nextTab" }),
                Key::ArrowDown if typing && focused == Some(search) => {
                    ctx.memory_mut(|m| m.surrender_focus(search));
                    self.focus = self.tiles.first().map(|t| t.0);
                    self.reveal = true;
                }
                _ if typing => {}
                Key::ArrowLeft => self.nav("left"),
                Key::ArrowRight => self.nav("right"),
                Key::ArrowUp => self.nav("up"),
                Key::ArrowDown => self.nav("down"),
                Key::Enter if !repeat => self.nav("accept"),
                Key::I if !repeat && !ctrl => self.nav("details"),
                Key::F if !repeat => self.nav("fav"),
                _ => {}
            }
        }
    }
    /// D-pad or left stick move, A plays, Y details, X favorite, B back, LB/RB switch tabs: only while this window has the
    /// focus, no game runs and nothing is being captured. After a capture, a game or another window, nothing happens until
    /// every button is let go.
    fn controller(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(i.focused));
        // Back from another program: global.ini may have been edited there.
        if focused && !self.pads.focused.swap(focused, Ordering::Relaxed) && self.ready { self.job(|d| { let _ = d.global(); }); }
        self.pads.focused.store(focused, Ordering::Relaxed);
        let game = self.pads.released.load(Ordering::Relaxed);
        if !focused || game || self.capture.is_some() { self.pad_mute = true; self.pad_held.clear(); return }
        let mut now: Vec<&'static str> = Vec::new();
        for p in self.pads.pads.lock().unwrap().iter() {
            let (x, y) = (p.axes[0], p.axes[1]);
            for (on, a) in [(p.down(13) || x < -0.6, "left"), (p.down(14) || x > 0.6, "right"), (p.down(11) || y < -0.6, "up"), (p.down(12) || y > 0.6, "down"),
                (p.down(0), "accept"), (p.down(1), "back"), (p.down(2), "fav"), (p.down(3), "details"), (p.down(9), "prevTab"), (p.down(10), "nextTab")] {
                if on && !now.contains(&a) { now.push(a) }
            }
        }
        if self.pad_mute { self.pad_mute = !now.is_empty(); return }
        self.pad_held.retain(|a, _| now.contains(a));
        let t = ctx.input(|i| i.time);
        for a in now {
            let next = self.pad_held.get(a).copied();
            let repeats = matches!(a, "left" | "right" | "up" | "down");
            if next.is_none() || repeats && t >= next.unwrap() {
                self.pad_held.insert(a, t + if next.is_none() { 0.38 } else { 0.11 });
                self.nav(a);
            }
            if repeats { ctx.request_repaint_after(std::time::Duration::from_millis(15)); }
        }
    }

    /// The key or button a capture waits for, once pressed: the row it goes to and its value (None: cancelled).
    fn captured(&mut self, ctx: &Context) -> Option<Option<(String, String, String)>> {
        let c = self.capture.as_mut()?;
        let own = |v: String| Some(Some((c.s.clone(), c.k.clone(), v)));
        let mut pressed = keys::take();
        ctx.input_mut(|i| {
            if !cfg!(windows) {
                pressed.extend(i.events.iter().filter_map(|e| match e { Event::Key { key, pressed: true, repeat: false, .. } => Some(settings::scancode(*key).unwrap_or(0)), _ => None }));
            }
            i.events.retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_)));
        });
        for k in pressed {
            match k {
                41 => return Some(None),
                42 => return own(c.none.clone()),
                0 if c.kind == "key" => c.note = "That is not a key the ports know. Try another.".into(),
                _ if c.kind == "key" => return own(k.to_string()),
                _ => {}
            }
        }
        let now: BTreeMap<u32, u32> = self.pads.pads.lock().unwrap().iter().map(|p| (p.id, p.bits())).collect();
        let first = c.held.is_none();
        let held = c.held.get_or_insert_with(|| now.clone());
        if first { return None }
        let kind = if c.kind == "key" { c.pad.as_ref().map(|p| p.kind.clone())? } else { c.kind.clone() };
        for (id, bits) in &now {
            let before = held.entry(*id).or_default();
            let fresh = bits & !*before;
            *before &= bits;
            if fresh == 0 { continue }
            let v = match fresh.trailing_zeros() { 24 => "axis:4:+".into(), 25 => "axis:5:+".into(), b => format!("button:{b}") };
            // Hotkeys and the PC Engine's pads hold a bare button number; only a pad row can hold a trigger.
            let v = if kind == "padbind" { v } else if let Some(n) = v.strip_prefix("button:") { n.to_string() } else { continue };
            return match (&c.pad, c.kind.as_str()) { (Some(p), "key") => Some(Some((p.s.clone(), p.k.clone(), v))), _ => own(v) };
        }
        None
    }
    fn capture_view(&mut self, ctx: &Context, full: Rect) {
        let done = self.captured(ctx);
        let t = self.t;
        if let Some(v) = done {
            let c = self.capture.take().unwrap();
            self.pad_mute = true;
            if let Some((s, k, v)) = v {
                if c.drawer { self.set_own(ctx, &s, &k, Some(v)) } else { self.global.entry(s).or_default().insert(k, v); self.save_global(); }
            }
            ctx.request_repaint();
        }
        keys::CAPTURING.store(self.capture.is_some(), Ordering::Relaxed);
        let Some(c) = &self.capture else { return };
        let layer = LayerId::new(Order::Foreground, Id::new("capture"));
        Area::new(layer.id).order(Order::Foreground).fixed_pos(full.min).constrain(false).show(ctx, |ui| {
            ui.allocate_rect(full, Sense::click());
            let p = ui.painter();
            p.rect_filled(full, 0, Color32::from_black_alpha(178));
            let b = Rect::from_center_size(full.center(), vec2(520.0, 112.0));
            shadow(p, b, 8, 0, 40, alpha(t.accent, 0.3));
            p.rect(b, 8, t.panel, Stroke::new(1.0, t.accent), StrokeKind::Inside);
            let pad = c.kind != "key";
            text(p, b.center() - vec2(0.0, 15.0), Align2::CENTER_CENTER, &format!("Press a {} for {}", if pad { "controller button" } else { "key" }, c.label), HEAD, 18.0, 1.0, t.text, 490.0);
            let hint = if !c.note.is_empty() { c.note.as_str() } else if pad && self.pads.pads.lock().unwrap().is_empty() { "No controller seen yet: press any button on it. Esc cancels" }
                else if c.pad.is_some() { "Esc cancels · Backspace clears · a controller button binds its controller row" } else { "Esc cancels · Backspace clears" };
            text(p, b.center() + vec2(0.0, 17.0), Align2::CENTER_CENTER, hint, UI, 14.0, 0.0, t.text3, 490.0);
        });
        ctx.move_to_top(layer);
    }

    fn overlays(&mut self, ctx: &Context, full: Rect) {
        let t = self.t;
        self.capture_view(ctx, full);
        if let Some(c) = &self.confirm {
            let layer = LayerId::new(Order::Foreground, Id::new("confirm"));
            let mut pick = None;
            Area::new(layer.id).order(Order::Foreground).fixed_pos(full.min).constrain(false).show(ctx, |ui| {
                let veil = ui.allocate_rect(full, Sense::click());
                let p = ui.painter().clone();
                p.rect_filled(full, 0, Color32::from_black_alpha(178));
                let probe = p.with_clip_rect(Rect::NOTHING);
                let h = para(&probe, pos2(0.0, 0.0), &c.text, 14.0, t.text2, t.text, 452.0);
                let b = Rect::from_center_size(full.center(), vec2(500.0, h + 140.0));
                let q = ui.interact(b, layer.id.with("box"), Sense::click());
                shadow(&p, b, 8, 10, 40, Color32::from_black_alpha(160));
                p.rect(b, 8, t.panel, Stroke::new(1.0, t.raise3b), StrokeKind::Inside);
                text(&p, b.min + vec2(24.0, 34.0), Align2::LEFT_CENTER, &c.title, HEAD, 18.0, 0.3, t.text, 452.0);
                para(&p, b.min + vec2(24.0, 56.0), &c.text, 14.0, t.text2, t.text, 452.0);
                let danger = matches!(c.act, Act::Remove(..) | Act::RemovePicked(..) | Act::Delete { .. } | Act::DeletePicked(..) | Act::Clear | Act::CloseGame(..));
                let (yes, w) = W::new(ui, t).btn(pos2(b.left() + 24.0, b.bottom() - 58.0), 36.0, layer.id.with("yes"), None, c.yes, if danger { 2 } else { 1 });
                let (no, _) = W::new(ui, t).btn(pos2(b.left() + 34.0 + w, b.bottom() - 58.0), 36.0, layer.id.with("no"), None, "Cancel", 0);
                if yes.clicked() { pick = Some(true) } else if no.clicked() || veil.clicked() && !q.contains_pointer() { pick = Some(false) }
            });
            ctx.move_to_top(layer);
            if let Some(yes) = pick { self.nav(if yes { "accept" } else { "back" }) }
        }
        if let Some(f) = &mut self.bulk {
            let layer = LayerId::new(Order::Foreground, Id::new("bulk"));
            let rows = f.show.iter().filter(|s| **s).count();
            let mut pick = None;
            let mut reset = false;
            let cats: Vec<String> = self.lib.machines.iter().map(|m| m.name.clone()).collect();
            // While the list of categories is open it lies over the form, and a click beside it only closes it.
            let listing = Popup::is_any_open(ctx);
            Area::new(layer.id).order(Order::Foreground).fixed_pos(full.min).constrain(false).show(ctx, |ui| {
                let veil = ui.allocate_rect(full, Sense::click());
                let p = ui.painter().clone();
                p.rect_filled(full, 0, Color32::from_black_alpha(178));
                let b = Rect::from_center_size(full.center(), vec2(520.0, 184.0 + 46.0 * rows as f32));
                let q = ui.interact(b, layer.id.with("box"), Sense::click());
                shadow(&p, b, 8, 10, 40, Color32::from_black_alpha(160));
                p.rect(b, 8, t.panel, Stroke::new(1.0, t.raise3b), StrokeKind::Inside);
                text(&p, b.min + vec2(24.0, 34.0), Align2::LEFT_CENTER, &f.head, HEAD, 18.0, 0.3, t.text, 470.0);
                text(&p, b.min + vec2(24.0, 62.0), Align2::LEFT_CENTER, f.sub, UI, 13.0, 0.0, t.text3, 470.0);
                for (at, i) in [0, 1, 5, 2, 3, 4].into_iter().filter(|i| f.show[*i]).enumerate() {
                    let l = ["Title", "Year", "Original Platform", "Developer", "Genre", "Category"][i];
                    let y = b.top() + 106.0 + 46.0 * at as f32;
                    text(&p, pos2(b.left() + 24.0, y), Align2::LEFT_CENTER, l, UI, 14.0, 0.0, t.text, 120.0);
                    let r = Rect::from_min_max(pos2(b.left() + 150.0, y - 17.0), pos2(b.right() - 24.0, y + 17.0));
                    let (id, mut w) = (Id::new(("bulk", i)), W::new(ui, t));
                    let e = if i == 5 { w.combo(r, id, &mut f.v[i], &f.hint[i], &cats, t.field) } else { w.field(r, id, &mut f.v[i], &f.hint[i], t.field) };
                    if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { pick = Some(true) }
                }
                let (yes, w) = W::new(ui, t).btn(pos2(b.left() + 24.0, b.bottom() - 58.0), 36.0, layer.id.with("yes"), None, "Change", 1);
                let (no, _) = W::new(ui, t).btn(pos2(b.left() + 34.0 + w, b.bottom() - 58.0), 36.0, layer.id.with("no"), None, "Cancel", 0);
                if f.reset {
                    let l = "Use PortBox's own";
                    let x = b.right() - 24.0 - settings::btn_width(ui, l, 36.0);
                    reset = W::new(ui, t).btn(pos2(x, b.bottom() - 58.0), 36.0, layer.id.with("reset"), None, l, 0).0.on_hover_text("Ports take the details PortBox knows by itself again").clicked();
                }
                if yes.clicked() { pick = Some(true) } else if no.clicked() || veil.clicked() && !q.contains_pointer() && !listing { pick = Some(false) }
            });
            if !listing && !Popup::is_any_open(ctx) { ctx.move_to_top(layer); }
            if reset { self.acts.push(Act::ApplyEdit(true)); }
            match pick { Some(true) => self.acts.push(Act::ApplyEdit(false)), Some(false) => self.bulk = None, None => {} }
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("drop")));
            p.rect_filled(full, 0, Color32::from_black_alpha(190));
            p.rect_stroke(full.shrink(24.0), 12, Stroke::new(2.0, t.accent), StrokeKind::Inside);
            text(&p, full.center(), Align2::CENTER_CENTER, "Drop ports folders, games or programs to add them", HEAD, 22.0, 0.5, t.text, 900.0);
        }
        let now = ctx.input(|i| i.time);
        let on = self.toast.as_ref().is_some_and(|x| x.until > now);
        let a = ctx.animate_bool_with_time(Id::new("toast"), on, 0.25);
        if let (Some(m), true) = (&self.toast, a > 0.0) {
            let probe = ctx.layer_painter(LayerId::background());
            let g = probe.layout(m.text.clone(), font(UI, 14.0), t.text, (full.width() - 120.0).min(760.0));
            // Its button, if it has one, right of the text.
            let label = m.act.as_ref().map(|a| a.0);
            let bw = label.map_or(0.0, |l| probe.layout_no_wrap(l.into(), font(SEMI, 14.0), t.accent).size().x + 36.0);
            let size = g.size() + vec2(39.0 + bw, 22.0);
            let b = Rect::from_min_size(pos2(full.center().x - size.x / 2.0, full.bottom() - 26.0 - size.y + 20.0 * (1.0 - a)), size);
            let mut hit = false;
            let layer = LayerId::new(Order::Tooltip, Id::new("toast"));
            Area::new(layer.id).order(Order::Tooltip).fixed_pos(b.min).constrain(false).interactable(label.is_some()).show(ctx, |ui| {
                ui.set_clip_rect(full);
                let q = ui.allocate_rect(b, if label.is_some() { Sense::click() } else { Sense::hover() });
                let mut p = ui.painter().clone();
                p.multiply_opacity(a);
                shadow(&p, b, 6, 10, 30, Color32::from_black_alpha(128));
                p.rect(b, 6, t.panel2, Stroke::new(1.0, t.raise3b), StrokeKind::Inside);
                p.rect_filled(b.with_max_x(b.left() + 3.0), CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 }, if m.err { Color32::from_rgb(229, 72, 77) } else { t.accent });
                p.galley(b.min + vec2(21.0, 11.0), g, t.text);
                if let Some(l) = label {
                    let r = Rect::from_min_max(pos2(b.right() - bw, b.top()), b.max).shrink(4.0);
                    let q = ui.interact(r, q.id.with("act"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    if q.hovered() { p.rect_filled(r, 4, t.raise3); }
                    text(&p, r.center(), Align2::CENTER_CENTER, l, SEMI, 14.0, 0.0, if q.hovered() { t.accent2 } else { t.accent }, bw);
                    hit = q.clicked() && on;
                }
            });
            if on { ctx.request_repaint_after(std::time::Duration::from_secs_f64((m.until - now).max(0.02))); }
            if hit { if let Some((_, act)) = self.toast.take().and_then(|m| m.act) { self.acts.push(act); } }
        }
    }

    fn app_bar(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        let ctx = ui.ctx().clone();
        // Dragging the bar moves the window; double-click maximizes it.
        let bar = ui.interact(r, Id::new("bar"), Sense::click_and_drag());
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if bar.double_clicked() { ctx.send_viewport_cmd(ViewportCommand::Maximized(!max)); }
        else if bar.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
        let mut w = W::new(ui, t);
        shadow(&w.p, r, 0, 4, 18, Color32::from_black_alpha(115));
        vgrad(&w.p, r, t.bar_top, t.bar_bottom);
        w.p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, Color32::BLACK));
        w.p.hline(r.x_range(), r.bottom() + 0.5, Stroke::new(1.0, t.raise2));
        let cy = r.center().y;
        let logo = Rect::from_center_size(pos2(r.left() + 33.0, cy), Vec2::splat(30.0));
        // assets/icon.png again, in the theme's colour.
        w.p.rect(logo, 6, Color32::from_gray(24), Stroke::new(1.5, t.accent), StrokeKind::Inside);
        icon(&w.p, PB, logo.center(), 30.0, Color32::WHITE);
        w.p.rect_filled(Rect::from_min_max(logo.min + vec2(6.5, 22.5), logo.min + vec2(23.5, 24.5)), 0, t.accent);
        let brand = text(&w.p, pos2(r.left() + 60.0, cy), Align2::LEFT_CENTER, "PortBox", HEAD, 19.0, 0.4, Color32::WHITE, 200.0);

        // Window buttons, then the tools, from the right.
        let mut x = r.right();
        for (id, ic) in [("close", 0), ("max", 1), ("min", 2)] {
            let b = Rect::from_min_max(pos2(x - 46.0, r.top()), pos2(x, r.bottom() - 1.0));
            x -= 46.0;
            let q = w.ui.interact(b, Id::new(id), Sense::click());
            if q.hovered() { w.p.rect_filled(b, 0, if ic == 0 { Color32::from_rgb(196, 43, 28) } else { t.raise2 }); }
            let s = Stroke::new(1.1, if q.hovered() { Color32::WHITE } else { t.text2 });
            let c = b.center();
            match ic {
                0 => { w.p.line_segment([c + vec2(-4.5, -4.5), c + vec2(4.5, 4.5)], s); w.p.line_segment([c + vec2(4.5, -4.5), c + vec2(-4.5, 4.5)], s); }
                1 if max => { w.p.rect_stroke(Rect::from_center_size(c + vec2(-1.0, 1.0), Vec2::splat(8.0)), 0, s, StrokeKind::Middle);
                    w.p.line(vec![c + vec2(-3.0, -5.0), c + vec2(5.0, -5.0), c + vec2(5.0, 3.0)], s); }
                1 => { w.p.rect_stroke(Rect::from_center_size(c, Vec2::splat(9.0)), 0, s, StrokeKind::Middle); }
                _ => { w.p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s); }
            }
            if q.clicked() {
                ctx.send_viewport_cmd(match ic { 0 => ViewportCommand::Close, 1 => ViewportCommand::Maximized(!max), _ => ViewportCommand::Minimized(true) });
            }
        }
        x -= 10.0;
        for (id, ic, tip) in [("folder", FOLDER, "Open PortBox's data folder"), ("add", ADD, "Add ports, a game, or a PC game"), ("refresh", REFRESH, "Rescan the ports folder")] {
            let b = Rect::from_center_size(pos2(x - 18.0, cy), Vec2::splat(36.0));
            x -= 40.0;
            if id == "add" {
                let q = w.ui.interact(b, Id::new(id), Sense::click());
                if q.hovered() { w.p.rect_filled(b, 6, t.raise2); }
                icon(&w.p, ic, b.center(), 18.0, if q.hovered() { Color32::WHITE } else { t.text2 });
                Popup::menu(&q).align(RectAlign::BOTTOM_END).gap(4.0).width(290.0).frame(pop_frame(t)).show(|ui| {
                    if pop_item(ui, t, 280.0, "Ports folder or port…", "Sorted into categories by their programs", false) { self.acts.push(Act::AddFolder); }
                    if pop_item(ui, t, 280.0, "PC game…", "Any program (.exe), in PC Ports", false) { self.acts.push(Act::AddExe); }
                });
            } else if w.icon_btn(b, Id::new(id), ic, 18.0, false, tip) {
                self.acts.push(if id == "refresh" { Act::Rescan } else { Act::OpenData });
            }
        }

        // Tabs.
        let clip = Rect::from_min_max(pos2(brand.right() + 20.0, r.top()), pos2(x, r.bottom()));
        let p = w.p.with_clip_rect(clip);
        let mut tx = brand.right() + 26.0;
        let shown: Vec<(String, String, usize)> = self.lib.machines.iter().filter(|m| !m.hidden).map(|m| (m.id.clone(), m.name.clone(), m.count)).collect();
        // They tighten, then drop their counts, when there are more than fit; past that they slide to keep the open one in view.
        let meas = |s: &str, size: f32, sp: f32| {
            let mut f = TextFormat::simple(font(HEAD, size), t.text);
            f.extra_letter_spacing = sp;
            p.layout_job(text::LayoutJob::single_section(s.into(), f)).size().x
        };
        let width = |name: &str, n: usize, (pad, size, sp, counts): (f32, f32, f32, bool)| {
            pad * 2.0 + meas(&name.to_uppercase(), size, sp) + if counts && n > 0 { 7.0 + meas(&n.to_string(), 11.0, 0.5) } else { 0.0 }
        };
        let looks = [(18.0, 13.0, 1.6, true), (12.0, 13.0, 1.2, true), (8.0, 12.5, 0.7, true), (7.0, 12.0, 0.3, false), (5.0, 11.5, 0.1, false)];
        let total = |l| shown.iter().map(|s| width(&s.1, s.2, l) + 6.0).sum::<f32>() + width("Settings", 0, l) + 16.0;
        let look = looks.into_iter().find(|l| total(*l) <= clip.width() - 6.0).unwrap_or(looks[4]);
        let (pad, size, sp, counts) = look;
        let over = total(look) - (clip.width() - 6.0);
        if over > 0.0 {
            let before: f32 = shown.iter().take_while(|s| s.0 != self.view).map(|s| width(&s.1, s.2, look) + 6.0).sum();
            tx -= (before - clip.width() * 0.4).clamp(0.0, over);
        }
        let mut mids = Vec::new();
        let pointer = ctx.pointer_interact_pos();
        for (id, name, n) in shown.iter().cloned().chain([("settings".to_string(), "Settings".to_string(), 0)]) {
            let is_set = id == "settings";
            if is_set { tx += 10.0; p.vline(tx - 8.0, r.top() + 18.0..=r.bottom() - 18.0, Stroke::new(1.0, t.raise3)); }
            let up = name.to_uppercase();
            let mut b = Rect::from_min_size(pos2(tx, r.top()), vec2(width(&name, n, look), r.height()));
            tx = b.right() + 6.0;
            let q = w.ui.interact(b.intersect(clip), Id::new(("tab", &id)), if is_set { Sense::click() } else { Sense::click_and_drag() });
            if q.clicked() { self.acts.push(Act::View(id.clone())); }
            if q.drag_stopped() { self.acts.push(Act::SaveTabs); }
            let dragging = q.dragged() && !is_set;
            if dragging {
                if let Some(m) = pointer {
                    b = b.translate(vec2(m.x - b.center().x, 0.0));
                    self.tab_drag = Some((id.clone(), m.x));
                    p.rect_filled(b, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, Color32::from_white_alpha(14));
                }
            }
            if !is_set { mids.push((id.clone(), b.center().x)); }
            let on = self.view == id && (is_set || self.search.trim().is_empty());
            let col = if on || q.hovered() || dragging { Color32::WHITE } else { t.text2 };
            let e = text(&p, pos2(b.left() + pad, cy), Align2::LEFT_CENTER, &up, HEAD, size, sp, col, f32::INFINITY);
            if !is_set && counts { text(&p, pos2(e.right() + 6.0, cy + 1.0), Align2::LEFT_CENTER, &n.to_string(), HEAD, 11.0, 0.5, t.text3, f32::INFINITY); }
            if on {
                let u = Rect::from_min_max(pos2(b.left() + pad - 6.0, r.bottom() - 4.0), pos2(b.right() - pad + 6.0, r.bottom() - 1.0));
                shadow(&p, u, 2, 0, 12, alpha(t.accent, 0.7));
                p.rect_filled(u, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, t.accent);
            }
        }
        // The dragged tab takes the place it is held over.
        if let Some((id, mx)) = self.tab_drag.take() {
            let ids: Vec<String> = mids.iter().map(|m| m.0.clone()).collect();
            let from = ids.iter().position(|i| *i == id);
            let to = mids.iter().filter(|m| m.0 != id && m.1 < mx).count();
            if let Some(from) = from.filter(|f| *f != to) {
                let a = self.lib.machines.iter().position(|m| m.id == ids[from]).unwrap();
                let b = self.lib.machines.iter().position(|m| m.id == ids[to]).unwrap();
                let m = self.lib.machines.remove(a);
                self.lib.machines.insert(b, m);
            }
        }
    }

    /// The window has no frame of its own, so its edges resize it here.
    fn edges(&self, ctx: &Context, r: Rect) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) { return }
        let Some(m) = ctx.pointer_hover_pos() else { return };
        let (e, w, n, s) = (m.x > r.right() - 5.0, m.x < r.left() + 5.0, m.y < r.top() + 4.0, m.y > r.bottom() - 5.0);
        use ResizeDirection as D;
        let (d, c) = match (n, s, w, e) {
            (true, _, true, _) => (D::NorthWest, CursorIcon::ResizeNwSe), (true, _, _, true) => (D::NorthEast, CursorIcon::ResizeNeSw),
            (_, true, true, _) => (D::SouthWest, CursorIcon::ResizeNeSw), (_, true, _, true) => (D::SouthEast, CursorIcon::ResizeNwSe),
            (true, ..) => (D::North, CursorIcon::ResizeVertical), (_, true, ..) => (D::South, CursorIcon::ResizeVertical),
            (_, _, true, _) => (D::West, CursorIcon::ResizeHorizontal), (_, _, _, true) => (D::East, CursorIcon::ResizeHorizontal),
            _ => return,
        };
        ctx.set_cursor_icon(c);
        if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::BeginResize(d)); }
    }
}

/// The window's own handle (0 where there is none).
fn handle(_cc: &eframe::CreationContext) -> isize {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = _cc.window_handle().map(|h| h.as_raw()) { return h.hwnd.get() }
    }
    0
}
/// Brings the window back, from minimized too, asking Windows itself: a minimized window draws nothing that could.
fn front(_window: isize) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindowAsync, SW_RESTORE};
        let h = _window as windows_sys::Win32::Foundation::HWND;
        if IsIconic(h) != 0 { ShowWindowAsync(h, SW_RESTORE); }
        SetForegroundWindow(h);
    }
}

/// Adds folders and programs, then shows the tab the first new game went to.
fn add(d: &Desk, paths: Vec<PathBuf>) {
    let before: HashSet<String> = d.state.games.lock().unwrap().keys().cloned().collect();
    let mut said = Vec::new();
    for p in paths {
        match crate::core::add_path(&d.state, p.to_string_lossy().into_owned()) {
            Ok(r) => {
                let parts: Vec<String> = r.counts.iter().map(|(id, n)| format!("{n} {}", r.names.get(id).unwrap_or(id))).collect();
                let moved = format!("{} at {} new place.", if r.moved == 1 { "Found a game".into() } else { format!("Found {} games", r.moved) }, if r.moved == 1 { "its" } else { "their" });
                let mut s = match r.kind.as_str() {
                    "moved" => moved.clone(),
                    "pc" => "Added to PC Ports.".to_string(),
                    "game" => format!("Added a game for {}.", r.names.values().next().cloned().unwrap_or_default()),
                    _ => format!("Added a ports folder: {}.", parts.join(", ")),
                };
                if r.moved > 0 && r.kind != "moved" { s = format!("{s} {moved}"); }
                said.push((s, false));
            }
            Err(e) => said.push((e, true)),
        }
    }
    match crate::core::library(&d.state) {
        Ok(lib) => {
            let tabs = lib.games.iter().filter(|g| !before.contains(&g.id)).map(|g| g.tab.clone()).collect();
            d.send(Msg::Library(lib));
            d.send(Msg::Show(tabs));
        }
        Err(e) => d.send(Msg::Unreadable(e)),
    }
    let err = said.iter().any(|s| s.1);
    if !said.is_empty() { d.send(Msg::Say(said.into_iter().map(|s| s.0).collect::<Vec<_>>().join("\n"), err)); }
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] { self.t.bg.to_normalized_gamma_f32() }
    /// Runs while the window is minimized too, so a game's end is seen.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        while let Ok(m) = self.rx.try_recv() { self.message(ctx, m); }
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.pics.tick(&ctx);
        self.controller(&ctx);
        self.keyboard(&ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !dropped.is_empty() { self.job(move |d| add(d, dropped)); }
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0, self.t.bg);
        self.edges(&ctx, full);
        let body = full.with_min_y(full.top() + BAR);
        let mut c = ui.new_child(UiBuilder::new().id_salt("body").max_rect(body));
        c.set_clip_rect(body);
        if self.view == "settings" { self.settings_view(&mut c, body) } else { self.library_view(&mut c, body) }
        self.app_bar(ui, full.with_max_y(full.top() + BAR));
        self.drawer_view(&ctx, body);
        self.overlays(&ctx, full);
        for a in std::mem::take(&mut self.acts) { self.act(&ctx, frame, a); ctx.request_repaint(); }
        if ctx.input(|i| !i.pointer.any_down()) { self.save_choices(); }
    }
    /// What was asked for is still done before PortBox closes.
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save_choices();
        self.worker.tx = None;
        if let Some(t) = self.worker.thread.take() { let _ = t.join(); }
    }
}
