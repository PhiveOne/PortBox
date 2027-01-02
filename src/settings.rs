//! Settings, and a game's panel.
use crate::gfx::*;
use crate::ini::IniMap;
use crate::library::known;
use crate::schema::{Cat, Row};
use crate::theme::{self, alpha, Theme};
use crate::{Act, App, Capture};
use eframe::egui::*;
use std::collections::{BTreeMap, HashMap, HashSet};

/// An SDL scancode from the window's own key events (Windows takes keys.rs's instead).
pub fn scancode(k: Key) -> Option<u32> {
    use Key::*;
    let n = k.name();
    let b = n.as_bytes();
    if b.len() == 1 && b[0].is_ascii_uppercase() { return Some(4 + (b[0] - b'A') as u32) }
    if b.len() == 1 && b[0].is_ascii_digit() { return Some(if b[0] == b'0' { 39 } else { 30 + (b[0] - b'1') as u32 }) }
    if let Some(f) = n.strip_prefix('F').and_then(|x| x.parse::<u32>().ok()).filter(|f| *f <= 12) { return Some(57 + f) }
    Some(match k {
        Enter => 40, Escape => 41, Backspace => 42, Tab => 43, Space => 44, Minus => 45, Equals => 46, OpenBracket => 47, CloseBracket => 48, Backslash => 49, Semicolon => 51,
        Quote => 52, Backtick => 53, Comma => 54, Period => 55, Slash => 56, Insert => 73, Home => 74, PageUp => 75, Delete => 76, End => 77,
        PageDown => 78, ArrowRight => 79, ArrowLeft => 80, ArrowDown => 81, ArrowUp => 82, _ => return None,
    })
}
pub fn scoped(scope: &str, s: &str) -> String { if scope.is_empty() { s.into() } else { format!("{scope}/{s}") } }
fn get<'a>(m: &'a IniMap, s: &str, k: &str) -> Option<&'a String> { m.get(s)?.get(k) }
fn count(m: &IniMap, c: &Cat) -> usize { c.rows.iter().filter(|r| !r.s.is_empty() && get(m, &scoped(&c.scope, &r.s), &r.k).is_some()).count() }

enum Change { Set(String), Clear, Capture, Keeps }
/// What a row shows: its own value, the one from Settings (and from which page), whether it is on the Settings page, and whether
/// its own value wins (one chosen for this game).
struct Cell<'a> { own: Option<&'a String>, over: Option<(&'a String, &'static str)>, global: bool, kept: bool, keeps: usize }

/// One of Settings' tabs, its cards each with its id and what is to be said of it.
#[derive(Clone)]
pub struct Sec { pub id: String, pub title: String, pub cats: Vec<(Cat, String, String)> }
/// Settings' tabs: Global, then each category's with the settings of the platforms shown in it, then PortBox's own.
pub fn sections(schema: &crate::schema::Schema, lib: &crate::core::Library) -> Vec<Sec> {
    let mut out = vec![Sec { id: "all".into(), title: "Global".into(), cats: schema.common.iter().map(|c| (c.clone(), format!("card-all-{}", c.id), String::new())).collect() }];
    // Each category's platforms, with their names and boards.
    type Fams<'a> = BTreeMap<&'a str, (&'a str, Vec<&'a str>)>;
    let tabs: Vec<(&crate::core::MachineInfo, Fams)> = lib.machines.iter().map(|m| {
        let mut fams = Fams::new();
        for g in lib.games.iter().filter(|g| g.tab == m.id && g.family != "pc") {
            let f = fams.entry(&g.family).or_insert((&g.family_name, vec![]));
            if !f.1.contains(&g.board.as_str()) { f.1.push(&g.board); }
        }
        (m, fams)
    }).collect();
    for (m, fams) in &tabs {
        let many = fams.len() > 1;
        let mut cats = Vec::new();
        for (fam, (name, boards)) in fams {
            let f = schema.family(fam);
            let also: Vec<&str> = tabs.iter().filter(|x| x.0.id != m.id && x.1.contains_key(fam)).map(|x| x.0.name.as_str()).collect();
            let said = if also.is_empty() { String::new() } else { format!("{name}'s ports are in several categories. These are the same settings as under **{}**: one changed here changes there.", also.join("** and **")) };
            for c in f.own.iter().filter(|c| c.scope == *fam || c.scope == "_generic" || boards.contains(&c.scope.as_str())).chain(&f.common) {
                let mut c = c.clone();
                if c.scope == "_generic" { c.scope = fam.to_string(); }
                let card = format!("card-{fam}-{}", c.id);
                if many { c.id = format!("{fam}-{}", c.id); c.title = format!("{name} — {}", c.title); }
                cats.push((c, card, said.clone()));
            }
        }
        if !cats.is_empty() { out.push(Sec { id: m.id.clone(), title: m.name.clone(), cats }); }
    }
    out.push(Sec { id: "portbox".into(), title: "PortBox".into(), cats: vec![] });
    out
}
/// Folded cards once went by category ("card-coinop-toaplan-display"); they go by platform now, so moving ports keeps them.
pub fn folded_ids(old: impl IntoIterator<Item = String>, secs: &[Sec]) -> HashSet<String> {
    let mut to = HashMap::new();
    for s in secs { for (c, card, _) in &s.cats { to.insert(format!("card-{}-{}", s.id, c.id), card.clone()); } }
    let now: HashSet<String> = to.values().cloned().collect();
    old.into_iter().map(|id| if now.contains(&id) { id } else { to.get(&id).cloned().unwrap_or(id) }).collect()
}

fn card<R>(ui: &mut Ui, t: Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = Frame::new().fill(t.panel).stroke(Stroke::new(1.0, Color32::BLACK)).corner_radius(6)
        .shadow(Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(90) }).show(ui, |ui| { ui.set_width(ui.available_width()); add(ui) });
    ui.add_space(22.0);
    r.inner
}

