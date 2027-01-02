//! The library: groups of title screens, search, sorting, keyboard.
use crate::gfx::{self, *};
use crate::core::{Game, Library, ALL, COLLECTION};
use crate::theme::alpha;
use crate::{search, Act, App, LibPrefs};
use eframe::egui::*;
use std::cmp::Ordering;

pub fn known(v: &str) -> &str { if v == "Unknown" || v == "Other" { "" } else { v } }
fn sort_title(g: &Game) -> String { let l = g.title.to_lowercase(); l.strip_prefix("the ").map(str::to_string).unwrap_or(l) }
fn group_of(g: &Game, by: &str) -> String {
    let or = |v: &str, d: &str| if v.is_empty() { d.to_string() } else { v.to_string() };
    match by {
        "genre" => or(&g.genre, "Other"),
        "year" => or(&g.year, "Unknown year"),
        "decade" => if g.year.len() == 4 && g.year.bytes().all(|b| b.is_ascii_digit()) { format!("{}0s", &g.year[..3]) } else { "Unknown".into() },
        "developer" => or(&g.developer, "Unknown"),
        "letter" => sort_title(g).chars().next().map(|c| c.to_ascii_uppercase()).filter(|c| c.is_ascii_uppercase()).map_or("#".into(), |c| c.to_string()),
        "favorite" => if g.stats.favorite { "Favorites".into() } else { "Other Games".into() },
        "machine" => g.platform.clone(),
        "category" => g.tab_name.clone(),
        _ => "All Games".into(),
    }
}
/// A tile's second line: the year, the platform where neither the tab nor the group's heading tells it, and the genre (the
/// developer when the games are grouped by genre).
fn tile_line<'a>(g: &'a Game, group: &str, view: &str, searching: bool) -> Vec<&'a str> {
    let second = known(if group == "genre" { &g.developer } else { &g.genre });
    // A PC game's platform is kept as its developer, in whatever tab it is; grouped by genre, `second` is it already.
    // All Games and the collections mix platforms.
    let mixed = !searching && view.starts_with('*') && group != "category";
    let platform = if group == "machine" && !searching { "" }
        else if g.family == "pc" { if group == "genre" { "" } else { known(&g.developer) } }
        else if mixed || g.tab != g.family || g.platform != g.board_name || searching && g.family == "cps" || !searching && view == "cps" { g.platform.as_str() }
        else { "" };
    [g.year.as_str(), platform, second].into_iter().filter(|s| !s.is_empty()).collect()
}
fn opts(l: &[(&str, &str)]) -> Vec<(String, String)> { l.iter().map(|o| (o.0.into(), o.1.into())).collect() }

