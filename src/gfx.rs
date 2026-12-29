//! Drawing helpers: text with letter spacing, SVG icons, title screens loaded on background threads, PortBox's controls.
use crate::theme::{alpha, Theme};
use eframe::egui::{text::LayoutJob, *};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Condvar, Mutex};

pub const UI: &str = "ui";
pub const SEMI: &str = "semi";
pub const HEAD: &str = "head";
/// Bahnschrift's line gap is all below its letters, so capitals sit above the middle of their line; this much of the
/// size lower they are centered: half the line, (1626 + 422 + 410) / 2, less the capitals' middle, 1626 - 1454 / 2, of 2048.
const HEAD_DROP: f32 = 330.0 / 2048.0;

/// Segoe UI and Bahnschrift from the computer's own fonts, as the stylesheet asks for; egui's font fills any gap.
pub fn fonts(ctx: &Context) {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let preview = std::env::var("PORTBOX_PREVIEW_FONT").unwrap_or_default(); // stand-in where Windows' fonts are missing
    let mut defs = FontDefinitions::default();
    let fallback = defs.families[&FontFamily::Proportional].clone();
    for (name, file, wght) in [(UI, "segoeui.ttf", 400.0), (SEMI, "seguisb.ttf", 600.0), (HEAD, "bahnschrift.ttf", 600.0)] {
        let mut list = Vec::new();
        let p = Path::new(&win).join("Fonts").join(file);
        let (bytes, vary) = match std::fs::read(&p) {
            Ok(b) => (Some(b), name == HEAD),
            Err(_) => (std::fs::read(&preview).ok(), true),
        };
        if let Some(b) = bytes {
            let mut d = FontData::from_owned(b);
            if vary {
                d.tweak.coords = epaint::text::VariationCoords::new([(b"wght", wght)]);
            }
            if name == HEAD && p.exists() {
                d.tweak.y_offset_factor = HEAD_DROP;
            }
            defs.font_data.insert(name.into(), Arc::new(d));
            list.push(name.to_string());
        }
        list.extend(fallback.iter().cloned());
        list.push("Hack".into()); // arrows, should the fonts above lack them
        defs.families.insert(FontFamily::Name(name.into()), list.clone());
        if name == UI {
            defs.families.insert(FontFamily::Proportional, list);
        }
    }
    ctx.set_fonts(defs);
}
pub fn font(f: &str, size: f32) -> FontId { FontId::new(size, FontFamily::Name(f.into())) }