impl App {
    fn setting_row(&self, ui: &mut Ui, r: &Row, c: Cell, id: Id, names: Option<&HashMap<String, String>>, first: bool) -> Option<Change> {
        let t = self.t;
        let wd = ui.available_width();
        if !r.heading.is_empty() {
            let (b, _) = ui.allocate_exact_size(vec2(wd, 40.0), Sense::hover());
            text(ui.painter(), pos2(b.left() + 22.0, b.bottom() - 6.0), Align2::LEFT_BOTTOM, &r.heading.to_uppercase(), HEAD, 12.0, 1.8, t.text3, wd);
            return None;
        }
        if r.divider {
            let (b, _) = ui.allocate_exact_size(vec2(wd, 20.0), Sense::hover());
            ui.painter().rect_filled(Rect::from_center_size(b.center(), vec2(wd - 44.0, 2.0)), 1, t.raise3);
            return None;
        }
        let (b, q) = ui.allocate_exact_size(vec2(wd, if r.hint.is_empty() { 52.0 } else { 58.0 }), Sense::hover());
        if !near(ui, b) { return None }
        if q.contains_pointer() { ui.painter().rect_filled(b.shrink2(vec2(1.0, 0.0)), 0, t.raise1); }
        if !first { ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1)); }
        let over = c.over.filter(|_| !c.kept);
        let unset = c.global && c.own.is_none();
        let v = over.map(|o| o.0).or(c.own).unwrap_or(&r.def).clone();
        let cy = b.center().y;
        let mut out = None;
        let mut x = b.right() - 22.0;
        let mut next = |w: f32, h: f32| { x -= w; let q = Rect::from_min_size(pos2(x, cy - h / 2.0), vec2(w, h)); x -= 10.0; q };
        let mut w = W::new(ui, t);
        let rb = next(30.0, 30.0);
        let can = if c.global { !unset } else { c.kept };
        if can && w.icon_btn(rb, id.with("reset"), RESET, 15.0, false, if c.global { "Back to each game's own setting" } else if c.over.is_some() { "Back to the one in Settings" } else { "Back to the default" }) { out = Some(Change::Clear); }
        if unset { w.p.multiply_opacity(if q.contains_pointer() { 0.8 } else { 0.45 }) }
        let sel = if c.global { 230.0 } else { 180.0 };
        let new = match r.kind.as_str() {
            "toggle" => w.switch(next(44.0, 24.0), id, v != "0").then(|| Change::Set(if v != "0" { "0" } else { "1" }.into())),
            "select" => w.select(next(sel, 34.0), id, &r.opts, &v).map(Change::Set),
            "range" => {
                let o = next(64.0, 30.0);
                let f = ((v.parse::<f64>().unwrap_or(r.min) - r.min) / (r.max - r.min)) as f32;
                // While it is dragged only the row shows the new value; it is set once let go.
                let s = w.slider(next(if c.global { 180.0 } else { 130.0 }, 30.0), id, f, (r.step / (r.max - r.min)) as f32);
                let nv = s.map(|(s, done)| { let n = r.min + ((s as f64 * (r.max - r.min)) / r.step).round() * r.step; (format!("{:.*}", r.decimals, n.min(r.max)), done) });
                text(&w.p, o.right_center(), Align2::RIGHT_CENTER, &self.schema.display(r, nv.as_ref().map_or(&v, |n| &n.0), names), UI, 14.0, 0.0, t.text2, 80.0);
                nv.filter(|n| n.1 && n.0 != v).map(|n| Change::Set(n.0))
            }
            _ => w.bind(next(150.0, 32.0), id, &self.schema.display(r, &v, names)).then_some(Change::Capture),
        };
        out = out.or(new);
        w.p.set_opacity(1.0);
        let badge = if unset { Some(("Game setting", false)) } else { c.over.map(|o| if c.kept { ("This game", false) } else { (o.1, true) }) };
        if let Some((s, on)) = badge {
            let s = s.to_uppercase();
            let bw = s.len() as f32 * 8.0 + 14.0;
            let bb = next(bw, 21.0);
            w.p.rect_filled(bb, 4, if on { alpha(t.accent, 0.16) } else { t.raise2 });
            text(&w.p, bb.center(), Align2::CENTER_CENTER, &s, HEAD, 10.5, 1.1, if on { t.accent } else { t.text3 }, bw);
        }
        if c.keeps > 0 && !unset {
            let l = if c.keeps == 1 { "1 game keeps its own".to_string() } else { format!("{} games keep their own", c.keeps) };
            let g = w.p.layout_no_wrap(l.clone(), font(UI, 12.0), t.text3);
            let kb = next(g.size().x + 14.0, 24.0);
            let q = w.ui.interact(kb, id.with("keeps"), press(w.ui)).on_hover_cursor(CursorIcon::PointingHand);
            ring(w.ui, &w.p, t, &q, kb);
            text(&w.p, kb.center(), Align2::CENTER_CENTER, &l, UI, 12.0, 0.0, if q.hovered() { t.accent } else { t.text2 }, kb.width());
            if q.clicked() { out = Some(Change::Keeps); }
            q.on_hover_text("Which they are, and to use this for all of them");
        }
        let lw = x - b.left() - 28.0;
        if r.hint.is_empty() {
            text(&w.p, pos2(b.left() + 22.0, cy), Align2::LEFT_CENTER, &r.label, UI, 14.0, 0.0, t.text, lw);
        } else {
            text(&w.p, pos2(b.left() + 22.0, cy - 9.0), Align2::LEFT_CENTER, &r.label, UI, 14.0, 0.0, t.text, lw);
            let h = text(&w.p, pos2(b.left() + 22.0, cy + 10.0), Align2::LEFT_CENTER, &r.hint, UI, 12.0, 0.0, t.text3, lw);
            if h.width() > lw - 12.0 { w.ui.interact(h, id.with("hint"), Sense::hover()).on_hover_text(&r.hint); }
        }
        out
    }

    /// Settings' tabs, made anew only when the library has changed.
    pub fn secs(&mut self) -> std::rc::Rc<Vec<Sec>> {
        if let Some((_, s)) = self.sections.as_ref().filter(|s| s.0 == self.rev) { return s.clone() }
        let s = std::rc::Rc::new(sections(&self.schema, &self.lib));
        self.sections = Some((self.rev, s.clone()));
        s
    }

    pub fn settings_view(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        // Which games keep their own: read when Settings shows, and again when the library or a game's settings changed.
        if self.kept_rev != self.rev {
            self.kept_rev = self.rev;
            self.job(|d| d.kept());
        }
        let secs = self.secs();
        if !secs.iter().any(|s| s.id == self.set_tab) { self.set_tab = "all".into(); }
        let tab = secs.iter().find(|s| s.id == self.set_tab).unwrap();
        let a = ui.ctx().animate_bool_with_time(Id::unique("nav"), !self.nav_shut, 0.18);
        let nav = r.with_max_x(r.left() + 52.0 + 208.0 * a);

        // Left list
        let mut w = W::new(ui, t);
        w.p.rect_filled(nav, 0, t.bg2);
        w.p.vline(nav.right(), r.y_range(), Stroke::new(1.0, Color32::BLACK));
        let fold = Rect::from_center_size(pos2(nav.right() - if self.nav_shut { 26.0 } else { 28.0 }, r.top() + 38.0), Vec2::splat(32.0));
        if w.icon_btn(fold, Id::unique("nav-fold"), if self.nav_shut { RIGHT } else { LEFT }, 20.0, false, if self.nav_shut { "Show the list" } else { "Hide the list" }) { self.nav_shut = !self.nav_shut; }
        let mut items: Vec<(String, String, usize)> = tab.cats.iter().map(|c| (c.1.clone(), c.0.title.clone(), count(&self.global, &c.0))).collect();
        if tab.id == "all" { items.insert(0, ("card-intro".into(), "How settings apply".into(), 0)); }
        if tab.id == "portbox" {
            for (i, n) in [("card-launcher-folders", "Ports & Games"), ("card-launcher-tabs", "Categories"), ("card-appearance", "Appearance"), ("card-data", "Import / Export")] { items.push((i.into(), n.into(), 0)); }
        }
        if a > 0.6 {
            text(&w.p, pos2(nav.left() + 24.0, r.top() + 38.0), Align2::LEFT_CENTER, &tab.title.to_uppercase(), HEAD, 12.0, 2.0, t.text3, 170.0);
            let list = Rect::from_min_max(pos2(nav.left(), r.top() + 62.0), nav.max);
            let mut c = w.ui.new_child(UiBuilder::new().id_salt("snav").max_rect(list));
            c.set_clip_rect(list);
            ScrollArea::vertical().id_salt("snav").auto_shrink(false).show(&mut c, |ui| {
                for (id, title, n) in &items {
                    let (b, q) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), press(ui));
                    ring(ui, ui.painter(), t, &q, b.shrink2(vec2(6.0, 3.0)));
                    let on = *id == self.card_now;
                    if on { hgrad(ui.painter(), b, alpha(t.accent, 0.16), Color32::TRANSPARENT); ui.painter().rect_filled(b.with_max_x(b.left() + 3.0), 0, t.accent); }
                    else if q.hovered() { ui.painter().rect_filled(b, 0, t.bar_top); }
                    text(ui.painter(), b.left_center() + vec2(24.0, 0.0), Align2::LEFT_CENTER, title, UI, 14.0, 0.0, if on || q.hovered() { Color32::WHITE } else { t.text2 }, b.width() - 60.0);
                    if *n > 0 { text(ui.painter(), b.right_center() - vec2(20.0, 0.0), Align2::RIGHT_CENTER, &n.to_string(), SEMI, 11.0, 0.0, t.accent, 40.0); }
                    if q.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.folded.remove(id); self.jump = Some(id.clone()); }
                }
            });
        }

        // Tabs along the top
        let main = r.with_min_x(nav.right() + 1.0);
        let bar = main.with_max_y(r.top() + 46.0);
        ui.painter().rect_filled(bar, 0, t.bg2);
        ui.painter().hline(bar.x_range(), bar.bottom(), Stroke::new(1.0, Color32::BLACK));
        let mut c = ui.new_child(UiBuilder::new().id_salt("stabs").max_rect(bar).layout(Layout::left_to_right(Align::Center)));
        c.set_clip_rect(bar);
        // Many platforms: the tabs tighten, and slide with the wheel; the open one is kept in view.
        let meas = |s: &str, size: f32, sp: f32| {
            let mut f = TextFormat::simple(font(HEAD, size), t.text);
            f.extra_letter_spacing = sp;
            ui.painter().layout_job(text::LayoutJob::single_section(s.to_uppercase(), f)).size().x
        };
        let looks = [(28.0, 12.5, 1.5), (18.0, 12.5, 0.8), (12.0, 12.0, 0.3)];
        let counts: Vec<usize> = secs.iter().map(|s| s.cats.iter().map(|c| count(&self.global, &c.0)).sum()).collect();
        let wide = |l: &(f32, f32, f32)| 28.0 + 34.0 + secs.iter().zip(&counts).map(|(s, n)| meas(&s.title, l.1, l.2) + l.0 + if *n > 0 { 20.0 } else { 0.0 }).sum::<f32>();
        let (pad, size, sp) = looks.into_iter().find(|l| wide(l) <= bar.width()).unwrap_or(looks[2]);
        let widths: Vec<f32> = secs.iter().map(|s| meas(&s.title, size, sp)).collect();
        ScrollArea::horizontal().id_salt("stabs").scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut c, |ui| {
            ui.add_space(28.0);
            for (i, Sec { id, title, .. }) in secs.iter().enumerate() {
                if i == 1 || i == secs.len() - 1 {
                    let (s, _) = ui.allocate_exact_size(vec2(17.0, 46.0), Sense::hover());
                    ui.painter().vline(s.center().x, s.y_range().shrink(12.0), Stroke::new(1.0, t.raise3));
                }
                let (n, up, tw) = (counts[i], title.to_uppercase(), widths[i]);
                let (b, q) = ui.allocate_exact_size(vec2(tw + pad + if n > 0 { 20.0 } else { 0.0 }, 46.0), press(ui));
                ring(ui, ui.painter(), t, &q, b.shrink2(vec2(4.0, 7.0)));
                let on = *id == self.set_tab;
                let e = text(ui.painter(), b.left_center() + vec2(pad / 2.0, 0.0), Align2::LEFT_CENTER, &up, HEAD, size, sp, if on || q.hovered() { Color32::WHITE } else { t.text3 }, 999.0);
                if n > 0 { text(ui.painter(), pos2(e.right() + 6.0, b.center().y), Align2::LEFT_CENTER, &n.to_string(), HEAD, 11.0, 0.0, t.accent, 99.0); }
                if on { ui.painter().rect_filled(Rect::from_min_max(pos2(b.left() + pad / 2.0 - 4.0, b.bottom() - 3.0), pos2(b.right() - pad / 2.0 + 4.0, b.bottom())), 2, t.accent); }
                if on && self.shown_tab != *id { self.shown_tab = id.clone(); ui.scroll_to_rect(b, Some(Align::Center)); }
                if q.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.set_tab = id.clone(); self.to_top = true; }
            }
        });

        // Cards
        let area = main.with_min_y(bar.bottom() + 1.0);
        let mut c = ui.new_child(UiBuilder::new().id_salt("cards").max_rect(area));
        c.set_clip_rect(area);
        let mut sa = ScrollArea::vertical().id_salt("cards").auto_shrink(false);
        if std::mem::take(&mut self.to_top) { sa = sa.vertical_scroll_offset(0.0); }
        self.cards.clear();
        let out = sa.show(&mut c, |ui| {
            Frame::new().inner_margin(Margin { left: 40, right: 40, top: 22, bottom: 40 }).show(ui, |ui| {
                ui.set_width(ui.available_width().min(900.0));
                if tab.id == "all" {
                    let total: usize = secs.iter().flat_map(|s| &s.cats).map(|c| (&c.1, count(&self.global, &c.0))).collect::<HashMap<_, _>>().values().sum();
                    let head: &[(&str, u8)] = if total > 0 { &[("Use game settings for all", 0)] } else { &[] };
                    let hit = self.fold_card(ui, "card-intro", "How settings apply", head, |_, ui| {
                        let n = match total { 0 => "Nothing is set globally yet: each game uses its own settings.".to_string(), 1 => "**1** setting is set globally now, in all categories.".into(), n => format!("**{n}** settings are set globally now, in all categories.") };
                        note(ui, &format!("A setting chosen here is used by **every game** that has not its own: one changed in a game's ESC menu, or in its gear panel in the library, wins there. **Global** settings reach every category's ports (PC Engine ports, whose host differs, take only its screen mode, window scale, filter, shader, pacing, overlay, sound and menu settings); a category's own override the Global ones for its ports: controls plus the same Display, Audio, Hotkeys & States, Rewind and In-Game Menu & Cheats. A setting left on **Game setting** lets each game use its own (the one in its ESC menu, or in its gear panel in the library).\n{n}"), t);
                    });
                    if hit.is_some() { self.acts.push(Act::AskClear); }
                }
                for (cat, card_id, said) in &tab.cats {
                    let names = (!cat.scope.is_empty()).then(|| &self.schema.families).and_then(|f| f.get(&cat.scope)).map(|f| f.pad_names.clone());
                    let head: &[(&str, u8)] = if count(&self.global, cat) > 0 { &[("Use game settings", 0)] } else { &[] };
                    let hit = self.fold_card(ui, card_id, &cat.title, head, |a, ui| {
                        if !said.is_empty() { note(ui, said, t); }
                        if cat.scope == "typex" && cat.rows.iter().any(|r| r.kind == "padbind") { note(ui, "Some of these games came with a layout of their own. They keep it: what is set here reaches the others.", t); }
                        let mut change = None;
                        for (i, r) in cat.rows.iter().enumerate() {
                            let s = scoped(&cat.scope, &r.s);
                            let cell = Cell { own: get(&a.global, &s, &r.k), over: None, global: true, kept: false, keeps: a.kept.get(&(cat.scope.clone(), r.s.clone(), r.k.clone())).map_or(0, |l| get(&a.global, &s, &r.k).map_or(0, |v| l.iter().filter(|x| !crate::ini::same_value(&x.1, v)).count())) };
                            let id = Id::unique(("set", &s, &r.k, &cat.id));
                            if let Some(c) = a.setting_row(ui, r, cell, id, names.as_ref(), i == 0) { change = Some((c, s, r.clone())); }
                        }
                        if let Some((c, s, r)) = change { a.change(ui.ctx(), c, s, &r, &cat.scope, false); }
                    });
                    if hit.is_some() {
                        let mut old = IniMap::new();
                        for r in cat.rows.iter().filter(|r| !r.s.is_empty()) {
                            let s = scoped(&cat.scope, &r.s);
                            if let Some(v) = self.global.get_mut(&s).and_then(|m| m.remove(&r.k)) { old.entry(s).or_default().insert(r.k.clone(), v); }
                        }
                        self.save_global();
                        self.offer(ui.ctx(), format!("{}: games use their own settings now.", cat.title), false, "Undo", Act::PutKeys(old));
                    }
                }
                if tab.id == "portbox" { self.portbox_cards(ui); }
            });
        });
        // The list marks the card at the top; at the bottom, the last one, though it cannot scroll up there.
        let end = out.state.unclamped_offset().y > 0.0 && out.state.unclamped_offset().y + out.inner_rect.height() >= out.content_size.y - 4.0;
        let now = if end { self.cards.last() } else { self.cards.iter().take_while(|c| c.1 <= area.top() + 40.0).last() };
        let now = now.or(self.cards.first()).map(|c| c.0.clone()).unwrap_or_default();
        if now != self.card_now { self.card_now = now; ui.ctx().request_repaint(); }
    }
    /// `s`: the section as stored, with its scope.
    fn change(&mut self, ctx: &Context, c: Change, s: String, r: &Row, scope: &str, drawer: bool) {
        let v = match c {
            Change::Capture => {
                let none = if !r.none.is_empty() { r.none.clone() } else if r.kind == "key" { "0".into() } else { "none".into() };
                let pad = r.pad.clone().map(|mut p| { p.s = scoped(scope, &p.s); p });
                crate::keys::take();
                self.capture = Some(Capture { label: r.label.clone(), s, k: r.k.clone(), none, kind: r.kind.clone(), pad, drawer, held: None, note: String::new() });
                crate::keys::CAPTURING.store(true, std::sync::atomic::Ordering::Relaxed);
                ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) });
                return;
            }
            Change::Keeps => { self.acts.push(Act::ShowKept { scope: scope.into(), s: r.s.clone(), k: r.k.clone(), label: r.label.clone() }); return }
            Change::Set(v) => Some(v),
            Change::Clear => None,
        };
        if drawer { return self.set_own(ctx, &s, &r.k, v) }
        match v {
            Some(v) => { self.global.entry(s).or_default().insert(r.k.clone(), v); }
            None => { if let Some(m) = self.global.get_mut(&s) { m.remove(&r.k); } }
        }
        self.save_global();
    }
    /// Changes one of the open game's own settings, in its settings.ini.
    pub fn set_own(&mut self, ctx: &Context, s: &str, k: &str, v: Option<String>) {
        let Some(g) = self.drawer.and_then(|i| self.lib.games.get(i)) else { return };
        let values = IniMap::from([(s.to_string(), BTreeMap::from([(k.to_string(), v.clone().unwrap_or_default())]).into_iter().collect())]);
        match crate::core::set_game_settings(&self.state, g.id.clone(), values) {
            Err(e) => self.say(ctx, e, true),
            Ok(()) => { self.rev += 1; match v {
                Some(v) => for m in [&mut self.drawer_cfg, &mut self.drawer_own] { m.entry(s.into()).or_default().insert(k.into(), v.clone()); },
                None => for m in [&mut self.drawer_cfg, &mut self.drawer_own] { if let Some(m) = m.get_mut(s) { m.remove(k); } },
            } }
        }
    }

    /// A card whose head folds it, with buttons on the head; gives the button clicked.
    fn fold_card(&mut self, ui: &mut Ui, id: &str, title: &str, head: &[(&str, u8)], body: impl FnOnce(&mut App, &mut Ui)) -> Option<usize> {
        let t = self.t;
        card(ui, t, |ui| {
            let (b, q) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
            let q = ui.interact(b, fold_id(id), press(ui)).union(q);
            if std::mem::take(&mut self.want_card) { ui.memory_mut(|m| m.request_focus(fold_id(id))); }
            ring(ui, ui.painter(), t, &q, b.shrink(3.0));
            self.cards.push((id.into(), b.top()));
            if self.jump.as_deref() == Some(id) { self.jump = None; ui.scroll_to_rect(b.translate(vec2(0.0, -22.0)), Some(Align::TOP)); }
            let shut = self.folded.contains(id);
            let fold = q.on_hover_cursor(CursorIcon::PointingHand);
            icon(ui.painter(), if shut { RIGHT } else { DOWN }, b.right_center() - vec2(30.0, 0.0), 18.0, if fold.hovered() { Color32::WHITE } else { t.text3 });
            // Buttons, right to left before the arrow.
            let mut hit = None;
            let mut x = b.right() - 52.0;
            for (i, (label, kind)) in head.iter().enumerate().rev() {
                let w = btn_width(ui, label, 30.0);
                x -= w;
                if W::new(ui, t).btn(pos2(x, b.center().y - 15.0), 30.0, Id::unique((id, i)), None, label, *kind).0.clicked() { hit = Some(i); }
                x -= 8.0;
            }
            text(ui.painter(), b.left_center() + vec2(22.0, 0.0), Align2::LEFT_CENTER, &title.to_uppercase(), HEAD, 14.0, 1.8, t.text, x - b.left() - 30.0);
            if fold.clicked() { if shut { self.folded.remove(id); } else { self.folded.insert(id.into()); } }
            if !shut {
                ui.painter().hline(b.x_range().shrink(1.0), b.bottom(), Stroke::new(1.0, t.line));
                ui.add_space(4.0);
                body(self, ui);
                ui.add_space(4.0);
            }
            hit
        })
    }

    /// A row for one of PortBox's own choices; gives the value chosen.
    fn own_row(&self, ui: &mut Ui, r: Row, v: &str) -> Option<String> {
        let v = v.to_string();
        let cell = Cell { own: Some(&v), over: None, global: false, kept: v != r.def, keeps: 0 };
        match self.setting_row(ui, &r, cell, Id::unique(("pb", &r.k)), None, false) { Some(Change::Set(v)) => Some(v), Some(Change::Clear) => Some(r.def), _ => None }
    }

    fn portbox_cards(&mut self, ui: &mut Ui) {
        let t = self.t;
        let hit = self.fold_card(ui, "card-launcher-folders", "Ports & Games", &[("Add ports…", 1), ("Add PC game…", 0)], |a, ui| {
            note(ui, "Ports folders are searched for ports, and each port goes to its category by its program (NeoGeoPort.exe → Neo Geo, NesPort.exe → Nintendo NES, CPS1/CPS2/Cps3Port.exe → Capcom CPS). A recompiler project, its .local\\ports, a folder of ports cleaned by Clean-Ports.ps1, or a folder of such folders all work. A game folder is added on its own. Dropping folders on the window adds them too.", t);
            let mut acts = Vec::new();
            let fam = |id: &str| a.lib.games.iter().find(|g| g.family == id).map_or(id.to_string(), |g| g.family_name.clone());
            // At the top while there is something to give back; the lists below can be long.
            let histories = |ui: &mut Ui, a: &App, acts: &mut Vec<Act>| {
                heading(ui, "Histories of ports that are not here now", t);
                let (n, sure) = (a.lib.old.len(), a.lib.sure.len());
                if n == 0 { empty(ui, "None.", t); } else {
                    let name = match n { 1 => "1 port's favorite, play time or details".to_string(), n => format!("{n} ports' favorites, play times or details") };
                    let sub = match sure { 0 => "Kept in case their folders come back. A game's panel offers one with a like title.".to_string(), 1 => "1 is surely of a game that is here under another folder name".into(), k => format!("{k} are surely of games that are here under other folder names") };
                    if list_row(ui, t, ("old", 0), &name, &sub, false, &[], &[], (sure > 0).then_some("Give them back…")).is_some() { acts.push(Act::AskTakeOver(a.lib.sure.clone())); }
                }
            };
            if !a.lib.sure.is_empty() { histories(ui, a, &mut acts); }
            let lost = a.lib.folders.iter().filter(|f| !f.found).count();
            let open = list_head(ui, t, &mut a.folded, "folders", "Ports folders", a.lib.folders.len(), (lost, "not found"));
            for (i, f) in a.lib.folders.iter().enumerate().filter(|_| open) {
                let tags = f.counts.iter().map(|(id, n)| format!("{n} {}", fam(id))).collect::<Vec<_>>();
                let sub = if !f.found { "Not found" } else if f.counts.is_empty() { "No ports in it" } else { "" };
                match list_row(ui, t, ("folder", i), &f.path, sub, !f.found, &tags, &[if f.found { (FOLDER, "Open") } else { (SEARCH, "Find it at its new place, and what lay beside it") }, (CLOSE, "Remove from PortBox (the folder stays)")], None) {
                    Some(0) => acts.push(if f.found { Act::OpenPath(f.path.clone()) } else { Act::FindFolder(f.path.clone()) }), Some(_) => acts.push(Act::RemovePath(f.path.clone())), None => {}
                }
            }
            if a.lib.folders.is_empty() { empty(ui, "None yet.", t); }
            let here: HashSet<String> = a.lib.games.iter().filter(|g| g.added).map(|g| g.dir.to_lowercase()).collect();
            let lost = a.lib.added.iter().filter(|p| !here.contains(&p.to_lowercase())).count();
            let open = list_head(ui, t, &mut a.folded, "added", "Games added on their own", a.lib.added.len(), (lost, "not found"));
            // Those that are gone come first: they are what one looks for here.
            let mut rows: Vec<_> = a.lib.added.iter().enumerate().filter(|_| open).collect();
            rows.sort_by_key(|x| here.contains(&x.1.to_lowercase()));
            for (i, path) in rows {
                let g = a.lib.games.iter().find(|g| g.added && g.dir.eq_ignore_ascii_case(path));
                let tags = g.map(|g| vec![g.family_name.clone()]).unwrap_or_default();
                if list_row(ui, t, ("added", i), g.map_or(path, |g| &g.title), if g.is_some() { path } else { "Not found" }, g.is_none(), &tags, &[(CLOSE, "Remove from PortBox (the folder stays)")], None).is_some() {
                    acts.push(Act::RemovePath(path.clone()));
                }
            }
            if a.lib.added.is_empty() { empty(ui, "None.", t); }
            let open = list_head(ui, t, &mut a.folded, "removed", "Removed from PortBox", a.lib.removed.len(), (0, ""));
            for (i, path) in a.lib.removed.iter().enumerate().filter(|_| open) {
                let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
                if list_row(ui, t, ("removed", i), name, path, false, &[], &[], Some("Restore")).is_some() { acts.push(Act::Restore(path.clone())); }
            }
            if a.lib.removed.is_empty() { empty(ui, "None. A game removed with its gear panel's Remove from PortBox is listed here.", t); }
            let pc = || a.lib.games.iter().filter(|g| g.family == "pc");
            let n = pc().count();
            let open = list_head(ui, t, &mut a.folded, "pc", "PC games", n, (pc().filter(|g| g.missing).count(), "missing"));
            let mut rows: Vec<_> = pc().filter(|_| open).collect();
            rows.sort_by_key(|g| !g.missing);
            for g in rows {
                let gone = if g.missing { vec!["Missing".to_string()] } else { vec![] };
                let x = (CLOSE, "Remove from PortBox (the program stays)");
                let icons = if g.missing { vec![(SEARCH, "Find it…"), x] } else { vec![x] };
                match list_row(ui, t, ("pc", &g.id), &g.title, &g.program, g.missing, &gone, &icons, None) {
                    Some(0) if g.missing => acts.push(Act::FindPc(g.id.clone())), Some(_) => acts.push(Act::RemovePc(g.id.clone())), None => {}
                }
            }
            if n == 0 { empty(ui, "None. Add any game's program or shortcut: it goes to the PC Ports category.", t); }
            if a.lib.sure.is_empty() { histories(ui, a, &mut acts); }
            heading(ui, "Data", t);
            if list_row(ui, t, ("data", 0), &a.lib.data_dir, "global.ini, favorites and play times, title screens you chose", false, &[], &[], Some("Open")).is_some() { acts.push(Act::OpenData); }
            a.acts.append(&mut acts);
        });
        match hit { Some(0) => self.acts.push(Act::AddFolder), Some(_) => self.acts.push(Act::AddExe), None => {} }
        self.fold_card(ui, "card-launcher-tabs", "Categories", &[], |a, ui| {
            note(ui, "The order of the categories along the top (and here): drag one along the top, or use the arrows. A category switched off is hidden. All Games and your collections are among them; a collection is made with the pencil in the library, or in a game's panel. It is saved as tab_order in data\\portbox.json. Settings stays last.", t);
            let n = a.lib.machines.len();
            let mut swap = None;
            let mut hid = false;
            let mut acts = Vec::new();
            for i in 0..n {
                let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
                ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1));
                let m = &mut a.lib.machines[i];
                let mut w = W::new(ui, t);
                let e = text(&w.p, b.left_center() + vec2(22.0, 0.0), Align2::LEFT_CENTER, &m.name, UI, 14.0, 0.0, t.text, 300.0);
                text(&w.p, pos2(e.right() + 10.0, b.center().y), Align2::LEFT_CENTER, &if m.boards.is_empty() { format!("{} games", m.count) } else { format!("{} games · {}", m.count, m.boards.iter().map(|b| b.1.as_str()).collect::<Vec<_>>().join(", ")) }, UI, 12.0, 0.0, t.text3, b.right() - e.right() - 244.0);
                let x = b.right() - 22.0;
                if w.switch(Rect::from_center_size(pos2(x - 22.0, b.center().y), vec2(44.0, 24.0)), Id::unique(("show", &m.id)), !m.hidden) { m.hidden = !m.hidden; hid = true; }
                let at = |k: f32| Rect::from_center_size(pos2(x - k, b.center().y), Vec2::splat(30.0));
                if i + 1 < n && w.icon_btn(at(72.0), Id::unique(("dn", i)), DOWN, 18.0, false, "Later") { swap = Some((i, i + 1)); }
                if i > 0 && w.icon_btn(at(106.0), Id::unique(("up", i)), UP, 18.0, false, "Earlier") { swap = Some((i, i - 1)); }
                if w.icon_btn(at(140.0), Id::unique(("ren", &m.id)), PENCIL, 16.0, false, "Rename…") { acts.push(Act::Rename(m.id.clone())); }
                if let Some(n) = m.id.strip_prefix(crate::core::COLLECTION) {
                    if w.icon_btn(at(174.0), Id::unique(("drop", &m.id)), CLOSE, 16.0, false, "Remove the collection (its games stay)") { acts.push(Act::DropCollection(n.into())); }
                }
            }
            if let Some((i, j)) = swap { a.lib.machines.swap(i, j); }
            if hid || swap.is_some() { a.acts.push(Act::SaveTabs); }
            a.acts.append(&mut acts);
        });
        self.fold_card(ui, "card-appearance", "Appearance", &[], |a, ui| {
            note(ui, "PortBox's colours. Obsidian, Cobalt, Emerald, Amber and Crimson are the palettes of SuperWonders' overlay; Gold and Silver are PortBox's own. The choice is kept as theme in data\\portbox.json; the choices below as play_button_opacity, image_fill and text_size.", t);
            let wd = ui.available_width() - 44.0;
            let cols = ((wd + 16.0) / 206.0).floor().max(1.0);
            let cw = (wd - 16.0 * (cols - 1.0)) / cols;
            let all = theme::all();
            let rows = (all.len() as f32 / cols).ceil();
            let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), rows * 148.0 + 24.0), Sense::hover());
            for (i, s) in all.into_iter().enumerate() {
                let (cx, cy) = (i as f32 % cols, (i as f32 / cols).floor());
                let r = Rect::from_min_size(b.min + vec2(22.0 + cx * (cw + 16.0), 18.0 + cy * 148.0), vec2(cw, 132.0));
                let q = ui.interact(r, Id::unique(("theme", s.name)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let on = s.name == a.t.name;
                let p = ui.painter();
                if on { shadow(p, r, 8, 0, 18, alpha(t.accent, 0.35)); }
                p.rect_filled(r, 8, t.panel);
                let pic = r.with_max_y(r.top() + 92.0);
                let top = CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 };
                p.rect_filled(pic, top, s.bg);
                p.rect_filled(pic.with_max_y(r.top() + 22.0), top, s.bar_top);
                p.rect_stroke(Rect::from_center_size(r.min + vec2(15.0, 11.0), Vec2::splat(10.0)), 3, Stroke::new(2.0, s.accent), StrokeKind::Inside);
                for k in 0..3 { p.rect_filled(Rect::from_min_size(r.min + vec2(28.0 + 32.0 * k as f32, 9.0), vec2(26.0, 4.0)), 2, if k == 0 { s.text } else { s.text3 }); }
                p.rect_filled(Rect::from_min_size(r.min + vec2(29.0, 15.0), vec2(24.0, 2.0)), 1, s.accent);
                let tw = (cw - 32.0) / 3.0;
                for k in 0..3 {
                    let c = Rect::from_min_size(r.min + vec2(9.0 + k as f32 * (tw + 7.0), 32.0), vec2(tw, 50.0));
                    if k == 0 { p.rect_filled(c.expand(2.0), 4, s.accent); }
                    p.rect_filled(c, 3, s.panel);
                }
                p.circle_filled(pos2(r.left() + 19.0, r.bottom() - 20.0), 5.0, s.accent);
                text(p, pos2(r.left() + 32.0, r.bottom() - 20.0), Align2::LEFT_CENTER, &s.name.to_uppercase(), HEAD, 13.0, 1.0, t.text, 120.0);
                if on { text(p, pos2(r.right() - 12.0, r.bottom() - 20.0), Align2::RIGHT_CENTER, "IN USE", HEAD, 10.5, 1.2, t.accent2, 99.0); }
                p.rect_stroke(r, 8, Stroke::new(2.0, if on { t.accent } else if q.hovered() { t.raise4 } else { t.raise3 }), StrokeKind::Inside);
                if q.clicked() { a.acts.push(Act::Theme(s.name.into())); }
            }
            play_opacity_row(a, ui, t);
            let o = |v: &str, l: &str| (v.to_string(), l.to_string());
            let mut opts = vec![o("#000000", "Black"), o("#1e1e1e", "Dark gray"), o("gray", "Gray"), o("white", "White"), o("blur", "The picture, blurred")];
            let (fill, size) = (a.lib.image_fill.trim().to_lowercase(), a.lib.text_size.max(70));
            let fill = match fill.as_str() { "black" | "#000" | "" => "#000000".to_string(), _ => fill };
            if !opts.iter().any(|x| x.0 == fill) { opts.push((fill.clone(), fill.clone())); } // one written into the file
            let row = Row { k: "image_fill".into(), label: "Beside a title screen".into(), hint: "What fills a tile where its picture is narrower or lower.".into(), kind: "select".into(), def: "#000000".into(), opts, ..Default::default() };
            if let Some(v) = a.own_row(ui, row, &fill) { a.acts.push(Act::Looks(v, size)); }
            let row = Row { k: "text_size".into(), label: "Text size".into(), hint: "PortBox's text and controls. No larger than its window has room for.".into(), kind: "range".into(), def: "100".into(), min: 80.0, max: 200.0, step: 10.0, unit: "%".into(), ..Default::default() };
            if let Some(v) = a.own_row(ui, row, &size.to_string()) { a.acts.push(Act::Looks(a.lib.image_fill.clone(), v.parse().unwrap_or(100))); }
        });
        let hit = self.fold_card(ui, "card-data", "Import / Export", &[("Export…", 1), ("Import…", 0)], |a, ui| {
            note(ui, "One **.zip** holds all of PortBox's data: its ports folders and games (portbox.json: PC games, removed games, category order, theme, play button and picture settings), favorites and play times (library.json), Settings (global.ini), every title screen the library shows, wherever it is kept, and the library's view choices (grouping, sorting, tile size). **Import** replaces all of it; what was there is first kept in **data\\backups\\**, and all title screens go to the common folder, **data\\titlescreens\\**. Folders are kept as paths. On another PC they are looked for around PortBox as they lay around it before; one not found there can be shown under Ports & Games. Saves are not in it: back them up below.", t);
            heading(ui, "Saves", t);
            let mut acts = Vec::new();
            if list_row(ui, t, ("saves", 0), "Back up every port's saves", "Their saves and save states, in one .zip. PC games keep theirs at places of their own.", false, &[], &[], Some("Back up…")).is_some() { acts.push(Act::BackUp(None)); }
            if list_row(ui, t, ("saves", 1), "Put saves back from a backup", "What they replace is first kept in data\\backups\\.", false, &[], &[], Some("Put back…")).is_some() { acts.push(Act::PutBack(None)); }
            a.acts.append(&mut acts);
            heading(ui, "Daily copies", t);
            empty(ui, "Made the first time PortBox reads its library each day; the last ten days are kept. Without title screens.", t);
            let mut back = None;
            for d in &a.lib.dailies {
                if list_row(ui, t, ("daily", d), d, "", false, &[], &[], Some("Go back…")).is_some() { back = Some(d.clone()); }
            }
            if let Some(d) = back { a.acts.push(Act::AskBack(d)); }
        });
        match hit { Some(0) => self.acts.push(Act::Export), Some(_) => self.acts.push(Act::AskImport), None => {} }
    }

    // -------------------------------------------------------------------------------------------- a game's panel
    pub fn drawer_view(&mut self, ctx: &Context, r: Rect) {
        let a = ctx.animate_bool_with_time_and_easing(Id::unique("drawer-a"), self.drawer_open, 0.25, emath::easing::cubic_out);
        let Some(gi) = self.drawer else { return };
        if a <= 0.0 { return }
        let t = self.t;
        if self.view == "settings" { return }
        Area::new(Id::unique("veil")).order(Order::Middle).fixed_pos(r.min).constrain(false).show(ctx, |ui| {
            let q = ui.allocate_rect(r, Sense::CLICK);
            ui.painter().rect_filled(r, 0, Color32::from_black_alpha((140.0 * a) as u8));
            if q.clicked() { self.acts.push(Act::CloseDrawer); }
        });
        let wd = 640f32.min(r.width() * 0.92);
        let d = Rect::from_min_size(pos2(r.right() - wd * a, r.top()), vec2(wd, r.height()));
        let g = self.lib.games[gi].clone();
        Area::new(Id::unique("drawer")).order(Order::Foreground).fixed_pos(d.min).constrain(false).show(ctx, |ui| {
            ui.set_clip_rect(r);
            ui.allocate_rect(d, Sense::CLICK);
            let p = ui.painter().clone();
            shadow(&p, d, 0, 0, 40, Color32::from_black_alpha(128));
            p.rect_filled(d, 0, t.bg2);
            p.vline(d.left(), d.y_range(), Stroke::new(1.0, Color32::BLACK));
            let hero = d.with_max_y(d.top() + (wd * 168.0 / 320.0).min(d.height() * 0.45));
            p.rect_filled(hero, 0, Color32::BLACK);
            let blur = self.lib.image_fill.trim().eq_ignore_ascii_case("blur");
            if let Some(pic) = g.image_path.as_ref().and_then(|x| self.pics.get(x)) { shot(&p, pic, hero, CornerRadius::ZERO, blur, 1.0); }
            vgrad(&p, hero.with_min_y(hero.top() + hero.height() * 0.55), Color32::TRANSPARENT, t.bg2);
            let body = d.with_min_y(hero.bottom() - 34.0);
            let mut c = ui.new_child(UiBuilder::new().id_salt("dbody").max_rect(body));
            c.set_clip_rect(body.intersect(r));
            { let mut sa = ScrollArea::vertical().id_salt("dscroll").auto_shrink(false);
            if std::mem::take(&mut self.drawer_top) { sa = sa.vertical_scroll_offset(0.0); }
            sa.show(&mut c, |ui| {
                Frame::new().inner_margin(Margin { left: 28, right: 20, top: 0, bottom: 40 }).show(ui, |ui| self.drawer_body(ui, gi, &g));
            }); }
            let x = Rect::from_min_size(pos2(d.right() - 46.0, d.top() + 10.0), Vec2::splat(36.0));
            ui.painter().rect_filled(x, 6, Color32::from_black_alpha(153));
            if W::new(ui, t).icon_btn(x, Id::unique("d-close"), CLOSE, 18.0, false, "Close") { self.acts.push(Act::CloseDrawer); }
        });
    }

    fn drawer_body(&mut self, ui: &mut Ui, gi: usize, g: &crate::core::Game) {
        let t = self.t;
        let wd = ui.available_width();
        let line = |ui: &mut Ui, h: f32| ui.allocate_exact_size(vec2(wd, h), Sense::hover()).0;
        let b = line(ui, 34.0);
        text(ui.painter(), b.left_center(), Align2::LEFT_CENTER, &g.title, HEAD, 26.0, 0.3, t.text, wd);
        let b = line(ui, 24.0);
        let sub = if g.full_title != g.title { g.full_title.as_str() } else { known(&g.developer) };
        text(ui.painter(), b.left_center(), Align2::LEFT_CENTER, sub, UI, 13.0, 0.0, t.text3, wd);
        ui.add_space(10.0);
        // Chips
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.horizontal_wrapped(|ui| {
                // A PC game has one platform, the one its form edits; it has no developer beside it.
                let dev = if g.family == "pc" { "" } else { known(&g.developer) };
                for (k, v) in [("Category", g.tab_name.as_str()), ("Original Platform", g.platform.as_str()), ("Year", &g.year), ("Developer", dev), ("Genre", known(&g.genre)), ("Set", &g.set)] {
                    if v.is_empty() { continue }
                    let mut job = text::LayoutJob::simple_singleline(format!("{k} "), font(UI, 12.0), t.text2);
                    job.append(v, 0.0, TextFormat::simple(font(SEMI, 12.0), Color32::from_gray(221)));
                    let gal = ui.painter().layout_job(job);
                    let (b, _) = ui.allocate_exact_size(gal.size() + vec2(22.0, 9.0), Sense::hover());
                    ui.painter().rect(b, 14, t.panel2, Stroke::new(1.0, t.raise3), StrokeKind::Inside);
                    ui.painter().galley(b.center() - gal.size() / 2.0, gal, t.text2);
                }
            });
        });
        ui.add_space(16.0);
        // Buttons, in rows
        let fav = if g.stats.favorite { "Favorite" } else { "Add to favorites" };
        let star = Some(if g.stats.favorite { STAR } else { STAR_O });
        let pc = g.family == "pc";
        let mut btns: Vec<(&str, Option<&'static str>, &str, u8)> = vec![if g.running { ("close", None, "Close game…", 2) } else if g.missing { ("play", Some(SEARCH), "Find it…", 1) } else { ("play", Some(PLAY), "Play", 1) }, ("fav", star, fav, 0), ("folder", None, "Open folder", 0)];
        if g.has_log { btns.push(("log", None, "Open log", 0)); }
        btns.extend([("image", None, "Title screen…", 0), ("platform", None, "Category…", 0), ("collection", None, "Collections…", 0)]);
        if !pc { btns.push(("saves", None, "Saves…", 0)); }
        if !g.missing { btns.push(("shortcut", None, "Make a shortcut…", 0)); }
        btns.push(if pc { ("several", None, "Edit several…", 0) } else { ("edit", None, "Edit details…", 0) });
        btns.push(("remove", None, "Remove from PortBox", 2));
        // Only a port: what folder is a PC game's, PortBox does not know.
        if !pc && !g.running { btns.push(("delete", None, "Delete files…", 2)); }
        let start = ui.cursor().min;
        let mut at = start;
        for (id, ic, l, k) in btns {
            let est = l.chars().count() as f32 * 9.6 + 36.0 + if ic.is_some() { 24.0 } else { 0.0 };
            if at.x + est > start.x + wd { at = pos2(start.x, at.y + 46.0); }
            let (q, w) = W::new(ui, t).btn(at, 36.0, Id::unique(("d-btn", id)), ic, l, k);
            at.x += w + 10.0;
            if std::mem::take(&mut self.want_panel) { q.request_focus(); }
            match id {
                "platform" => self.platform_menu(&q, g),
                "collection" => self.collection_menu(&q, &HashSet::from([g.id.clone()]), None),
                "saves" => {
                    opens(&q, 1);
                    Popup::menu(&q).gap(6.0).width(270.0).frame(pop_frame(t)).show(|ui| {
                        if pop_item(ui, t, 260.0, "Open saves folder", "", false) { self.acts.push(Act::OpenSaves(g.id.clone())); }
                        if pop_item(ui, t, 260.0, "Back up…", "Its saves and save states, in a .zip", false) { self.acts.push(Act::BackUp(Some(g.id.clone()))); }
                        if pop_item(ui, t, 260.0, "Put back…", "From a backup; those there now are kept first", false) { self.acts.push(Act::PutBack(Some(g.id.clone()))); }
                    });
                }
                _ => {}
            }
            if q.clicked() {
                match id {
                    "play" => self.acts.push(if g.missing { Act::FindPc(g.id.clone()) } else { Act::Play(gi) }), "shortcut" => self.acts.push(Act::Shortcut(gi)), "close" => self.acts.push(Act::AskClose(gi)), "fav" => self.acts.push(Act::Fav(gi)),
                    "folder" => self.acts.push(Act::OpenGame(gi)), "log" => self.acts.push(Act::OpenLog(g.id.clone())), "image" => self.acts.push(Act::PickImage(gi)),
                    "edit" => self.acts.push(Act::EditOne(gi)),
                    "several" => { self.picked = None; self.acts.push(Act::Pick(gi)) }
                    "remove" => self.acts.push(Act::AskRemove(gi)), "delete" => self.acts.push(Act::AskDelete(gi)), _ => {}
                }
            }
        }
        ui.add_space(at.y + 36.0 - start.y + 18.0);
        // Stats
        let b = line(ui, 42.0);
        let s = &g.stats;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let ago = match (s.last_played, now.saturating_sub(s.last_played)) {
            (0, _) => "Never".into(), (_, 0..90) => "Just now".into(), (_, a @ 90..3600) => format!("{} min ago", (a + 30) / 60),
            (_, a @ 3600..86_400) => format!("{} h ago", (a + 1800) / 3600), (_, a) if a < 129_600 => "Yesterday".into(), (_, a) if a < 60 * 86_400 => format!("{} days ago", (a + 43_200) / 86_400), (_, a) => format!("{} months ago", a / 2_629_800),
        };
        let (h, m) = (s.playtime_secs / 3600, (s.playtime_secs % 3600 + 30) / 60);
        let time = match (s.playtime_secs, h) { (0, _) => "—".into(), (_, 0) => format!("{} min", m.max(1)), _ => format!("{h} h {m} min") };
        for (i, (k, v)) in [("PLAYED", format!("{} time{}", s.play_count, if s.play_count == 1 { "" } else { "s" })), ("LAST PLAYED", ago), ("PLAY TIME", time)].into_iter().enumerate() {
            let x = b.left() + 130.0 * i as f32;
            text(ui.painter(), pos2(x, b.top()), Align2::LEFT_TOP, k, UI, 12.0, 1.0, t.text3, 130.0);
            text(ui.painter(), pos2(x, b.top() + 20.0), Align2::LEFT_TOP, &v, HEAD, 17.0, 0.3, Color32::from_gray(238), 125.0);
        }
        // A history under another name that may be this game's.
        if let Some(o) = self.drawer_old.first().cloned() {
            let b = line(ui, 62.0);
            let r = b.with_min_y(b.top() + 12.0);
            ui.painter().rect(r, 6, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside);
            let l = "Take it over";
            let x = r.right() - 12.0 - btn_width(ui, l, 30.0);
            if W::new(ui, t).btn(pos2(x, r.center().y - 15.0), 30.0, Id::unique("d-old"), None, l, 0).0.clicked() { self.acts.push(Act::AskTakeOver(vec![(o.id.clone(), g.id.clone())])); }
            let said = format!("PortBox has a history of {}, played {} time{}", o.id.split_once('/').map_or(o.id.as_str(), |x| x.1), o.plays, if o.plays == 1 { "" } else { "s" });
            text(ui.painter(), pos2(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, &said, UI, 13.0, 0.0, t.text2, x - r.left() - 26.0);
        }
        ui.add_space(26.0);
        let b = line(ui, 26.0);
        text(ui.painter(), b.left_center(), Align2::LEFT_CENTER, if pc { "PC GAME" } else { "GAME SETTINGS" }, HEAD, 13.0, 2.0, Color32::from_gray(214), wd);
        let at = ui.cursor().min;
        let s = if pc { "PortBox knows only what is here. The game keeps its own settings; PortBox's Settings do not reach it." }
            else { "These are this game's own settings. One changed here or in the game's ESC menu wins over **Settings**; the others follow Settings, whose page is named beside them." };
        let h = para(ui.painter(), at, s, 12.5, t.text3, t.text2, wd);
        ui.add_space(h + 12.0);
        if pc { return self.pc_form(ui, gi, g) }

        // All of its settings at once
        let b = line(ui, 42.0);
        let (q, w) = W::new(ui, t).btn(b.min, 30.0, Id::unique("d-copy"), None, "Copy to other games…", 0);
        opens(&q, 1);
        Popup::menu(&q).gap(6.0).width(290.0).frame(pop_frame(t)).show(|ui| {
            if pop_item(ui, t, 280.0, "Games I pick…", "The settings chosen for this game, as their own", false) { self.acts.push(Act::CopyStart(g.id.clone())); }
            if pop_item(ui, t, 280.0, &format!("Every {} game…", g.family_name), "What else they have chosen stays", false) { self.acts.push(Act::AskCopyAll(g.id.clone())); }
        });
        if W::new(ui, t).btn(pos2(b.left() + w + 8.0, b.top()), 30.0, Id::unique("d-global"), None, "Use Settings for everything…", 0).0.clicked() { self.acts.push(Act::AskUseGlobal(g.id.clone())); }

        let cats = self.schema.game_cats(&g.family, &g.board);
        let names = self.schema.family(&g.family).pad_names.clone();
        if !cats.iter().any(|c| c.id == self.drawer_cat) { self.drawer_cat = "display".into(); }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.horizontal_wrapped(|ui| {
                for c in &cats {
                    let on = c.id == self.drawer_cat;
                    let gal = ui.painter().layout_no_wrap(c.title.replace("Controls — ", ""), font(UI, 12.5), if on { Color32::WHITE } else { t.text2 });
                    let (b, q) = ui.allocate_exact_size(gal.size() + vec2(26.0, 12.0), press(ui));
                    ring(ui, ui.painter(), t, &q, b);
                    ui.painter().rect(b, 15, if on { t.raise1.lerp_to_gamma(t.accent, 0.16) } else { t.raise1 }, Stroke::new(1.0, if on { t.accent } else { t.raise3 }), StrokeKind::Inside);
                    ui.painter().galley(b.center() - gal.size() / 2.0, gal, t.text2);
                    if q.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.drawer_cat = c.id.clone(); }
                }
            });
        });
        ui.add_space(12.0);
        let Some(cat) = cats.iter().find(|c| c.id == self.drawer_cat).or(cats.first()).cloned() else { return };
        let mut change = None;
        card(ui, t, |ui| {
            ui.add_space(4.0);
            for (i, r) in cat.rows.iter().enumerate() {
                let gl = &self.global;
                let over = get(gl, &scoped(&g.family, &r.s), &r.k).map(|v| (v, "Category")).or_else(|| get(gl, &scoped(&cat.scope, &r.s), &r.k).map(|v| (v, "Global")));
                let own = get(&self.drawer_cfg, &r.s, &r.k);
                let kept = crate::core::port_wins(&self.drawer_own, &self.drawer_def, &r.s, &r.k, own.map(String::as_str));
                let cell = Cell { own, over, global: false, kept, keeps: 0 };
                if let Some(c) = self.setting_row(ui, r, cell, Id::unique(("own", &g.id, &r.s, &r.k)), Some(&names), i == 0) { change = Some((c, r.clone())); }
            }
            ui.add_space(4.0);
        });
        if let Some((c, r)) = change { self.change(ui.ctx(), c, r.s.clone(), &r, "", true); }
    }

    fn pc_form(&mut self, ui: &mut Ui, gi: usize, g: &crate::core::Game) {
        let t = self.t;
        let mut entered = false;
        card(ui, t, |ui| {
            ui.add_space(4.0);
            for (i, (l, h)) in [("Title", "Empty: the program's folder name"), ("Year", ""), ("Original Platform", ""), ("Genre", "Groups it under Genre"), ("Launch options", "As typed, e.g. -windowed")].into_iter().enumerate() {
                let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), if h.is_empty() { 52.0 } else { 58.0 }), Sense::hover());
                if i > 0 { ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1)); }
                let dy = if h.is_empty() { 0.0 } else { 9.0 };
                text(ui.painter(), b.left_center() + vec2(22.0, -dy), Align2::LEFT_CENTER, l, UI, 14.0, 0.0, t.text, 230.0);
                text(ui.painter(), b.left_center() + vec2(22.0, 10.0), Align2::LEFT_CENTER, h, UI, 12.0, 0.0, t.text3, 230.0);
                let f = Rect::from_min_size(pos2(b.right() - 332.0, b.center().y - 17.0), vec2(310.0, 34.0));
                let q = W::new(ui, t).field(f, Id::unique(("form", i)), &mut self.form[i], "", t.field);
                entered |= q.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            }
            let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
            ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1));
            text(ui.painter(), b.left_center() + vec2(22.0, -9.0), Align2::LEFT_CENTER, "Program", UI, 14.0, 0.0, t.text, 300.0);
            text(ui.painter(), b.left_center() + vec2(22.0, 10.0), Align2::LEFT_CENTER, &g.program, UI, 12.0, 0.0, t.text3, b.width() - 44.0);
            let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
            let mut w = W::new(ui, t);
            let (c1, x) = w.btn(b.min + vec2(22.0, 8.0), 36.0, Id::unique("detect"), None, "Detect original platform", 0);
            let c1 = c1.on_hover_text("Guess it from what lies beside the program: a ROM or disc image, or a console's unpacked folders");
            let (c2, _) = w.btn(b.min + vec2(32.0 + x, 8.0), 36.0, Id::unique("save"), None, "Save", 1);
            if c1.clicked() { self.acts.push(Act::Detect(g.id.clone())); }
            if c2.clicked() || entered { self.acts.push(Act::SavePc(gi)); }
            ui.add_space(4.0);
        });
    }
}
/// Appearance › Play button: how strongly a tile's play button shows under the mouse (play_button_opacity in
/// data\portbox.json), 0-100 % in steps of 5, set when the slider is let go; the small button shows it as it moves.
fn play_opacity_row(a: &mut App, ui: &mut Ui, t: Theme) {
    let def = crate::core::default_play_button_opacity();
    let v = a.lib.play_button_opacity.min(100);
    let (b, q) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    if !near(ui, b) { return }
    if q.contains_pointer() { ui.painter().rect_filled(b.shrink2(vec2(1.0, 0.0)), 0, t.raise1); }
    ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1));
    let cy = b.center().y;
    let mut x = b.right() - 22.0;
    let mut next = |w: f32, h: f32| { x -= w; let r = Rect::from_min_size(pos2(x, cy - h / 2.0), vec2(w, h)); x -= 10.0; r };
    let mut w = W::new(ui, t);
    let rb = next(30.0, 30.0);
    if v != def && w.icon_btn(rb, Id::unique("pb-play-opacity-reset"), RESET, 15.0, false, &format!("Back to the default ({def}%)")) {
        a.acts.push(Act::PlayOpacity(def));
    }
    let o = next(64.0, 30.0);
    let s = w.slider(next(180.0, 30.0), Id::unique("pb-play-opacity"), v as f32 / 100.0, 0.05);
    let nv = s.map(|(f, done)| ((((f * 100.0) / 5.0).round() * 5.0).clamp(0.0, 100.0) as u8, done));
    let shown = nv.map_or(v, |n| n.0);
    text(&w.p, o.right_center(), Align2::RIGHT_CENTER, &format!("{shown}%"), UI, 14.0, 0.0, t.text2, 80.0);
    // The button as a tile shows it, at the chosen strength.
    let pv = next(32.0, 32.0);
    let mut d = w.p.clone();
    d.multiply_opacity(shown as f32 / 100.0);
    d.circle_filled(pv.center(), 15.0, t.accent);
    icon(&d, PLAY, pv.center() + vec2(1.0, 0.0), 15.0, t.deep);
    let lw = x - b.left() - 28.0;
    text(&w.p, pos2(b.left() + 22.0, cy - 9.0), Align2::LEFT_CENTER, "Play button opacity", UI, 14.0, 0.0, t.text, lw);
    text(&w.p, pos2(b.left() + 22.0, cy + 10.0), Align2::LEFT_CENTER, "How strongly the play button shows on a tile under the mouse.", UI, 12.0, 0.0, t.text3, lw);
    if let Some((n, true)) = nv {
        if n != v { a.acts.push(Act::PlayOpacity(n)); }
    }
}

