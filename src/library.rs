//! The library: groups of title screens, search, sorting, keyboard.
use crate::gfx::{self, *};
use crate::core::Game;
use crate::theme::alpha;
use crate::{Act, App};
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
        _ => "All Games".into(),
    }
}
/// A tile's second line: the year, the platform where neither the tab nor the group's heading tells it, and the genre (the
/// developer when the games are grouped by genre).
fn tile_line<'a>(g: &'a Game, group: &str, view: &str, searching: bool) -> Vec<&'a str> {
    let second = known(if group == "genre" { &g.developer } else { &g.genre });
    // A PC game's platform is kept as its developer, in whatever tab it is; grouped by genre, `second` is it already.
    let platform = if group == "machine" && !searching { "" }
        else if g.family == "pc" { if group == "genre" { "" } else { known(&g.developer) } }
        else if g.tab != g.family || g.platform != g.board_name || searching && g.family == "cps" || !searching && view == "cps" { g.platform.as_str() }
        else { "" };
    [g.year.as_str(), platform, second].into_iter().filter(|s| !s.is_empty()).collect()
}
fn opts(l: &[(&str, &str)]) -> Vec<(String, String)> { l.iter().map(|o| (o.0.into(), o.1.into())).collect() }

impl App {
    /// The games shown, grouped and sorted.
    fn groups(&self) -> Vec<(String, Vec<usize>)> {
        let q = crate::search::Query::new(&self.search);
        let lp = self.lp();
        let gs = &self.lib.games;
        let mut list: Vec<usize> = (0..gs.len()).filter(|&i| {
            let g = &gs[i];
            if q.is_empty() && g.tab != self.view || lp.fav && !g.stats.favorite || lp.unplayed && g.stats.play_count > 0 { return false }
            q.is_empty() || self.hay.get(i).is_some_and(|h| q.finds(h))
        }).collect();
        list.sort_by(|&a, &b| {
            let (a, b) = (&gs[a], &gs[b]);
            let year = |g: &Game| if g.year.is_empty() { "9999".to_string() } else { g.year.clone() };
            match lp.sort.as_str() {
                "year" => year(a).cmp(&year(b)),
                "recent" => b.stats.last_played.cmp(&a.stats.last_played),
                "most" => b.stats.play_count.cmp(&a.stats.play_count),
                "machine" => a.board.cmp(&b.board),
                _ => Ordering::Equal,
            }.then_with(|| sort_title(a).cmp(&sort_title(b)))
        });
        let mut out: Vec<(String, Vec<usize>)> = Vec::new();
        for i in list {
            let k = if q.is_empty() { group_of(&gs[i], &lp.group) } else { gs[i].tab_name.clone() };
            match out.iter_mut().find(|g| g.0 == k) { Some(g) => g.1.push(i), None => out.push((k, vec![i])) }
        }
        let tab = |n: &str| self.lib.machines.iter().position(|m| m.name == n);
        out.sort_by_key(|(n, _)| if q.is_empty() {
            (match n.as_str() { "Favorites" | "#" => 0, _ => 1 }, n.to_lowercase())
        } else { (tab(n).unwrap_or(99), String::new()) });
        out
    }