/// The games of a view, in groups with their names.
#[derive(Default)]
pub struct Groups {
    pub list: Vec<(String, Vec<usize>)>,
    /// The first group is the row of games last played: its games are in the others too.
    pub recent: bool,
}
pub const ONLY: [(&str, &str); 3] = [("noimage", "No title screen"), ("nodetails", "No details"), ("missing", "Program missing")];
fn passes(g: &Game, lp: &LibPrefs) -> bool {
    !(lp.fav && !g.stats.favorite || lp.unplayed && g.stats.play_count > 0) && match lp.only.as_str() {
        "noimage" => g.image_path.is_none(),
        "nodetails" => [g.year.as_str(), known(&g.developer), known(&g.genre)].iter().filter(|s| s.is_empty()).count() >= 2,
        "missing" => g.missing,
        _ => true,
    }
}
pub fn in_view(lib: &Library, g: &Game, view: &str) -> bool {
    match view.strip_prefix(COLLECTION) { Some(c) => lib.collections.get(c).is_some_and(|c| c.contains(&g.id)), None => view == ALL || g.tab == view }
}
/// The games shown, grouped and sorted. `cols`: how many last played ones All Games has on top.
pub fn grouped(lib: &Library, hay: &[search::Hay], view: &str, search: &str, lp: &LibPrefs, cols: usize) -> Groups {
    let q = search::Query::new(search);
    let gs = &lib.games;
    let mut list: Vec<(usize, String)> = (0..gs.len()).filter(|&i| {
        let g = &gs[i];
        passes(g, lp) && if q.is_empty() { in_view(lib, g, view) } else { hay.get(i).is_some_and(|h| q.finds(h)) }
    }).map(|i| (i, sort_title(&gs[i]))).collect();
    list.sort_by(|(a, x), (b, y)| {
        let (a, b) = (&gs[*a], &gs[*b]);
        let year = |g: &Game| if g.year.is_empty() { "9999".to_string() } else { g.year.clone() };
        match lp.sort.as_str() {
            "year" => year(a).cmp(&year(b)),
            "recent" => b.stats.last_played.cmp(&a.stats.last_played),
            "most" => b.stats.play_count.cmp(&a.stats.play_count),
            "time" => b.stats.playtime_secs.cmp(&a.stats.playtime_secs),
            "added" => b.since.cmp(&a.since),
            "machine" => a.board.cmp(&b.board),
            _ => Ordering::Equal,
        }.then_with(|| x.cmp(y))
    });
    let list: Vec<usize> = list.into_iter().map(|x| x.0).collect();
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    for &i in &list {
        let k = if q.is_empty() { group_of(&gs[i], &lp.group) } else { gs[i].tab_name.clone() };
        match out.iter_mut().find(|g| g.0 == k) { Some(g) => g.1.push(i), None => out.push((k, vec![i])) }
    }
    let tab = |n: &str| lib.machines.iter().position(|m| m.name == n).unwrap_or(99);
    out.sort_by_key(|(n, _)| if q.is_empty() && lp.group != "category" {
        (match n.as_str() { "Favorites" | "#" => 0, _ => 1 }, n.to_lowercase())
    } else { (tab(n), String::new()) });
    let mut recent = false;
    if view == ALL && q.is_empty() && !lp.fav && !lp.unplayed && lp.only.is_empty() {
        let mut l: Vec<usize> = list.into_iter().filter(|i| gs[*i].stats.last_played > 0).collect();
        l.sort_by_key(|i| std::cmp::Reverse(gs[*i].stats.last_played));
        l.truncate(cols);
        recent = !l.is_empty();
        if recent { out.insert(0, ("Last played".into(), l)); }
    }
    Groups { list: out, recent }
}
/// The next tile in a direction: the nearest one ahead, a step aside counting three times.
pub fn nearest(tiles: &[(usize, Rect)], cur: Pos2, dx: f32, dy: f32) -> Option<usize> {
    let score = |r: &Rect| {
        let d = r.center() - cur;
        let (along, across) = if dx != 0.0 { (d.x * dx, d.y.abs()) } else { (d.y * dy, d.x.abs()) };
        (along > 4.0).then_some(along + across * 3.0)
    };
    tiles.iter().enumerate().filter_map(|(i, t)| Some((score(&t.1)?, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}
pub const TILES: std::ops::RangeInclusive<f32> = 140.0..=640.0;

impl App {
    /// The groups, made anew only when something they come from has changed.
    fn groups(&mut self, cols: usize) -> std::rc::Rc<Groups> {
        let key = (self.rev, self.view.clone(), self.search.clone(), self.lp(), cols);
        if let Some((k, g)) = &self.grouped { if *k == key { return g.clone() } }
        let g = std::rc::Rc::new(grouped(&self.lib, &self.hay, &self.view, &self.search, &key.3, cols));
        self.grouped = Some((key, g.clone()));
        g
    }

    pub fn library_view(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        if self.lib.machines.is_empty() {
            self.tiles.clear();
            if self.problem.is_some() { self.unreadable(ui, r) } else if self.ready() { self.welcome(ui, r) } else { text(ui.painter(), r.center(), Align2::CENTER_CENTER, "Reading the library…", UI, 15.0, 0.0, t.text3, 600.0); }
            return;
        }
        let head_h = 62.0;
        let lp = self.lp();
        // Lay the tiles out first; only those on screen are drawn.
        let (pad, gx, gy) = (36.0, 18.0, 22.0);
        let width = r.width() - pad * 2.0;
        let cols = (((width + gx) / (self.tile + gx)).floor() as usize).max(1);
        let gs = self.groups(cols);
        let groups = &gs.list;
        self.recent = if gs.recent { groups[0].1.len() } else { 0 };
        let recent = self.recent;
        let tw = (width - gx * (cols - 1) as f32) / cols as f32;
        let th = tw * 224.0 / 320.0 + 61.0;
        let mut y = 12.0;
        let mut heads: Vec<(f32, usize)> = Vec::new();
        let mut tiles: Vec<(usize, Rect)> = Vec::new();
        let place = |i: usize, y: f32| Rect::from_min_size(pos2(pad + (i % cols) as f32 * (tw + gx), y + (i / cols) as f32 * (th + gy)), vec2(tw, th));
        // The PC Ports tab ends with a tile that adds a game.
        let adds = self.view == "pc" && self.search.trim().is_empty();
        let mut adder = None;
        for (gi, (_, list)) in groups.iter().enumerate() {
            heads.push((y, gi));
            if gi > 0 { y += 43.0; }
            for (i, &g) in list.iter().enumerate() {
                tiles.push((g, place(i, y)));
            }
            let mut n = list.len();
            if gi + 1 == groups.len() && adds { adder = Some(place(n, y)); n += 1; }
            y += n.div_ceil(cols) as f32 * (th + gy) - gy + 30.0;
        }
        if groups.is_empty() && adds { adder = Some(place(0, y)); y += th; }
        let total = y + 20.0;

        // While games are picked, a bar along the bottom holds what to do with them.
        let foot = if self.picked.is_some() { 60.0 } else { 0.0 };
        let area = r.with_min_y(r.top() + head_h).with_max_y(r.bottom() - foot);
        let mut c = ui.new_child(UiBuilder::new().id_salt("lib").max_rect(area));
        let mut sa = ScrollArea::vertical().id_salt("lib-scroll").auto_shrink(false);
        if std::mem::take(&mut self.to_top) { sa = sa.vertical_scroll_offset(0.0); }
        let modal = self.modal();
        let mut top = 0.0;
        sa.show_viewport(&mut c, |ui, view| {
            ui.set_height(total);
            ui.set_width(ui.available_width());
            top = view.top();
            let o = ui.min_rect().min.to_vec2();
            let p = ui.painter().clone();
            for &(hy, gi) in heads.iter().skip(1) {
                if hy > view.bottom() || hy + 43.0 < view.top() { continue }
                section_title(&p, pos2(pad, hy + 16.0) + o, &groups[gi].0, groups[gi].1.len(), t);
            }
            if tiles.is_empty() && adder.is_none() {
                text(&p, pos2(r.center().x, area.top() + 100.0), Align2::CENTER_CENTER, if self.search.trim().is_empty() { "No game matches." } else { "No game in PortBox matches." }, UI, 15.0, 0.0, t.text3, 600.0);
            }
            if std::mem::take(&mut self.reveal) {
                if let Some(x) = self.focus_tile().and_then(|i| tiles.get(i)) { ui.scroll_to_rect(x.1.translate(o).expand(16.0), None); }
            }
            if let Some(b) = adder.map(|b: Rect| b.translate(o)) {
                let q = ui.interact(b, Id::unique("add-pc"), Sense::CLICK).on_hover_cursor(CursorIcon::PointingHand);
                let c = [b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom(), b.left_top()];
                p.extend(Shape::dashed_line(&c, Stroke::new(2.0, if q.hovered() { t.accent } else { t.raise3b }), 8.0, 6.0));
                text(&p, b.center(), Align2::CENTER_CENTER, "+ ADD A PC GAME", HEAD, 15.0, 1.0, if q.hovered() { Color32::WHITE } else { t.text3 }, tw);
                if q.clicked() { self.acts.push(Act::AddExe); }
            }
            // The lifted tile is drawn last, over its neighbours.
            let vis: Vec<(usize, Rect, bool)> = tiles.iter().enumerate().filter(|(_, x)| x.1.top() < view.bottom() + 20.0 && x.1.bottom() > view.top() - 20.0).map(|(i, x)| (x.0, x.1.translate(o), i < recent)).collect();
            let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
            for &(g, b, top) in &vis {
                let q = ui.interact(b, Id::unique(("tile", &self.lib.games[g].id, top)), Sense::CLICK);
                if !modal && moved && q.contains_pointer() { (self.focus, self.focus_recent) = (Some(g), top); }
                if q.clicked() {
                    // Ctrl+click never plays: it picks the game to edit.
                    let ctrl = crate::keys::ctrl_down() || ui.input(|i| i.modifiers.command || i.events.iter().any(|e| matches!(e, Event::PointerButton { modifiers, .. } if modifiers.command)));
                    self.acts.push(if self.picked.is_some() || ctrl { Act::Pick(g) } else { Act::Play(g) });
                }
                if q.secondary_clicked() { self.acts.push(Act::Drawer(g)); }
                let g = &self.lib.games[g];
                let q = q.on_hover_cursor(CursorIcon::PointingHand);
                // The whole title, where the tile has no room for it or shows a shorter one.
                if g.full_title != g.title || ui.fonts_mut(|f| f.layout_no_wrap(g.title.clone(), font(SEMI, 13.5), t.text).size().x) > b.width() - 24.0 { q.on_hover_text(&g.full_title); }
            }
            self.tiles = tiles.clone();
            self.on_screen = vis.iter().map(|x| (x.0, x.1.intersect(ui.clip_rect()))).collect();
            let focus = |x: &&(usize, Rect, bool)| Some(x.0) == self.focus && x.2 == (self.focus_recent && recent > 0);
            let (front, back): (Vec<_>, Vec<_>) = vis.iter().partition(focus);
            let lp = self.lp();
            for (&(g, b, top), on) in back.into_iter().map(|x| (x, false)).chain(front.into_iter().map(|x| (x, true))) { self.tile(ui, g, b, on, top, &lp); }
        });

        // The header line, naming the group at the top of the scroll.
        let hr = r.with_max_y(r.top() + head_h);
        vgrad(ui.painter(), Rect::from_min_size(hr.left_bottom() - vec2(0.0, 1.0), vec2(hr.width() - 12.0, 12.0)), t.bg, alpha(t.bg, 0.0));
        let cy = r.top() + 39.0;
        let cur = heads.iter().take_while(|h| h.0 <= top + 8.0).last().or(heads.first());
        let (name, n) = cur.map_or(("Games", 0), |h| (groups[h.1].0.as_str(), groups[h.1].1.len()));
        section_title(ui.painter(), pos2(r.left() + pad, cy), name, n, t);
        let mut w = W::new(ui, t);
        let mut x = r.right() - pad;
        let mut next = |wd: f32| { x -= wd; let b = Rect::from_min_size(pos2(x, cy - 17.0), vec2(wd, 34.0)); x -= 10.0; b };
        if let Some((v, _)) = w.slider(next(110.0), Id::unique("tile-size"), (self.tile - TILES.start()) / 500.0, 0.04) { self.tile = TILES.start() + (v * 50.0).round() * 10.0; }
        let mut np = lp.clone();
        if w.icon_btn(next(36.0), Id::unique("fav-only"), STAR, 18.0, lp.fav, "Favorites only") { np.fav = !np.fav; }
        let on = lp.unplayed || !lp.only.is_empty();
        let (fr, fq) = { let r = next(36.0); (r, w.ui.interact(r, Id::unique("show-only"), press(w.ui)).on_hover_cursor(CursorIcon::PointingHand)) };
        ring(w.ui, &w.p, t, &fq, fr);
        if on || fq.hovered() { w.p.rect_filled(fr, 6, if on { alpha(t.accent, 0.16) } else { t.raise2 }); }
        icon(&w.p, FILTER, fr.center(), 18.0, if on { t.accent } else if fq.hovered() { Color32::WHITE } else { t.text2 });
        opens(&fq, 1);
        Popup::menu(&fq).align(RectAlign::BOTTOM_END).gap(4.0).width(210.0).frame(pop_frame(t)).show(|ui| {
            if pop_item(ui, t, 200.0, "Every game", "", !on) { (np.unplayed, np.only) = (false, String::new()); self.to_top = true; }
            if pop_item(ui, t, 200.0, "Never played", "", lp.unplayed) { np.unplayed = !np.unplayed; self.to_top = true; }
            for (id, l) in ONLY { if pop_item(ui, t, 200.0, l, "", lp.only == id) { np.only = if lp.only == id { String::new() } else { id.into() }; self.to_top = true; } }
        });
        if !Popup::is_any_open(w.ui.ctx()) { fq.on_hover_text("Show only some games"); }
        if w.icon_btn(next(36.0), Id::unique("pick-one"), DICE, 18.0, false, "Pick a game for me, one never played if there is any") { self.acts.push(Act::PickOne); }
        {
            let on = self.picked.is_some();
            if w.icon_btn(next(36.0), Id::unique("edit-several"), PENCIL, 18.0, on, "Edit games: title, year, genre... (or Ctrl+click them)") { self.acts.push(if on { Act::PickEnd } else { Act::PickStart }); }
        }
        // A narrow window keeps the choices and drops their names.
        let names = r.width() >= 1100.0;
        let cps = self.view == "cps";
        let mut so = opts(&[("title", "Title"), ("year", "Year"), ("recent", "Recently played"), ("most", "Most played"), ("time", "Play time"), ("added", "Recently added")]);
        let go = opts(&[("none", "None"), ("genre", "Genre"), ("year", "Year"), ("decade", "Decade"), ("developer", "Developer"), ("machine", "Original Platform"), ("letter", "A – Z"), ("favorite", "Favorites")]);
        let mut go = go;
        if self.view.starts_with('*') { go.insert(1, ("category".into(), "Category".into())); }
        if cps { so.push(("machine".into(), "Original Platform".into())); }
        if let Some(v) = w.select(next(if cps { 168.0 } else { 138.0 }), Id::unique("sort"), &so, &lp.sort) { np.sort = v; }
        if names { text(&w.p, next(38.0).right_center(), Align2::RIGHT_CENTER, "SORT", UI, 12.0, 1.0, t.text3, 99.0); }
        if let Some(v) = w.select(next(168.0), Id::unique("group"), &go, &lp.group) { np.group = v; self.to_top = true; }
        if names { text(&w.p, next(72.0).right_center(), Align2::RIGHT_CENTER, "GROUP BY", UI, 12.0, 1.0, t.text3, 99.0); }
        // Takes no room: only where the last one ended.
        let l = next(-10.0);
        let s = next((l.left() - 10.0 - r.left() - pad - 200.0).clamp(120.0, 230.0));
        let sid = Id::unique("search");
        let focus = w.ui.memory(|m| m.has_focus(sid));
        w.p.rect(s, 6, t.panel, Stroke::new(1.0, if focus { t.accent } else { t.line }), StrokeKind::Inside);
        icon(&w.p, SEARCH, pos2(s.left() + 19.0, cy), 18.0, if focus { t.text2 } else { t.text3 });
        if w.edit(s.with_min_x(s.left() + 36.0).with_max_x(s.right() - 8.0), sid, &mut self.search, "Search all games").changed() { self.to_top = true; self.focus = None; }
        self.prefs.insert(self.view.clone(), np);
        if let Some(n) = self.picked.as_ref().map(|p| p.len()) { self.pick_bar(ui, r.with_min_y(r.bottom() - foot), n); }
    }
    fn pick_bar(&mut self, ui: &mut Ui, b: Rect, n: usize) {
        let t = self.t;
        ui.interact(b, Id::unique("pick-bar"), Sense::CLICK);
        ui.painter().rect_filled(b, 0, t.bg2);
        ui.painter().hline(b.x_range(), b.top(), Stroke::new(1.0, Color32::BLACK));
        let from = self.copying.as_ref().and_then(|id| self.lib.games.iter().find(|g| g.id == *id)).map(|g| (g.title.clone(), g.family_name.clone()));
        let here = self.view.strip_prefix(COLLECTION).map(str::to_string);
        let s = match n { 0 if from.is_some() => { let f = from.as_ref().unwrap(); format!("Click the {} games to give {}'s settings", f.1, f.0) }, 0 => "Click the games to edit".to_string(), 1 => "1 game picked".into(), n => format!("{n} games picked") };
        text(ui.painter(), b.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, &s, UI, 14.0, 0.0, t.text, 400.0);
        let mut x = b.right() - 36.0;
        let list = if from.is_some() { vec![("Cancel", 0, Act::PickEnd), ("Select all", 0, Act::PickAll), ("Copy the settings", 1, Act::CopyPicked)] }
            else { vec![("Done", 0, Act::PickEnd), ("Select all", 0, Act::PickAll), ("Remove from PortBox", 2, Act::AskRemovePicked), ("Delete files…", 2, Act::AskDeletePicked), ("Collection…", 3, Act::PickEnd), ("Edit…", 1, Act::EditPicked)] };
        for (label, kind, act) in list {
            if n == 0 && kind != 0 { continue }
            let w = crate::settings::btn_width(ui, label, 36.0) + if kind == 1 { 12.0 } else { 0.0 };
            x -= w;
            let (q, _) = W::new(ui, t).btn(pos2(x, b.center().y - 18.0), 36.0, Id::unique(("pick", label)), None, label, kind % 3);
            if kind == 3 {
                let ids = self.picked.clone().unwrap_or_default();
                self.collection_menu(&q, &ids, here.as_deref());
            } else if q.clicked() { self.acts.push(act); }
            x -= 10.0;
        }
    }

    /// A button's list of collections: put these games in one, or take them out of one all of them are in (or the one shown).
    pub fn collection_menu(&mut self, q: &Response, ids: &std::collections::HashSet<String>, here: Option<&str>) {
        let t = self.t;
        opens(q, 1);
        Popup::menu(q).gap(6.0).width(250.0).frame(pop_frame(t)).show(|ui| {
            let mut all: Vec<(String, bool)> = self.lib.collections.iter().map(|(n, c)| (n.clone(), Some(n.as_str()) == here || ids.iter().all(|i| c.contains(i)))).collect();
            all.sort_by_key(|x| x.0.to_lowercase());
            for (n, on) in all {
                let l = if on { format!("Take out of {n}") } else { format!("Put in {n}") };
                if pop_item(ui, t, 240.0, &l, "", false) { self.acts.push(Act::Collect { name: n, ids: ids.clone(), add: !on }); }
            }
            if pop_item(ui, t, 240.0, "New collection…", "A list with its own tab", false) { self.acts.push(Act::NewCollection(ids.clone())); }
        });
    }

    fn tile(&mut self, ui: &mut Ui, gi: usize, b: Rect, focus: bool, top: bool, lp: &LibPrefs) {
        let t = self.t;
        let g = &self.lib.games[gi];
        let id = Id::unique(("lift", &g.id, top));
        let a = ui.ctx().animate_bool_with_time(id, focus, 0.18);
        let p = ui.painter().clone();
        let b = Rect::from_center_size(b.center() - vec2(0.0, 4.0 * a), b.size() * (1.0 + 0.02 * a));
        shadow(&p, b, 6, 6 + (8.0 * a) as i8, 16 + (14.0 * a) as u8, Color32::from_black_alpha(115 + (38.0 * a) as u8));
        if a > 0.0 {
            shadow(&p, b, 6, 0, 26, alpha(t.accent, 0.35 * a));
            p.rect_filled(b.expand(2.0), 8, alpha(t.accent, a));
        }
        p.rect_filled(b, 6, t.panel);
        let s = b.with_max_y(b.top() + b.width() * 224.0 / 320.0);
        let round = CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 };
        let blur = self.lib.image_fill.trim().eq_ignore_ascii_case("blur");
        let fill = css_color(&self.lib.image_fill);
        p.rect_filled(s, round, if g.image_path.is_some() { fill } else { t.deep });
        match &g.image_path {
            Some(path) => if let Some(pic) = self.pics.get(path) { shot(&p, pic, s, round, blur, if g.missing { 0.4 } else { 1.0 }) },
            None => { text(&p, s.center(), Align2::CENTER_CENTER, &g.title.to_uppercase(), HEAD, 15.0, 1.0, t.text3, s.width() - 32.0); }
        }
        p.hline(b.x_range(), s.bottom() + 0.5, Stroke::new(1.0, Color32::BLACK));
        text(&p, pos2(b.left() + 12.0, s.bottom() + 11.0), Align2::LEFT_TOP, &g.title, SEMI, 13.5, 0.0, if g.missing { t.text3 } else { Color32::from_gray(240) }, b.width() - 24.0);
        let searching = !self.search.trim().is_empty();
        let meta = tile_line(g, &lp.group, &self.view, searching);
        text(&p, pos2(b.left() + 12.0, s.bottom() + 32.0), Align2::LEFT_TOP, &meta.join(" · "), UI, 12.0, 0.0, t.text3, b.width() - 24.0);
        let mut bx = 8.0;
        if g.running {
            let f = Rect::from_min_size(s.min + vec2(8.0, 8.0), vec2(74.0, 20.0));
            p.rect_filled(f, 4, t.accent);
            text(&p, f.center(), Align2::CENTER_CENTER, "RUNNING", HEAD, 10.5, 1.2, t.deep, 80.0);
            bx += 80.0;
        } else if g.missing {
            let f = Rect::from_min_size(s.min + vec2(8.0, 8.0), vec2(74.0, 20.0));
            p.rect_filled(f, 4, Color32::from_rgb(229, 72, 77));
            text(&p, f.center(), Align2::CENTER_CENTER, "MISSING", HEAD, 10.5, 1.2, Color32::WHITE, 80.0);
            bx += 80.0;
        }
        if g.stats.favorite {
            let f = Rect::from_min_size(s.min + vec2(bx, 8.0), vec2(23.0, 20.0));
            p.rect_filled(f, 4, Color32::from_rgba_unmultiplied(10, 10, 10, 204));
            icon(&p, STAR, f.center(), 13.0, Color32::from_rgb(255, 212, 59));
        }
        if let Some(on) = self.picked.as_ref().map(|k| k.contains(&g.id)) {
            if on { p.rect_stroke(b, 6, Stroke::new(3.0, t.accent), StrokeKind::Inside); }
            let c = s.right_top() + vec2(-22.0, 22.0);
            p.circle(c, 13.0, if on { t.accent } else { Color32::from_black_alpha(170) }, Stroke::new(1.5, if on { t.accent } else { Color32::from_gray(200) }));
            if on { icon(&p, CHECK, c, 18.0, t.deep); }
            return;
        }
        if a > 0.0 {
            let mut q = p.clone();
            q.multiply_opacity(a);
            q.rect_filled(s, round, Color32::from_black_alpha(95));
            let mut d = q.clone();
            // While it starts, the button pulses.
            let starting = self.starting.as_ref().is_some_and(|s| s.0 == g.id && s.1 > ui.input(|i| i.time));
            let pulse = if starting { ui.ctx().request_repaint(); 0.65 + 0.35 * (ui.input(|i| i.time) * 6.0).sin().abs() as f32 } else { self.lib.play_button_opacity as f32 / 100.0 };
            d.multiply_opacity(pulse);
            let rad = 27.0 * (0.85 + 0.15 * a);
            shadow(&d, Rect::from_center_size(s.center(), Vec2::splat(rad * 2.0)), 27, 0, 16, alpha(t.accent, 0.4));
            d.circle_filled(s.center(), rad, t.accent);
            if g.missing { icon(&d, SEARCH, s.center(), 26.0, t.deep); } else { icon(&d, PLAY, s.center() + vec2(1.5, 0.0), 26.0, t.deep); }
            if focus {
                for (i, (ic, tip)) in [(GEAR, "Details and game settings"), (if g.stats.favorite { STAR } else { STAR_O }, if g.stats.favorite { "Remove from favorites" } else { "Add to favorites" })].into_iter().enumerate() {
                    let c = Rect::from_min_size(pos2(s.right() - 40.0 - 38.0 * i as f32, s.top() + 8.0), Vec2::splat(32.0));
                    let r = ui.interact(c, id.with(i), Sense::CLICK).on_hover_cursor(CursorIcon::PointingHand);
                    q.rect_filled(c, 6, if r.hovered() { Color32::BLACK } else { Color32::from_rgba_unmultiplied(10, 10, 10, 199) });
                    icon(&q, ic, c.center(), 18.0, if r.hovered() { t.accent } else { Color32::from_gray(221) });
                    if r.clicked() { self.acts.push(if i == 0 { Act::Drawer(gi) } else { Act::Fav(gi) }); }
                    r.on_hover_text(tip);
                }
            }
        }
    }
}
pub fn section_title(p: &Painter, at: Pos2, name: &str, n: usize, t: crate::theme::Theme) {
    let r = gfx::text(p, at, Align2::LEFT_CENTER, &name.to_uppercase(), HEAD, 15.0, 2.0, Color32::from_gray(214), 420.0);
    gfx::text(p, pos2(r.right() + 9.0, at.y + 0.5), Align2::LEFT_CENTER, &n.to_string(), HEAD, 13.0, 1.0, t.text3, 99.0);
}

/// A CSS colour as portbox.json's image_fill may hold it (#rgb, #rrggbb, rgb(...), black, white, gray); else black.
fn css_color(s: &str) -> Color32 {
    let s = s.trim().to_lowercase();
    if let Some(l) = s.strip_prefix("rgb").and_then(|s| s.trim_start_matches('a').strip_prefix('(')).and_then(|s| s.strip_suffix(')')) {
        let v: Vec<u8> = l.split(|c| c == ',' || c == ' ' || c == '/').filter(|x| !x.is_empty()).filter_map(|x| x.trim().parse::<f32>().ok()).map(|x| x as u8).collect();
        if v.len() >= 3 { return Color32::from_rgb(v[0], v[1], v[2]) }
    }
    match s.as_str() { "white" => Color32::WHITE, "gray" | "grey" => Color32::from_gray(128), _ => Color32::from_hex(&s).unwrap_or(Color32::BLACK) }
}

impl App {
    fn welcome(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        let p = ui.painter().clone();
        let at = pos2(r.center().x - 320.0, r.top() + 110.0);
        text(&p, pos2(r.center().x, at.y), Align2::CENTER_CENTER, "Welcome to PortBox", HEAD, 22.0, 0.5, Color32::WHITE, 640.0);
        let h = para(&p, at + vec2(0.0, 28.0), "Add a folder of ports — a recompiler project, its .local\\ports, or a folder of cleaned ports — and its games are sorted into categories by their programs (NeoGeoPort.exe, NesPort.exe, CPS2Port.exe…). A single game folder works too. You can also drop folders on this window.", 14.0, t.text2, t.text, 640.0);
        let y = at.y + 28.0 + h + 18.0;
        let (a, w) = W::new(ui, t).btn(pos2(at.x + 80.0, y), 36.0, Id::unique("w-add"), None, "Add ports or a game…", 1);
        let (b, _) = W::new(ui, t).btn(pos2(at.x + 92.0 + w, y), 36.0, Id::unique("w-pc"), None, "Add a PC game…", 0);
        if a.clicked() { self.acts.push(Act::AddFolder); }
        if b.clicked() { self.acts.push(Act::AddExe); }
    }

    /// Where among the tiles the focus is.
    pub fn focus_tile(&self) -> Option<usize> {
        let f = self.focus?;
        let at = |top: bool| self.tiles.iter().enumerate().position(|(i, t)| t.0 == f && (i < self.recent) == top);
        at(self.focus_recent).or_else(|| at(!self.focus_recent))
    }

    /// portbox.json has a mistake in it: say where, and leave it to be mended.
    fn unreadable(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        let p = ui.painter().clone();
        let at = pos2(r.center().x - 320.0, r.top() + 110.0);
        text(&p, pos2(r.center().x, at.y), Align2::CENTER_CENTER, "The library cannot be read", HEAD, 22.0, 0.5, Color32::WHITE, 640.0);
        let why = self.problem.clone().unwrap_or_default();
        let h = para(&p, at + vec2(0.0, 28.0), &format!("{why}\n\nNothing is lost: your ports folders, games and categories are still in the file. Mend it at the place named above, then try again. Or bring back an earlier copy with Settings › PortBox › Import."), 14.0, t.text2, t.text, 640.0);
        let y = at.y + 28.0 + h + 18.0;
        let (a, w) = W::new(ui, t).btn(pos2(at.x + 120.0, y), 36.0, Id::unique("u-open"), None, "Open data folder", 1);
        let (b, _) = W::new(ui, t).btn(pos2(at.x + 132.0 + w, y), 36.0, Id::unique("u-again"), None, "Try again", 0);
        if a.clicked() { self.acts.push(Act::OpenData); }
        if b.clicked() { self.acts.push(Act::Rescan); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{MachineInfo, Stats};

    #[test]
    fn groups_and_filters() {
        let g = |id: &str, title: &str, tab: &str, genre: &str, last: u64, secs: u64| Game { id: id.into(), title: title.into(), tab: tab.into(), tab_name: tab.to_uppercase(), genre: genre.into(),
            year: "1990".into(), since: 100 - secs, stats: Stats { last_played: last, playtime_secs: secs, play_count: (last > 0) as u32, favorite: last == 2 }, ..Default::default() };
        let m = |id: &str| MachineInfo { id: id.into(), name: id.to_uppercase(), count: 0, boards: vec![], hidden: false };
        let lib = Library { machines: vec![m("snes"), m("nes")], collections: [("Mine".to_string(), ["c".to_string()].into())].into(),
            games: vec![g("a", "The Zoo", "nes", "Action", 2, 5), g("b", "Mario", "nes", "Action", 0, 0), Game { missing: true, ..g("c", "Axelay", "snes", "Other", 9, 1) }], ..Default::default() };
        let hay: Vec<_> = lib.games.iter().map(|g| search::Hay::new([g.title.as_str()])).collect();
        let lp = |group: &str, sort: &str| LibPrefs { group: group.into(), sort: sort.into(), ..Default::default() };
        let of = |view: &str, q: &str, lp: &LibPrefs| grouped(&lib, &hay, view, q, lp, 1).list;
        let is = |v: Vec<(String, Vec<usize>)>, w: &[(&str, &[usize])]| assert_eq!(v.iter().map(|x| (x.0.as_str(), &x.1[..])).collect::<Vec<_>>(), w);
        is(of("nes", "", &lp("genre", "title")), &[("Action", &[1, 0])]);
        is(of("nes", "", &lp("letter", "title")), &[("M", &[1]), ("Z", &[0])]);
        is(of(ALL, "", &lp("category", "time")), &[("Last played", &[2]), ("SNES", &[2]), ("NES", &[0, 1])]);
        is(of(ALL, "", &lp("none", "added")), &[("Last played", &[2]), ("All Games", &[1, 2, 0])]);
        is(of("*c:Mine", "", &lp("none", "title")), &[("All Games", &[2])]);
        is(of("nes", "axe", &lp("none", "title")), &[("SNES", &[2])]);
        is(of(ALL, "", &LibPrefs { only: "missing".into(), ..lp("none", "title") }), &[("All Games", &[2])]);
        is(of(ALL, "", &LibPrefs { fav: true, ..lp("none", "title") }), &[("All Games", &[0])]);
    }

    #[test]
    fn the_next_tile() {
        // Three above, two below.
        let t: Vec<(usize, Rect)> = [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (0.0, 100.0), (100.0, 100.0)].iter().enumerate().map(|(i, p)| (i, Rect::from_min_size(pos2(p.0, p.1), vec2(90.0, 90.0)))).collect();
        let go = |from: usize, dx: f32, dy: f32| nearest(&t, t[from].1.center(), dx, dy);
        assert_eq!((go(0, 1.0, 0.0), go(1, 0.0, 1.0), go(4, -1.0, 0.0)), (Some(1), Some(4), Some(3)));
        assert_eq!((go(2, 0.0, 1.0), go(0, 0.0, -1.0)), (Some(4), None));
    }

    /// A PC game moved to Coin Op read "PC · Arcade" there, and its "PC" could not be changed.
    #[test]
    fn a_moved_pc_game_names_its_platform_once() {
        let mut g = Game { family: "pc".into(), tab: "coinop".into(), board_name: "PC".into(), platform: "Arcade".into(), developer: "Arcade".into(), genre: "Action".into(), ..Default::default() };
        assert_eq!(tile_line(&g, "genre", "coinop", false), ["Arcade"]);
        assert_eq!(tile_line(&g, "none", "coinop", false), ["Arcade", "Action"]);
        g.tab = "pc".into();
        assert_eq!(tile_line(&g, "genre", "pc", false), ["Arcade"]);
        g.tab = "coinop".into();
        assert_eq!(tile_line(&g, "machine", "coinop", false), ["Action"]);
        assert_eq!(group_of(&g, "machine"), "Arcade");
        // A moved port still names its platform beside its developer.
        let port = Game { family: "ajax".into(), tab: "coinop".into(), board_name: "Konami".into(), platform: "Konami".into(), developer: "Konami Ind.".into(), ..Default::default() };
        assert_eq!(tile_line(&port, "genre", "coinop", false), ["Konami", "Konami Ind."]);
    }
}