/// On screen or just beyond it, where the focus may go next.
fn near(ui: &Ui, b: Rect) -> bool { ui.clip_rect().expand2(vec2(0.0, 500.0)).intersects(b) }
/// A card's head, as the keyboard's focus knows it.
pub fn fold_id(card: &str) -> Id { Id::unique(("fold", card)) }

fn note(ui: &mut Ui, s: &str, t: Theme) {
    let at = ui.cursor().min + vec2(22.0, 12.0);
    let h = para(ui.painter(), at, s, 14.0, t.text2, Color32::WHITE, ui.available_width() - 44.0);
    ui.add_space(h + 24.0);
}

fn heading(ui: &mut Ui, s: &str, t: Theme) {
    let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    text(ui.painter(), pos2(b.left() + 22.0, b.bottom() - 6.0), Align2::LEFT_BOTTOM, &s.to_uppercase(), HEAD, 12.0, 1.8, t.text3, b.width());
}
/// A list longer than this starts folded.
const LONG: usize = 12;
/// Whether a list is folded: as the player left it, or else when it is long.
fn list_shut(folded: &HashSet<String>, id: &str, n: usize) -> bool {
    folded.contains(&format!("list-{id}")) || n > LONG && !folded.contains(&format!("list-{id}-open"))
}
fn fold_list(folded: &mut HashSet<String>, id: &str, shut: bool) {
    let (mine, other) = (format!("list-{id}"), format!("list-{id}-open"));
    let (add, drop) = if shut { (mine, other) } else { (other, mine) };
    folded.remove(&drop);
    folded.insert(add);
}
/// The heading of a list, with how many are in it and how many of those are gone; a click folds the list. Gives whether it is open.
fn list_head(ui: &mut Ui, t: Theme, folded: &mut HashSet<String>, id: &str, title: &str, n: usize, (lost, what): (usize, &str)) -> bool {
    if n == 0 { heading(ui, title, t); return true; }
    let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let q = ui.interact(b, Id::unique(("list", id)), press(ui)).on_hover_cursor(CursorIcon::PointingHand);
    ring(ui, ui.painter(), t, &q, b.shrink2(vec2(8.0, 4.0)));
    if q.clicked() { let shut = list_shut(folded, id, n); fold_list(folded, id, !shut); }
    let shut = list_shut(folded, id, n);
    let (p, y) = (ui.painter(), b.bottom() - 6.0);
    let e = text(p, pos2(b.left() + 22.0, y), Align2::LEFT_BOTTOM, &title.to_uppercase(), HEAD, 12.0, 1.8, if q.hovered() { Color32::WHITE } else { t.text3 }, b.width() - 200.0);
    let e = text(p, pos2(e.right() + 10.0, y), Align2::LEFT_BOTTOM, &n.to_string(), HEAD, 12.0, 0.5, t.text2, 60.0);
    if lost > 0 { text(p, pos2(e.right() + 10.0, y), Align2::LEFT_BOTTOM, &format!("{lost} {what}"), UI, 12.0, 0.0, t.accent, 120.0); }
    icon(p, if shut { RIGHT } else { DOWN }, pos2(b.right() - 30.0, b.bottom() - 13.0), 18.0, if q.hovered() { Color32::WHITE } else { t.text3 });
    !shut
}
fn empty(ui: &mut Ui, s: &str, t: Theme) {
    let (b, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    text(ui.painter(), b.left_center() + vec2(22.0, 0.0), Align2::LEFT_CENTER, s, UI, 12.5, 0.0, t.text3, b.width() - 44.0);
}
pub fn btn_width(ui: &Ui, label: &str, h: f32) -> f32 {
    let (size, pad) = if h < 34.0 { (11.5, 12.0) } else { (13.0, 18.0) };
    let mut f = TextFormat::simple(font(HEAD, size), Color32::WHITE);
    f.extra_letter_spacing = 1.2;
    ui.painter().layout_job(text::LayoutJob::single_section(label.to_uppercase(), f)).size().x + pad * 2.0
}
/// A line of a list: a name over a path, tags, then icon buttons or one button with a word. Gives which was clicked.
fn list_row(ui: &mut Ui, t: Theme, id: impl std::hash::Hash + std::fmt::Debug, name: &str, sub: &str, bad: bool, tags: &[String], icons: &[(&'static str, &str)], word: Option<&str>) -> Option<usize> {
    let id = Id::unique(("list", &id));
    let (b, q) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    if !near(ui, b) { return None }
    ui.painter().hline(b.x_range().shrink(1.0), b.top(), Stroke::new(1.0, t.raise1));
    let mut hit = None;
    let mut x = b.right() - 18.0;
    for (i, (ic, tip)) in icons.iter().enumerate().rev() {
        x -= 30.0;
        if W::new(ui, t).icon_btn(Rect::from_min_size(pos2(x, b.center().y - 15.0), Vec2::splat(30.0)), id.with(i), ic, 16.0, false, tip) { hit = Some(i); }
        x -= 4.0;
    }
    if let Some(l) = word {
        x -= btn_width(ui, l, 30.0);
        if W::new(ui, t).btn(pos2(x, b.center().y - 15.0), 30.0, id.with("word"), None, l, 0).0.clicked() { hit = Some(0); }
        x -= 10.0;
    }
    for tag in tags.iter().rev() {
        let g = ui.painter().layout_no_wrap(tag.clone(), font(UI, 11.5), t.text2);
        let r = Rect::from_min_size(pos2(x - g.size().x - 18.0, b.center().y - 10.0), vec2(g.size().x + 18.0, 20.0));
        ui.painter().rect(r, 10, t.panel2, Stroke::new(1.0, t.raise3), StrokeKind::Inside);
        ui.painter().galley(r.center() - g.size() / 2.0, g, t.text2);
        x = r.left() - 6.0;
    }
    let (col, w) = (if bad { Color32::from_rgb(229, 72, 77) } else { t.text }, x - b.left() - 34.0);
    let dy = if sub.is_empty() { 0.0 } else { 9.0 };
    text(ui.painter(), b.left_center() + vec2(22.0, -dy), Align2::LEFT_CENTER, name, UI, 14.0, 0.0, col, w);
    if !sub.is_empty() { text(ui.painter(), b.left_center() + vec2(22.0, 10.0), Align2::LEFT_CENTER, sub, UI, 12.0, 0.0, t.text3, w); }
    q.on_hover_text(if sub.is_empty() || sub == "Not found" { name } else { sub });
    hit
}

impl App {
    /// A game's Category… button: show it under another tab (another platform's, PC Ports, or a new one), or back under
    /// its own platform's. Only the tab changes; its settings stay its platform's.
    fn platform_menu(&mut self, q: &Response, g: &crate::core::Game) {
        let t = self.t;
        opens(q, 1);
        let mut tabs: Vec<(String, String)> = self.lib.machines.iter().filter(|m| !m.id.starts_with('*') && m.id != g.tab && m.id != g.family).map(|m| (m.id.clone(), m.name.clone())).collect();
        if g.tab != "pc" && g.family != "pc" && !tabs.iter().any(|x| x.0 == "pc") { tabs.push(("pc".into(), "PC Ports".into())); }
        if q.clicked() { self.new_tab = None; }
        Popup::menu(q).gap(6.0).width(260.0).frame(pop_frame(t)).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let (b, _) = ui.allocate_exact_size(vec2(250.0, 26.0), Sense::hover());
            text(ui.painter(), b.left_center() + vec2(9.0, 0.0), Align2::LEFT_CENTER, &format!("Show {} in", g.title).to_uppercase(), UI, 11.5, 0.5, t.text3, 236.0);
            let mut to = None;
            if g.tab != g.family && pop_item(ui, t, 250.0, &format!("Back to {}", g.family_name), "Its own category", false) { to = Some((g.family.clone(), None)); }
            for (id, name) in tabs { if pop_item(ui, t, 250.0, &name, "", false) { to = Some((id, None)); } }
            if let Some(s) = &mut self.new_tab {
                let (b, _) = ui.allocate_exact_size(vec2(250.0, 42.0), Sense::hover());
                let id = Id::unique("new-tab");
                let e = W::new(ui, t).field(b.shrink(4.0), id, s, "Category name", t.field);
                if e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !s.trim().is_empty() { to = Some((String::new(), Some(s.trim().to_string()))); }
            } else if pop_line(ui, t, 250.0, "New category…", "Named by you", false) {
                self.new_tab = Some(String::new());
                ui.memory_mut(|m| m.request_focus(Id::unique("new-tab")));
            }
            if let Some((tab, name)) = to {
                self.acts.push(Act::Move { id: g.id.clone(), tab, name });
                self.new_tab = None;
                ui.close();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Game, Library, MachineInfo};

    #[test]
    fn settings_tabs() {
        let g = |f: &str, tab: &str| Game { family: f.into(), family_name: f.to_uppercase(), board: f.into(), tab: tab.into(), ..Default::default() };
        let m = |id: &str| MachineInfo { id: id.into(), name: id.to_uppercase(), count: 1, boards: vec![], hidden: false };
        let lib = Library { machines: vec![m("*all"), m("nes"), m("coinop"), m("pc")], games: vec![g("nes", "nes"), g("nes", "coinop"), g("toaplan", "coinop"), g("pc", "pc")], ..Default::default() };
        let schema = crate::schema::Schema::load();
        let secs = sections(&schema, &lib);
        assert_eq!(secs.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["all", "nes", "coinop", "portbox"], "no tab without settings");
        let coin = &secs[2].cats;
        let display = coin.iter().find(|c| c.1 == "card-toaplan-display").unwrap();
        assert_eq!((display.0.scope.as_str(), display.0.title.as_str(), display.2.as_str()), ("toaplan", "TOAPLAN — Display", ""));
        assert!(coin.iter().find(|c| c.1 == "card-nes-display").unwrap().2.contains("**NES**"), "the same settings on two tabs say so");
        // Cards folded before keep folded, wherever their ports are now.
        let old = ["card-coinop-toaplan-display", "card-nes-audio", "card-all-display", "card-intro"].map(String::from);
        assert_eq!(folded_ids(old, &secs), ["card-toaplan-display", "card-nes-audio", "card-all-display", "card-intro"].map(String::from).into());
    }

    #[test]
    fn long_lists_start_folded() {
        let mut f = HashSet::new();
        assert!(!list_shut(&f, "pc", LONG) && list_shut(&f, "pc", LONG + 1));
        // Opened by the player it stays open however long it gets, and folded, folded however short.
        fold_list(&mut f, "pc", false);
        assert!(!list_shut(&f, "pc", 500) && list_shut(&f, "added", 500));
        fold_list(&mut f, "pc", true);
        assert!(list_shut(&f, "pc", 1) && f.len() == 1);
        // It is kept with the folded cards.
        assert_eq!(folded_ids(f.clone(), &[]), f);
    }
}