    pub fn library_view(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.t;
        if self.lib.machines.is_empty() {
            self.tiles.clear();
            if self.problem.is_some() { self.unreadable(ui, r) } else if self.ready() { self.welcome(ui, r) } else { text(ui.painter(), r.center(), Align2::CENTER_CENTER, "Reading the library…", UI, 15.0, 0.0, t.text3, 600.0); }
            return;
        }
        let groups = self.groups();
        let head_h = 62.0;
        let lp = self.lp();
        // Lay the tiles out first; only those on screen are drawn.
        let (pad, gx, gy) = (36.0, 18.0, 22.0);
        let width = r.width() - pad * 2.0;
        let cols = (((width + gx) / (self.tile + gx)).floor() as usize).max(1);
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
                if let Some(x) = tiles.iter().find(|x| Some(x.0) == self.focus) { ui.scroll_to_rect(x.1.translate(o).expand(16.0), None); }
            }
            if let Some(b) = adder.map(|b: Rect| b.translate(o)) {
                let q = ui.interact(b, Id::new("add-pc"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let c = [b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom(), b.left_top()];
                p.extend(Shape::dashed_line(&c, Stroke::new(2.0, if q.hovered() { t.accent } else { t.raise3b }), 8.0, 6.0));
                text(&p, b.center(), Align2::CENTER_CENTER, "+ ADD A PC GAME", HEAD, 15.0, 1.0, if q.hovered() { Color32::WHITE } else { t.text3 }, tw);
                if q.clicked() { self.acts.push(Act::AddExe); }
            }
            // The lifted tile is drawn last, over its neighbours.
            let vis: Vec<(usize, Rect)> = tiles.iter().filter(|x| x.1.top() < view.bottom() + 20.0 && x.1.bottom() > view.top() - 20.0).map(|x| (x.0, x.1.translate(o))).collect();
            let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
            for &(g, b) in &vis {
                let q = ui.interact(b, Id::new(("tile", &self.lib.games[g].id)), Sense::click());
                if !modal && moved && q.contains_pointer() { self.focus = Some(g); }
                if q.clicked() {
                    // Ctrl+click never plays: it picks the game to edit.
                    let ctrl = crate::keys::ctrl_down() || ui.input(|i| i.modifiers.command || i.events.iter().any(|e| matches!(e, Event::PointerButton { modifiers, .. } if modifiers.command)));
                    self.acts.push(if self.picked.is_some() || ctrl { Act::Pick(g) } else { Act::Play(g) });
                }
                if q.secondary_clicked() { self.acts.push(Act::Drawer(g)); }
                q.on_hover_cursor(CursorIcon::PointingHand);
            }
            self.tiles = tiles.clone();
            let focus = self.focus;
            for &(g, b) in vis.iter().filter(|x| Some(x.0) != focus) { self.tile(ui, g, b, false); }
            for &(g, b) in vis.iter().filter(|x| Some(x.0) == focus) { self.tile(ui, g, b, true); }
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
        if let Some((v, _)) = w.slider(next(110.0), Id::new("tile-size"), (self.tile - 200.0) / 220.0) { self.tile = 200.0 + (v * 22.0).round() * 10.0; }
        let mut np = lp.clone();
        if w.icon_btn(next(36.0), Id::new("fav-only"), STAR, 18.0, lp.fav, "Favorites only") { np.fav = !np.fav; }
        if w.icon_btn(next(36.0), Id::new("unplayed-only"), UNPLAYED, 18.0, lp.unplayed, "Games never played only") { np.unplayed = !np.unplayed; self.to_top = true; }
        if w.icon_btn(next(36.0), Id::new("pick-one"), DICE, 18.0, false, "Pick a game for me, one never played if there is any") { self.acts.push(Act::PickOne); }
        {
            let on = self.picked.is_some();
            if w.icon_btn(next(36.0), Id::new("edit-several"), PENCIL, 18.0, on, "Edit games: title, year, genre... (or Ctrl+click them)") { self.acts.push(if on { Act::PickEnd } else { Act::PickStart }); }
        }
        // A narrow window keeps the choices and drops their names.
        let names = r.width() >= 1100.0;
        let cps = self.view == "cps";
        let mut so = opts(&[("title", "Title"), ("year", "Year"), ("recent", "Recently played"), ("most", "Most played")]);
        let go = opts(&[("none", "None"), ("genre", "Genre"), ("year", "Year"), ("decade", "Decade"), ("developer", "Developer"), ("machine", "Original Platform"), ("letter", "A – Z"), ("favorite", "Favorites")]);
        if cps { so.push(("machine".into(), "Original Platform".into())); }
        if let Some(v) = w.select(next(if cps { 168.0 } else { 138.0 }), Id::new("sort"), &so, &lp.sort) { np.sort = v; }
        if names { text(&w.p, next(38.0).right_center(), Align2::RIGHT_CENTER, "SORT", UI, 12.0, 1.0, t.text3, 99.0); }
        if let Some(v) = w.select(next(168.0), Id::new("group"), &go, &lp.group) { np.group = v; self.to_top = true; }
        if names { text(&w.p, next(72.0).right_center(), Align2::RIGHT_CENTER, "GROUP BY", UI, 12.0, 1.0, t.text3, 99.0); }
        // Takes no room: only where the last one ended.
        let l = next(-10.0);
        let s = next((l.left() - 10.0 - r.left() - pad - 200.0).clamp(120.0, 230.0));
        let sid = Id::new("search");
        let focus = w.ui.memory(|m| m.has_focus(sid));
        w.p.rect(s, 6, t.panel, Stroke::new(1.0, if focus { t.accent } else { t.line }), StrokeKind::Inside);
        icon(&w.p, SEARCH, pos2(s.left() + 19.0, cy), 18.0, if focus { t.text2 } else { t.text3 });
        if w.edit(s.with_min_x(s.left() + 36.0).with_max_x(s.right() - 8.0), sid, &mut self.search, "Search all games").changed() { self.to_top = true; self.focus = None; }
        self.prefs.insert(self.view.clone(), np);
        if let Some(n) = self.picked.as_ref().map(|p| p.len()) { self.pick_bar(ui, r.with_min_y(r.bottom() - foot), n); }
    }
    fn pick_bar(&mut self, ui: &mut Ui, b: Rect, n: usize) {
        let t = self.t;
        ui.interact(b, Id::new("pick-bar"), Sense::click());
        ui.painter().rect_filled(b, 0, t.bg2);
        ui.painter().hline(b.x_range(), b.top(), Stroke::new(1.0, Color32::BLACK));
        let s = match n { 0 => "Click the games to edit".to_string(), 1 => "1 game picked".into(), n => format!("{n} games picked") };
        text(ui.painter(), b.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, &s, UI, 14.0, 0.0, t.text, 400.0);
        let mut x = b.right() - 36.0;
        for (label, kind, act) in [("Done", 0, Act::PickEnd), ("Select all", 0, Act::PickAll), ("Remove from PortBox", 2, Act::AskRemovePicked), ("Delete files…", 2, Act::AskDeletePicked), ("Edit…", 1, Act::EditPicked)] {
            if n == 0 && kind != 0 { continue }
            let w = crate::settings::btn_width(ui, label, 36.0) + if kind == 1 { 12.0 } else { 0.0 };
            x -= w;
            if W::new(ui, t).btn(pos2(x, b.center().y - 18.0), 36.0, Id::new(("pick", label)), None, label, kind).0.clicked() { self.acts.push(act); }
            x -= 10.0;
        }
    }

    fn tile(&mut self, ui: &mut Ui, gi: usize, b: Rect, focus: bool) {
        let t = self.t;
        let g = self.lib.games[gi].clone();
        let id = Id::new(("lift", &g.id));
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
            Some(path) => if let Some(pic) = self.pics.get(path) { shot(&p, pic, s, round, blur, 1.0) },
            None => { text(&p, s.center(), Align2::CENTER_CENTER, &g.title.to_uppercase(), HEAD, 15.0, 1.0, t.text3, s.width() - 32.0); }
        }
        p.hline(b.x_range(), s.bottom() + 0.5, Stroke::new(1.0, Color32::BLACK));
        text(&p, pos2(b.left() + 12.0, s.bottom() + 11.0), Align2::LEFT_TOP, &g.title, SEMI, 13.5, 0.0, Color32::from_gray(240), b.width() - 24.0);
        let lp = self.lp();
        let searching = !self.search.trim().is_empty();
        let meta = tile_line(&g, &lp.group, &self.view, searching);
        text(&p, pos2(b.left() + 12.0, s.bottom() + 32.0), Align2::LEFT_TOP, &meta.join(" · "), UI, 12.0, 0.0, t.text3, b.width() - 24.0);
        let mut bx = 8.0;
        if g.running {
            let f = Rect::from_min_size(s.min + vec2(8.0, 8.0), vec2(74.0, 20.0));
            p.rect_filled(f, 4, t.accent);
            text(&p, f.center(), Align2::CENTER_CENTER, "RUNNING", HEAD, 10.5, 1.2, t.deep, 80.0);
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
            icon(&d, PLAY, s.center() + vec2(1.5, 0.0), 26.0, t.deep);
            if focus {
                for (i, (ic, tip)) in [(GEAR, "Details and game settings"), (if g.stats.favorite { STAR } else { STAR_O }, if g.stats.favorite { "Remove from favorites" } else { "Add to favorites" })].into_iter().enumerate() {
                    let c = Rect::from_min_size(pos2(s.right() - 40.0 - 38.0 * i as f32, s.top() + 8.0), Vec2::splat(32.0));
                    let r = ui.interact(c, id.with(i), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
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
        let (a, w) = W::new(ui, t).btn(pos2(at.x + 80.0, y), 36.0, Id::new("w-add"), None, "Add ports or a game…", 1);
        let (b, _) = W::new(ui, t).btn(pos2(at.x + 92.0 + w, y), 36.0, Id::new("w-pc"), None, "Add a PC game…", 0);
        if a.clicked() { self.acts.push(Act::AddFolder); }
        if b.clicked() { self.acts.push(Act::AddExe); }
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
        let (a, w) = W::new(ui, t).btn(pos2(at.x + 120.0, y), 36.0, Id::new("u-open"), None, "Open data folder", 1);
        let (b, _) = W::new(ui, t).btn(pos2(at.x + 132.0 + w, y), 36.0, Id::new("u-again"), None, "Try again", 0);
        if a.clicked() { self.acts.push(Act::OpenData); }
        if b.clicked() { self.acts.push(Act::Rescan); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