/// One line of text placed by `align` at `pos`; cut with … past `max`. Returns where it is.
pub fn text(p: &Painter, pos: Pos2, align: Align2, s: &str, f: &str, size: f32, spacing: f32, color: Color32, max: f32) -> Rect {
    let mut fmt = TextFormat::simple(font(f, size), color);
    fmt.extra_letter_spacing = spacing;
    let mut job = LayoutJob::single_section(s.to_string(), fmt);
    if max.is_finite() {
        job.wrap = epaint::text::TextWrapping::truncate_at_width(max);
    }
    let galley = p.layout_job(job);
    let r = align.anchor_size(pos, galley.size());
    p.galley(r.min, galley, color);
    r
}
/// Wrapped text; `**bold**` parts are drawn in `strong`. Returns its height.
pub fn para(p: &Painter, pos: Pos2, s: &str, size: f32, color: Color32, strong: Color32, width: f32) -> f32 {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (i, part) in s.split("**").enumerate() {
        let (f, c) = if i % 2 == 1 { (SEMI, strong) } else { (UI, color) };
        let mut fmt = TextFormat::simple(font(f, size), c);
        fmt.line_height = Some(size * 1.55);
        job.append(part, 0.0, fmt);
    }
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(pos, g, color);
    h
}
pub fn vgrad(p: &Painter, r: Rect, top: Color32, bottom: Color32) { grad(p, r, [top, top, bottom, bottom]) }
pub fn hgrad(p: &Painter, r: Rect, left: Color32, right: Color32) { grad(p, r, [left, right, right, left]) }
fn grad(p: &Painter, r: Rect, c: [Color32; 4]) {
    let mut m = Mesh::default();
    for (pos, c) in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].into_iter().zip(c) {
        m.colored_vertex(pos, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}
pub fn shadow(p: &Painter, r: Rect, radius: u8, dy: i8, blur: u8, color: Color32) {
    p.add(Shadow { offset: [0, dy], blur, spread: 0, color }.as_shape(r, CornerRadius::same(radius)));
}

// ------------------------------------------------------------------------------------------------ icons
// Most of these paths are Google's Material Icons (Apache-2.0, licenses/Apache-2.0.txt), some with shorter paths.
pub const PLAY: &str = "M8 5v14l11-7z";
pub const STAR: &str = "M12 17.27L18.18 21l-1.64-7.03L22 9.24l-7.19-.61L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21z";
pub const STAR_O: &str = "M22 9.24l-7.19-.62L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21 12 17.27 18.18 21l-1.63-7.03L22 9.24zM12 15.4l-3.76 2.27 1-4.28-3.32-2.88 4.38-.38L12 6.1l1.71 4.04 4.38.38-3.32 2.88 1 4.28L12 15.4z";
pub const GEAR: &str = "M19.14 12.94a7.07 7.07 0 0 0 0-1.88l2.03-1.58a.49.49 0 0 0 .12-.61l-1.92-3.32a.49.49 0 0 0-.59-.22l-2.39.96a7 7 0 0 0-1.62-.94l-.36-2.54a.48.48 0 0 0-.48-.41h-3.84a.48.48 0 0 0-.47.41l-.36 2.54a7.4 7.4 0 0 0-1.62.94l-2.39-.96a.48.48 0 0 0-.59.22L2.74 8.87a.47.47 0 0 0 .12.61l2.03 1.58a7.3 7.3 0 0 0 0 1.88l-2.03 1.58a.49.49 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54a7.4 7.4 0 0 0 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32a.47.47 0 0 0-.12-.61l-2.01-1.58zM12 15.6A3.6 3.6 0 1 1 12 8.4a3.6 3.6 0 0 1 0 7.2z";
pub const RESET: &str = "M12 5V1L7 6l5 5V7a6 6 0 1 1-6 6H4a8 8 0 1 0 8-8z";
pub const UP: &str = "M7.41 15.41L12 10.83l4.59 4.58L18 14l-6-6-6 6z";
pub const DOWN: &str = "M7.41 8.59L12 13.17l4.59-4.58L18 10l-6 6-6-6z";
pub const LEFT: &str = "M15.41 16.59L10.83 12l4.58-4.59L14 6l-6 6 6 6z";
pub const RIGHT: &str = "M8.59 16.59L13.17 12 8.59 7.41 10 6l6 6-6 6z";
pub const CLOSE: &str = "M19 6.41L17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z";
pub const REFRESH: &str = "M17.65 6.35A7.96 7.96 0 0 0 12 4a8 8 0 1 0 7.73 10h-2.08A6 6 0 1 1 12 6c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z";
pub const ADD: &str = "M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z";
pub const FOLDER: &str = "M10 4H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-8l-2-2z";
pub const SEARCH: &str = "M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z";

pub const DICE: &str = "M19 3H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2V5c0-1.1-.9-2-2-2zM7.5 18c-.83 0-1.5-.67-1.5-1.5S6.67 15 7.5 15s1.5.67 1.5 1.5S8.33 18 7.5 18zm0-9C6.67 9 6 8.33 6 7.5S6.67 6 7.5 6 9 6.67 9 7.5 8.33 9 7.5 9zm4.5 4.5c-.83 0-1.5-.67-1.5-1.5s.67-1.5 1.5-1.5 1.5.67 1.5 1.5-.67 1.5-1.5 1.5zm4.5 4.5c-.83 0-1.5-.67-1.5-1.5s.67-1.5 1.5-1.5 1.5.67 1.5 1.5-.67 1.5-1.5 1.5zm0-9c-.83 0-1.5-.67-1.5-1.5S15.67 6 16.5 6s1.5.67 1.5 1.5S17.33 9 16.5 9z";
pub const UNPLAYED: &str = "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16zM10 16l6-4-6-4z";
/// The letters of assets/icon.png, in its proportions.
pub const PB: &str = "M5.477 6.473L8.813 6.473C10.257 6.473 11.253 7.519 11.253 9.012C11.253 10.506 10.257 11.552 8.813 11.552L6.672 11.552L6.672 14.838L5.477 14.838ZM6.672 7.568L6.672 10.456L8.664 10.456C9.433 10.456 10.058 9.832 10.058 9.062L10.058 8.963C10.058 8.193 9.433 7.568 8.664 7.568ZM12.797 6.473L16.133 6.473C17.577 6.473 18.523 7.320 18.523 8.664C18.523 9.560 18.075 10.207 17.278 10.506C18.174 10.805 18.672 11.502 18.672 12.498C18.672 13.942 17.726 14.838 16.232 14.838L12.797 14.838ZM13.942 7.568L13.942 10.008L16.183 10.008C16.815 10.008 17.328 9.495 17.328 8.863L17.328 8.714C17.328 8.082 16.815 7.568 16.183 7.568ZM13.942 11.054L13.942 13.743L16.183 13.743C16.897 13.743 17.477 13.163 17.477 12.448L17.477 12.349C17.477 11.634 16.897 11.054 16.183 11.054Z";
pub const PENCIL: &str = "M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04a1 1 0 0 0 0-1.41l-2.34-2.34a1 1 0 0 0-1.41 0l-1.83 1.83 3.75 3.75 1.83-1.83z";
pub const CHECK: &str = "M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z";

/// Draws an icon of the web version's SVG paths, rasterised at the screen's own pixel size.
pub fn icon(p: &Painter, path: &'static str, center: Pos2, size: f32, color: Color32) {
    let ctx = p.ctx();
    let px = (size * ctx.pixels_per_point()).round().max(1.0) as u32;
    let id = Id::new(("icon", path.as_ptr() as usize, px));
    let tex: Option<TextureHandle> = ctx.data(|d| d.get_temp(id));
    let tex = tex.unwrap_or_else(|| {
        use resvg::{tiny_skia, usvg};
        let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path fill='white' d='{path}'/></svg>");
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("icon");
        let mut pm = tiny_skia::Pixmap::new(px, px).unwrap();
        let s = px as f32 / 24.0;
        resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
        let img = ColorImage::from_rgba_premultiplied([px as usize; 2], pm.data());
        let t = ctx.load_texture("icon", img, TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let r = Rect::from_center_size(center, Vec2::splat(size));
    p.image(tex.id(), r, UV, color);
}
pub const UV: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

// ------------------------------------------------------------------------------------------------ title screens
pub struct Pic {
    pub tex: TextureHandle,
    pub blur: TextureHandle,
    used: u64,
}
type Queue = Arc<(Mutex<Vec<PathBuf>>, Condvar)>;
type Loaded = (PathBuf, Option<(ColorImage, bool, ColorImage)>);
/// What a tile showed for a path, and the file's mark (modified time and length) when it was decoded: a picture
/// whose file changed or appeared since is decoded again, so a new title screen shows without restarting PortBox.
struct Entry {
    stamp: (u64, u64),
    pic: Option<Pic>,
}
fn stamp_of(path: &Path) -> (u64, u64) {
    match std::fs::metadata(path) {
        Ok(m) => (
            m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64),
            m.len(),
        ),
        Err(_) => (0, 0),
    }
}
pub struct Pics {
    map: HashMap<PathBuf, Entry>,
    queue: Queue,
    rx: mpsc::Receiver<Loaded>,
    frame: u64,
}
const PIC_MAX: u32 = 640;
const PIC_KEEP: usize = 160;
impl Pics {
    pub fn new(ctx: &Context) -> Pics {
        let queue: Queue = Default::default();
        let (tx, rx) = mpsc::channel::<Loaded>();
        for _ in 0..4 {
            let (q, tx, ctx) = (queue.clone(), tx.clone(), ctx.clone());
            std::thread::spawn(move || loop {
                let path = {
                    let mut l = q.0.lock().unwrap();
                    loop {
                        // the picture asked for last is the one on screen
                        if let Some(p) = l.pop() { break p }
                        l = q.1.wait(l).unwrap();
                    }
                };
                let img = decode(&path);
                if tx.send((path, img)).is_err() { return }
                ctx.request_repaint();
            });
        }
        Pics { map: HashMap::new(), queue, rx, frame: 0 }
    }
    pub fn tick(&mut self, ctx: &Context) {
        self.frame += 1;
        for (path, img) in self.rx.try_iter() {
            let pic = img.map(|(i, small, b)| Pic {
                tex: ctx.load_texture("shot", i, if small { TextureOptions { magnification: TextureFilter::Nearest, ..TextureOptions::LINEAR } } else { TextureOptions::LINEAR }),
                blur: ctx.load_texture("fill", b, TextureOptions::LINEAR),
                used: self.frame,
            });
            // (the file's mark now, not when the thread read it: a change while it decoded is decoded again)
            let stamp = stamp_of(&path);
            self.map.insert(path, Entry { stamp, pic });
        }
        // Textures not drawn lately are let go, so a big library does not fill the graphics memory.
        if self.map.len() > PIC_KEEP {
            let f = self.frame;
            self.map.retain(|_, e| e.pic.as_ref().map_or(true, |p| p.used + 240 > f));
        }
    }
    pub fn get(&mut self, path: &Path) -> Option<&Pic> {
        let stamp = stamp_of(path);
        if self.map.get(path).map_or(true, |e| e.stamp != stamp) {
            // (new, changed, or a load that failed: decoded again)
            self.map.insert(path.to_path_buf(), Entry { stamp, pic: None });
            self.queue.0.lock().unwrap().push(path.to_path_buf());
            self.queue.1.notify_one();
        }
        let f = self.frame;
        self.map.get_mut(path)?.pic.as_mut().map(|p| { p.used = f; &*p })
    }
}
fn decode(path: &Path) -> Option<(ColorImage, bool, ColorImage)> {
    use image::imageops::{self, FilterType};
    let bytes = std::fs::read(path).ok()?;
    let mut img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let small = img.width() <= PIC_MAX && img.height() <= PIC_MAX;
    if !small {
        let s = PIC_MAX as f32 / img.width().max(img.height()) as f32;
        let (w, h) = ((img.width() as f32 * s).round().max(1.0) as u32, (img.height() as f32 * s).round().max(1.0) as u32);
        img = imageops::resize(&img, w, h, FilterType::Triangle);
    }
    let mut b = imageops::blur(&imageops::resize(&img, 40, 28, FilterType::Triangle), 2.2);
    b.pixels_mut().for_each(|p| (0..3).for_each(|i| p.0[i] = (p.0[i] as f32 * 0.45) as u8));
    let ci = |i: &image::RgbaImage| ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
    Some((ci(&img), small, ci(&b)))
}
/// A title screen fitted inside `r`, never stretched or cut.
pub fn shot(p: &Painter, pic: &Pic, r: Rect, radius: CornerRadius, blur: bool, bright: f32) {
    if blur {
        p.add(epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(pic.blur.id(), UV));
    }
    let s = pic.tex.resolution_vec2();
    let k = (r.width() / s.x).min(r.height() / s.y);
    let fit = Rect::from_center_size(r.center(), s * k);
    let radius = if fit.top() - r.top() > 1.0 { CornerRadius::ZERO } else { radius };
    p.add(epaint::RectShape::filled(fit, radius, Color32::from_gray((255.0 * bright) as u8)).with_texture(pic.tex.id(), UV));
}

// ------------------------------------------------------------------------------------------------ controls
pub struct W<'a> {
    pub ui: &'a mut Ui,
    pub p: Painter,
    pub t: Theme,
}
impl<'a> W<'a> {
    pub fn new(ui: &'a mut Ui, t: Theme) -> W<'a> { let p = ui.painter().clone(); W { ui, p, t } }
    fn hit(&mut self, r: Rect, id: Id) -> Response {
        self.ui.interact(r, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand)
    }

    pub fn icon_btn(&mut self, r: Rect, id: Id, ic: &'static str, size: f32, on: bool, tip: &str) -> bool {
        let q = self.hit(r, id);
        let h = q.hovered();
        if on || h { self.p.rect_filled(r, 6, if on { alpha(self.t.accent, 0.16) } else { self.t.raise2 }); }
        icon(&self.p, ic, r.center(), size, if on { self.t.accent } else if h { Color32::WHITE } else { self.t.text2 });
        let c = q.clicked();
        if !tip.is_empty() { q.on_hover_text(tip); }
        c
    }
    /// `kind`: 0 plain, 1 primary, 2 danger. Returns the button and its width.
    pub fn btn(&mut self, at: Pos2, h: f32, id: Id, ic: Option<&'static str>, label: &str, kind: u8) -> (Response, f32) {
        let t = self.t;
        let (size, pad) = if h < 34.0 { (11.5, 12.0) } else { (13.0, if kind == 1 { 24.0 } else { 18.0 }) };
        let up = label.to_uppercase();
        let mut fmt = TextFormat::simple(font(HEAD, size), Color32::WHITE);
        fmt.extra_letter_spacing = 1.2;
        let tw = self.p.layout_job(LayoutJob::single_section(up.clone(), fmt)).size().x;
        let iw = if ic.is_some() { 24.0 } else { 0.0 };
        let r = Rect::from_min_size(at, vec2(tw + iw + pad * 2.0, h));
        let q = self.hit(r, id);
        let red = Color32::from_rgb(229, 72, 77);
        let (bg, line, fg) = match (kind, q.hovered()) {
            (1, false) => (t.accent, t.accent, t.deep),
            (1, true) => (t.accent2, t.accent2, t.deep),
            (2, false) => (alpha(red, 0.1), alpha(red, 0.55), Color32::from_rgb(255, 123, 127)),
            (2, true) => (red, red, Color32::WHITE),
            (_, false) => (t.raise2, t.raise3b, Color32::from_gray(238)),
            (_, true) => (t.raise3, Color32::from_gray(85), Color32::from_gray(238)),
        };
        self.p.rect(r, 6, bg, Stroke::new(1.0, line), StrokeKind::Inside);
        if let Some(i) = ic { icon(&self.p, i, pos2(r.left() + pad + 8.0, r.center().y), 16.0, fg); }
        text(&self.p, pos2(r.left() + pad + iw, r.center().y), Align2::LEFT_CENTER, &up, HEAD, size, 1.2, fg, f32::INFINITY);
        (q, r.width())
    }
    pub fn switch(&mut self, r: Rect, id: Id, on: bool) -> bool {
        let q = self.hit(r, id);
        let a = self.ui.ctx().animate_bool_with_time(id.with("a"), on, 0.15);
        self.p.rect_filled(r, 12, self.t.raise3b.lerp_to_gamma(self.t.accent, a));
        self.p.circle_filled(pos2(r.left() + 12.0 + 20.0 * a, r.center().y), 9.0, Color32::from_gray(221 + (34.0 * a) as u8));
        q.clicked()
    }
    /// A slider over 0..=1; gives the new place while it is dragged, and whether it was let go there.
    pub fn slider(&mut self, r: Rect, id: Id, v: f32) -> Option<(f32, bool)> {
        let q = self.ui.interact(r, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let (x0, x1) = (r.left() + 8.0, r.right() - 8.0);
        let done = q.clicked() || q.drag_stopped();
        let at = q.interact_pointer_pos().or_else(|| done.then(|| self.ui.ctx().pointer_latest_pos()).flatten());
        let new = at.map(|m| ((m.x - x0) / (x1 - x0)).clamp(0.0, 1.0));
        let x = x0 + (x1 - x0) * new.unwrap_or(v).clamp(0.0, 1.0);
        let y = r.center().y;
        let track = Rect::from_min_max(pos2(r.left(), y - 3.0), pos2(r.right(), y + 3.0));
        self.p.rect(track, 3, self.t.raise3, Stroke::new(1.0, self.t.raise4), StrokeKind::Inside);
        self.p.rect_filled(track.with_max_x(x), 3, self.t.accent);
        self.p.circle_filled(pos2(x, y), if q.hovered() || q.dragged() { 8.5 } else { 7.5 }, self.t.accent);
        new.map(|v| (v, done))
    }
    pub fn bind(&mut self, r: Rect, id: Id, label: &str) -> bool {
        let q = self.hit(r, id);
        self.p.rect(r, 6, self.t.panel2, Stroke::new(1.0, if q.hovered() { self.t.accent } else { self.t.line }), StrokeKind::Inside);
        text(&self.p, r.center(), Align2::CENTER_CENTER, label, UI, 13.0, 0.0, self.t.text, r.width() - 16.0);
        q.clicked()
    }
    pub fn select(&mut self, r: Rect, id: Id, opts: &[(String, String)], value: &str) -> Option<String> {
        let t = self.t;
        let q = self.hit(r, id);
        let open = Popup::is_id_open(self.ui.ctx(), id.with("pop"));
        let line = if open { t.accent } else if q.hovered() { t.raise4 } else { t.line };
        self.p.rect(r, 6, t.panel, Stroke::new(1.0, line), StrokeKind::Inside);
        let label = opts.iter().find(|o| o.0 == value).map_or(value, |o| o.1.as_str());
        text(&self.p, pos2(r.left() + 11.0, r.center().y), Align2::LEFT_CENTER, label, UI, 13.0, 0.0, t.text, r.width() - 40.0);
        let c = pos2(r.right() - 15.0, r.center().y);
        self.p.add(Shape::convex_polygon(vec![c + vec2(-4.5, -2.5), c + vec2(4.5, -2.5), c + vec2(0.0, 3.0)], Color32::from_gray(153), Stroke::NONE));
        let mut out = None;
        Popup::menu(&q).id(id.with("pop")).gap(4.0).width(r.width()).frame(pop_frame(t)).show(|ui| {
            ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for (v, l) in opts {
                    if pop_item(ui, t, r.width() - 10.0, l, "", v == value) { out = Some(v.clone()); }
                }
            });
        });
        out
    }
    pub fn field(&mut self, r: Rect, id: Id, s: &mut String, hint: &str, bg: Color32) -> Response {
        let focus = self.ui.memory(|m| m.has_focus(id));
        self.p.rect(r, 6, bg, Stroke::new(1.0, if focus { self.t.accent } else { self.t.line }), StrokeKind::Inside);
        self.edit(r.shrink2(vec2(10.0, 0.0)), id, s, hint)
    }
    /// A field to type in, with an arrow at its end that lists names to choose from.
    pub fn combo(&mut self, r: Rect, id: Id, s: &mut String, hint: &str, opts: &[String], bg: Color32) -> Response {
        let t = self.t;
        let b = r.with_min_x(r.right() - 34.0);
        let q = self.hit(b, id.with("list"));
        let open = Popup::is_id_open(self.ui.ctx(), id.with("pop"));
        let focus = self.ui.memory(|m| m.has_focus(id));
        self.p.rect(r, 6, bg, Stroke::new(1.0, if focus || open { t.accent } else { t.line }), StrokeKind::Inside);
        let c = b.center();
        self.p.add(Shape::convex_polygon(vec![c + vec2(-4.5, -2.5), c + vec2(4.5, -2.5), c + vec2(0.0, 3.0)], if q.hovered() || open { Color32::WHITE } else { Color32::from_gray(153) }, Stroke::NONE));
        let list = Popup::menu(&q).id(id.with("pop")).anchor(r).gap(4.0).width(r.width()).frame(pop_frame(t)).show(|ui| {
            ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for o in opts {
                    if pop_item(ui, t, r.width() - 10.0, o, "", o == s) { *s = o.clone(); }
                }
            });
        });
        // Over a form that keeps itself on top, also when opened again.
        if let Some(l) = list { self.ui.ctx().move_to_top(l.response.layer_id); }
        self.edit(r.with_max_x(b.left()).shrink2(vec2(10.0, 0.0)), id, s, hint)
    }
    pub fn edit(&mut self, r: Rect, id: Id, s: &mut String, hint: &str) -> Response {
        let e = TextEdit::singleline(s).id(id).frame(Frame::NONE).margin(Margin::ZERO).font(font(UI, 14.0)).text_color(self.t.text)
            .hint_text(RichText::new(hint).font(font(UI, 14.0)).color(self.t.text3)).vertical_align(Align::Center).desired_width(r.width());
        self.ui.put(r, e)
    }
}
pub fn pop_frame(t: Theme) -> Frame {
    Frame::new().fill(t.raise1).stroke(Stroke::new(1.0, t.raise3b)).corner_radius(6).inner_margin(5)
        .shadow(Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(140) })
}
pub fn pop_item(ui: &mut Ui, t: Theme, w: f32, label: &str, sub: &str, on: bool) -> bool {
    let (r, q) = ui.allocate_exact_size(vec2(w, if sub.is_empty() { 30.0 } else { 52.0 }), Sense::click());
    let p = ui.painter();
    if q.hovered() { p.rect_filled(r, 4, t.raise3); }
    let col = if on { t.accent } else if q.hovered() { Color32::WHITE } else { t.text };
    if sub.is_empty() {
        text(p, r.left_center() + vec2(9.0, 0.0), Align2::LEFT_CENTER, label, UI, 13.0, 0.0, col, w - 16.0);
    } else {
        text(p, r.left_top() + vec2(9.0, 7.0), Align2::LEFT_TOP, label, UI, 14.0, 0.0, col, w - 16.0);
        text(p, r.left_top() + vec2(9.0, 28.0), Align2::LEFT_TOP, sub, UI, 12.0, 0.0, t.text3, w - 16.0);
    }
    q.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
