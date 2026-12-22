use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};
use std::collections::HashMap;

#[path = "present/export.rs"]
pub mod export;
#[path = "present/model.rs"]
pub mod model;
use export::Media;
use model::*;

#[derive(Clone)]
enum Drag {
    None,
    Move { from: P, orig: Vec<Obj> },
    Resize { h: usize, orig: Obj },
    Rotate { orig: Obj },
    End { which: u8, orig: Obj },
    Marquee { from: P },
    Create { kind: Kind, from: P },
}

pub struct Present {
    deck: Deck,
    hist: crate::ui::history::History<Deck>,
    media: Media,
    rev: u64,
    cur: usize,
    sel: Vec<u64>,
    edit: Option<u64>,
    drag: Drag,
    guides: Vec<Guide>,
    marquee: Option<B>,
    clip: Vec<Obj>,
    tool: Option<Kind>,
    tex: HashMap<String, egui::TextureHandle>,
    todo: Vec<&'static str>,
    play: bool,
    step: u32,
    t0: f64,
    prev: Option<usize>,
    notes: bool,
    presenter: bool,
    remote: (bool, bool, bool),
    started: f64,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Present::fresh())
}
impl Present {
    /// One slide per heading: a first `#` makes the title slide, a heading with bullets a content slide, a lone heading a section slide.
    fn import_markdown(&mut self, text: &str) -> bool {
        let mut chunks: Vec<Vec<&str>> = vec![];
        for line in text.lines() {
            if line.trim_start().starts_with('#') {
                chunks.push(vec![line]);
            } else if let Some(c) = chunks.last_mut() {
                c.push(line);
            }
        }
        if chunks.is_empty() {
            return false;
        }
        let mut deck = Deck::default();
        deck.slides.clear();
        for (i, c) in chunks.iter().enumerate() {
            let body = c.iter().skip(1).filter(|l| !l.trim().is_empty()).count();
            let layout: u8 = if i == 0 {
                0
            } else if body == 0 {
                2
            } else {
                1
            };
            let src = c.join("\n");
            let objs = from_markdown(&src, layout, &mut deck.next_id);
            deck.slides.push(Slide { objs, ..Default::default() });
        }
        self.deck = deck;
        self.cur = 0;
        self.sel.clear();
        true
    }
}

fn c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}
fn fit(r: Rect) -> Rect {
    let w = r.width().min(r.height() * SW / SH);
    Rect::from_center_size(r.center(), vec2(w, w * SH / SW))
}
fn key_for(bytes: &[u8], ext: &str) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes.iter().step_by((bytes.len() / 4096).max(1)) {
        h = (h ^ *b as u64).wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}{}.{ext}", bytes.len())
}

struct View<'a> {
    r: Rect,
    th: &'static Theme,
    tex: &'a HashMap<String, egui::TextureHandle>,
    hide: Option<u64>,
    hints: bool,
    build: Option<(u32, f32)>,
    alpha: f32,
}
impl View<'_> {
    fn k(&self) -> f32 {
        self.r.width() / SW
    }
    fn sp(&self, p: P) -> Pos2 {
        pos2(self.r.left() + p[0] * self.k(), self.r.top() + p[1] * self.k())
    }
}

fn text_job(o: &Obj, th: &Theme, k: f32, hint: Option<&str>) -> egui::text::LayoutJob {
    let face = face(o.font, th);
    let size = (o.size * k).max(1.0);
    let col = if hint.is_some() { c32(Col::T(2).rgba(th)) } else { c32(o.color.rgba(th)) };
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ((o.w - 2.0 * export::pad(o)) * k).max(4.0);
    job.halign = match o.align {
        1 => egui::Align::Center,
        2 => egui::Align::RIGHT,
        _ => egui::Align::LEFT,
    };
    let fam = |bold: bool| {
        if face == 2 {
            egui::FontFamily::Monospace
        } else if bold {
            theme::semibold()
        } else {
            egui::FontFamily::Proportional
        }
    };
    let text = hint.unwrap_or(&o.text);
    let paras: Vec<&str> = text.split('\n').collect();
    for (i, p) in paras.iter().enumerate() {
        let (lvl, t) = indent(p);
        let lead = lvl as f32 * 1.2 * size;
        let base = egui::TextFormat { font_id: egui::FontId::new(size, fam(o.bold)), color: col, italics: o.italic, ..Default::default() };
        let mut first = true;
        if hint.is_none()
            && let Some((m, _)) = export::marker(o, &paras, i)
        {
            job.append(&format!("{m}  "), lead, egui::TextFormat { color: c32(Col::T(3).rgba(th)), ..base.clone() });
            first = false;
        }
        for (s, f) in spans(t) {
            job.append(
                &s,
                if first { lead } else { 0.0 },
                egui::TextFormat {
                    font_id: egui::FontId::new(size, fam(o.bold || f & 1 != 0)),
                    italics: o.italic || f & 2 != 0,
                    ..base.clone()
                },
            );
            first = false;
        }
        if i + 1 < paras.len() {
            job.append("\n", 0.0, base);
        }
    }
    job
}

fn local_poly(o: &Obj) -> Vec<P> {
    let (hw, hh) = (o.w / 2.0, o.h / 2.0);
    match o.kind {
        Kind::Ellipse => (0..48)
            .map(|i| {
                let a = i as f32 / 48.0 * std::f32::consts::TAU;
                [a.cos() * hw, a.sin() * hh]
            })
            .collect(),
        Kind::Round => {
            let r = export::round_r(o);
            let mut v = vec![];
            for (cx, cy, a0) in [(hw - r, -hh + r, -90.0f32), (hw - r, hh - r, 0.0), (-hw + r, hh - r, 90.0), (-hw + r, -hh + r, 180.0)] {
                for s in 0..=6 {
                    let a = (a0 + s as f32 * 15.0).to_radians();
                    v.push([cx + a.cos() * r, cy + a.sin() * r]);
                }
            }
            v
        }
        _ => o.polygon(),
    }
}

fn paint_obj(p: &egui::Painter, ctx: &egui::Context, o: &Obj, v: &View, alpha: f32) {
    let th = v.th;
    let k = v.k();
    let a = |c: Color32| c.gamma_multiply(alpha);
    if o.kind.is_line() {
        let (s, _) = o.ends();
        let e = export::line_end(o);
        let col = a(c32(o.stroke.rgba(th)));
        p.line_segment([v.sp(s), v.sp(e)], Stroke::new((o.stroke_w * k).max(1.0), col));
        if o.kind == Kind::Arrow {
            p.add(egui::Shape::convex_polygon(export::head(o).iter().map(|q| v.sp(*q)).collect(), col, Stroke::NONE));
        }
        return;
    }
    if o.kind == Kind::Image {
        if let Some(t) = v.tex.get(&o.media) {
            let c = o.corners();
            let mut m = egui::Mesh::with_texture(t.id());
            let tint = crate::theme::NO_TINT.gamma_multiply(alpha);
            for (q, uv) in c.iter().zip([pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 1.0), pos2(0.0, 1.0)]) {
                m.vertices.push(egui::epaint::Vertex { pos: v.sp(*q), uv, color: tint });
            }
            m.indices = vec![0, 1, 2, 0, 2, 3];
            p.add(m);
        } else {
            let c: Vec<Pos2> = o.corners().iter().map(|q| v.sp(*q)).collect();
            p.add(egui::Shape::convex_polygon(c, a(crate::theme::SELECTED), Stroke::NONE));
        }
        if o.stroke.visible(th) {
            p.add(egui::Shape::closed_line(
                o.corners().iter().map(|q| v.sp(*q)).collect(),
                Stroke::new((o.stroke_w * k).max(1.0), a(c32(o.stroke.rgba(th)))),
            ));
        }
        return;
    }
    let pts: Vec<Pos2> = local_poly(o).iter().map(|l| v.sp(o.to_world(*l))).collect();
    if o.fill.visible(th) {
        if o.kind == Kind::Star {
            let c = v.sp(o.center());
            let col = a(c32(o.fill.rgba(th)));
            let mut m = egui::Mesh::default();
            m.colored_vertex(c, col);
            for q in &pts {
                m.colored_vertex(*q, col);
            }
            let n = pts.len() as u32;
            for i in 0..n {
                m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
            }
            p.add(m);
        } else {
            p.add(egui::Shape::convex_polygon(pts.clone(), a(c32(o.fill.rgba(th))), Stroke::NONE));
        }
    }
    if o.stroke.visible(th) {
        p.add(egui::Shape::closed_line(pts, Stroke::new((o.stroke_w * k).max(1.0), a(c32(o.stroke.rgba(th))))));
    }
    if o.kind.holds_text() && v.hide != Some(o.id) {
        let hint = (o.text.is_empty() && o.ph > 0 && v.hints).then(|| match o.ph {
            1 => "Click to add a title",
            2 => "Click to add a subtitle",
            _ => "Click to add text",
        });
        if o.text.is_empty() && hint.is_none() {
            return;
        }
        let g = ctx.fonts_mut(|f| f.layout_job(text_job(o, th, k, hint)));
        let pad = export::pad(o);
        let (hw, hh) = (o.w / 2.0 - pad, o.h / 2.0 - pad);
        let gh = g.size().y / k;
        let ly = -hh
            + match o.valign {
                1 => (2.0 * hh - gh) / 2.0,
                2 => 2.0 * hh - gh,
                _ => 0.0,
            };
        let lx = match o.align {
            1 => 0.0,
            2 => hw,
            _ => -hw,
        };
        let at = v.sp(o.to_world([lx, ly]));
        let col = c32(o.color.rgba(th));
        p.add(egui::epaint::TextShape::new(at, g, col).with_angle(o.rot.to_radians()).with_opacity_factor(alpha));
    }
}

fn paint_slide(p: &egui::Painter, ctx: &egui::Context, deck: &Deck, i: usize, v: &View) {
    let Some(s) = deck.slides.get(i) else { return };
    p.rect_filled(v.r, 0.0, c32(export::bg_of(deck, i).rgba(v.th)).gamma_multiply(v.alpha));
    if !deck.bg_media.is_empty()
        && let Some(t) = v.tex.get(&deck.bg_media)
    {
        let sz = t.size_vec2();
        let k = (v.r.width() / sz.x).max(v.r.height() / sz.y);
        let uvw = v.r.width() / (sz.x * k);
        let uvh = v.r.height() / (sz.y * k);
        p.image(t.id(), v.r, Rect::from_center_size(pos2(0.5, 0.5), vec2(uvw, uvh)), crate::theme::NO_TINT.gamma_multiply(v.alpha));
    }
    let p = p.with_clip_rect(v.r.intersect(p.clip_rect()));
    for o in &s.objs {
        let mut alpha = v.alpha;
        let mut off = vec2(0.0, 0.0);
        if let Some((step, t)) = v.build
            && o.build > 0
        {
            if o.step > step {
                continue;
            }
            if o.step == step {
                let u = (t / 0.45).clamp(0.0, 1.0);
                let e = 1.0 - (1.0 - u).powi(3);
                match o.build {
                    2 => alpha *= e,
                    3 => {
                        alpha *= e;
                        off = vec2(0.0, (1.0 - e) * v.r.height() * 0.6);
                    }
                    _ => {}
                }
            }
        }
        if off == vec2(0.0, 0.0) {
            paint_obj(&p, ctx, o, v, alpha);
        } else {
            let v2 = View { r: v.r.translate(off), th: v.th, tex: v.tex, hide: v.hide, hints: v.hints, build: None, alpha: v.alpha };
            paint_obj(&p, ctx, o, &v2, alpha);
        }
    }
}

impl Present {
    fn fresh() -> Present {
        Present {
            deck: Deck::default(),
            hist: crate::ui::history::History::new(Deck::default(), 200),
            media: Media::new(),
            rev: 0,
            cur: 0,
            sel: vec![],
            edit: None,
            drag: Drag::None,
            guides: vec![],
            marquee: None,
            clip: vec![],
            tool: None,
            tex: HashMap::new(),
            todo: vec![],
            play: false,
            step: 0,
            t0: 0.0,
            prev: None,
            notes: true,
            presenter: true,
            remote: (false, false, false),
            started: 0.0,
        }
    }
    fn slide(&mut self) -> &mut Slide {
        self.cur = self.cur.min(self.deck.slides.len().saturating_sub(1));
        &mut self.deck.slides[self.cur]
    }
    fn objs(&self) -> &[Obj] {
        self.deck.slides.get(self.cur).map_or(&[], |s| &s.objs)
    }
    fn one(&self) -> Option<&Obj> {
        if self.sel.len() == 1 { self.objs().iter().find(|o| o.id == self.sel[0]) } else { None }
    }
    fn each_sel(&mut self, f: impl Fn(&mut Obj)) {
        let sel = self.sel.clone();
        for o in self.slide().objs.iter_mut().filter(|o| sel.contains(&o.id)) {
            f(o);
        }
    }
    fn textures(&mut self, ctx: &egui::Context) {
        for k in self.deck.uses_media() {
            if self.tex.contains_key(&k) {
                continue;
            }
            if let Some(b) = self.media.get(&k)
                && let Ok(img) = crate::imgfmt::load(b)
            {
                let img = img.to_rgba8();
                let (w, h) = img.dimensions();
                self.tex.insert(
                    k.clone(),
                    crate::ui::texture::upload(ctx, format!("present-{k}"), [w as usize, h as usize], &img, egui::TextureOptions::LINEAR),
                );
            }
        }
    }
    fn add_image(&mut self, bytes: Vec<u8>, ext: &str, at: Option<P>) {
        let bytes = crate::imgfmt::web_bytes(bytes);
        let ext = if bytes.starts_with(b"\x89PNG") { "png" } else { ext };
        let Ok((w, h)) = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|_| ())
            .and_then(|r| r.into_dimensions().map_err(|_| ()))
        else {
            notify(Level::Warn, "That picture could not be read. Use a PNG, JPG, WebP, GIF or BMP file".to_string());
            return;
        };
        let key = key_for(&bytes, ext);
        self.media.insert(key.clone(), bytes);
        let k = (1200.0 / w as f32).min(700.0 / h as f32).min(1.0);
        let (ow, oh) = (w as f32 * k, h as f32 * k);
        let c = at.unwrap_or([SW / 2.0, SH / 2.0]);
        let id = self.deck.fresh();
        let mut o = Obj::shape(id, Kind::Image, [c[0] - ow / 2.0, c[1] - oh / 2.0, ow, oh]);
        o.media = key;
        o.fill = NONE;
        o.stroke = NONE;
        self.slide().objs.push(o);
        self.sel = vec![id];
    }
    fn insert(&mut self, kind: Kind, b: [f32; 4]) {
        let id = self.deck.fresh();
        let o = if kind == Kind::Text {
            let mut o = Obj::text_box(id, b, "", 40.0);
            o.ph = 3;
            o
        } else {
            let mut o = Obj::shape(id, kind, b);
            if kind.is_line() {
                o.stroke = Col::T(1);
                o.stroke_w = 6.0;
            }
            o
        };
        let txt = kind == Kind::Text;
        self.slide().objs.push(o);
        self.sel = vec![id];
        if txt {
            self.edit = Some(id);
        }
    }
    fn delete_sel(&mut self) {
        let sel = std::mem::take(&mut self.sel);
        self.slide().objs.retain(|o| !sel.contains(&o.id));
        self.edit = None;
    }
    fn copy_sel(&mut self) {
        let sel = self.sel.clone();
        self.clip = self.objs().iter().filter(|o| sel.contains(&o.id)).cloned().collect();
    }
    fn paste(&mut self) {
        if self.clip.is_empty() {
            return;
        }
        let ids: Vec<u64> = self.clip.iter().map(|o| o.id).collect();
        let mut next = self.deck.next_id;
        let mut v = duplicate(&self.clip, &ids, &mut next, 30.0);
        self.deck.next_id = next;
        for o in &self.clip {
            let _ = o;
        }
        self.sel = v.iter().map(|o| o.id).collect();
        self.slide().objs.append(&mut v);
        self.clip = self.objs().iter().filter(|o| self.sel.contains(&o.id)).cloned().collect();
    }
    fn dup(&mut self) {
        let sel = self.sel.clone();
        let mut next = self.deck.next_id;
        let mut v = duplicate(self.objs(), &sel, &mut next, 30.0);
        self.deck.next_id = next;
        self.sel = v.iter().map(|o| o.id).collect();
        self.slide().objs.append(&mut v);
    }
    fn group(&mut self, on: bool) {
        let g = if on { self.deck.fresh() } else { 0 };
        self.each_sel(|o| o.group = g);
    }

    fn run(&mut self, what: &str, ctx: &egui::Context) {
        let name = "slides";
        match what {
            "play" | "playhere" => {
                if what == "play" {
                    self.cur = 0;
                }
                self.play = true;
                self.step = 0;
                self.prev = None;
                self.remote = (false, false, false);
                self.t0 = ctx.input(|i| i.time);
                self.started = self.t0;
                self.edit = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
            }
            "stop" => {
                self.play = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            "pdf" => {
                let b = export::pdf(&self.deck, &self.media, 1920);
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export PDF")
                            .add_filter("PDF", &["pdf"])
                            .set_file_name(format!("{name}.pdf"))
                    },
                    b,
                );
            }
            "pptx" => {
                let b = export::pptx(&self.deck, &self.media);
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export PowerPoint")
                            .add_filter("PowerPoint", &["pptx"])
                            .set_file_name(format!("{name}.pptx"))
                    },
                    b,
                );
            }
            "html" => {
                let b = export::html(&self.deck, &self.media).into_bytes();
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export a web page")
                            .add_filter("Web page", &["html"])
                            .set_file_name(format!("{name}.html"))
                    },
                    b,
                );
            }
            "png" => crate::ui::files::export_folder("present_png", || {
                crate::ui::files::Dialog::new().set_title("Folder for the slide pictures")
            }),
            "image" => crate::ui::files::pick("present_img", || {
                crate::ui::files::Dialog::new().set_title("Insert a picture").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "bgimage" => crate::ui::files::pick("present_bg", || {
                crate::ui::files::Dialog::new().set_title("Background picture for every slide").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "undo" => {
                if self.hist.step(&mut self.deck, false) {
                    self.sel.clear();
                    self.edit = None;
                }
            }
            "redo" => {
                if self.hist.step(&mut self.deck, true) {
                    self.sel.clear();
                    self.edit = None;
                }
            }
            "new" => {
                let s = self.deck.slide_from_layout(1);
                self.cur = (self.cur + 1).min(self.deck.slides.len());
                self.deck.slides.insert(self.cur, s);
                self.sel.clear();
            }
            "dupslide" => {
                let mut s = self.deck.slides[self.cur].clone();
                for o in &mut s.objs {
                    o.id = self.deck.fresh();
                }
                self.deck.slides.insert(self.cur + 1, s);
                self.cur += 1;
            }
            "delslide" => {
                if self.deck.slides.len() > 1 {
                    self.deck.slides.remove(self.cur);
                    self.cur = self.cur.min(self.deck.slides.len() - 1);
                    self.sel.clear();
                }
            }
            "up" => {
                if self.cur > 0 {
                    self.deck.slides.swap(self.cur, self.cur - 1);
                    self.cur -= 1;
                }
            }
            "down" => {
                if self.cur + 1 < self.deck.slides.len() {
                    self.deck.slides.swap(self.cur, self.cur + 1);
                    self.cur += 1;
                }
            }
            _ => {}
        }
    }

    fn col_menu(ui: &mut egui::Ui, th: &Theme, cur: Col, none: bool) -> Option<Col> {
        let mut out = None;
        ui.label(egui::RichText::new("Theme").small().color(theme::TEXT_MUTED));
        ui.horizontal(|ui| {
            for i in 0..5u8 {
                let c = Col::T(i);
                if ui
                    .add_sized(
                        [22.0, 22.0],
                        crate::theme::kit::Button::new("")
                            .wrap_mode(egui::TextWrapMode::Extend)
                            .fill(c32(c.rgba(th)))
                            .min_size(vec2(22.0, 22.0))
                            .selected(cur == c),
                    )
                    .on_hover_text(SLOTS[i as usize])
                    .clicked()
                {
                    out = Some(c);
                }
            }
        });
        ui.label(egui::RichText::new("Colours").small().color(theme::TEXT_MUTED));
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(170.0);
            for c in [
                [255, 255, 255],
                [20, 20, 22],
                [128, 128, 132],
                [220, 60, 50],
                [240, 140, 40],
                [240, 200, 60],
                [80, 170, 90],
                [50, 160, 170],
                [60, 110, 210],
                [140, 90, 200],
            ] {
                if ui
                    .add_sized(
                        [22.0, 22.0],
                        crate::theme::kit::Button::new("")
                            .wrap_mode(egui::TextWrapMode::Extend)
                            .fill(Color32::from_rgb(c[0], c[1], c[2]))
                            .min_size(vec2(22.0, 22.0)),
                    )
                    .clicked()
                {
                    out = Some(Col::C([c[0], c[1], c[2], 255]));
                }
            }
        });
        let mut rgba = c32(cur.rgba(th));
        ui.horizontal(|ui| {
            ui.label("Custom");
            if crate::theme::kit::color_edit_button_srgba(ui, &mut rgba).changed() {
                out = Some(Col::C(rgba.to_srgba_unmultiplied()));
            }
        });
        if none && crate::ui::menu::item(ui, "close", "None").clicked() {
            out = Some(NONE);
        }
        out
    }

    fn format_bar(&mut self, ui: &mut egui::Ui) {
        let th = theme(self.deck.theme);
        ui.spacing_mut().item_spacing.x = 4.0;
        if self.sel.is_empty() {
            ui.label(egui::RichText::new("Slide").color(theme::TEXT_MUTED));
            crate::theme::kit::menu_button(ui, "Layout ▾", |ui| {
                for (i, (n, tip)) in LAYOUTS.iter().enumerate() {
                    if crate::ui::menu::item(ui, "", &n).on_hover_text(*tip).clicked() {
                        let mut next = self.deck.next_id;
                        apply_layout(self.slide(), i, &mut next);
                        self.deck.next_id = next;
                        ui.close();
                    }
                }
            });
            let bg = self.deck.slides[self.cur].bg.unwrap_or(export::bg_of(&self.deck, self.cur));
            let r = ui
                .add(crate::theme::kit::Button::new("Background").fill(c32(bg.rgba(th)).gamma_multiply(0.5)))
                .on_hover_text("This slide's background colour");
            crate::ui::menu::of(&r).show(|ui| {
                if let Some(c) = Self::col_menu(ui, th, bg, false) {
                    self.slide().bg = Some(c);
                }
                if crate::ui::menu::item(ui, "portrait", "Use the deck's background").clicked() {
                    self.slide().bg = None;
                }
            });
            let tr = self.deck.slides[self.cur].trans;
            crate::theme::kit::menu_button(ui, format!("Transition: {} ▾", TRANSITIONS[(tr as usize).min(TRANSITIONS.len() - 1)]), |ui| {
                for (i, n) in TRANSITIONS.iter().enumerate() {
                    if crate::ui::menu::choice(ui, tr as usize == i, &n).clicked() {
                        self.slide().trans = i as u8;
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("How this slide comes in when you play");
            ui.separator();
            ui.label(egui::RichText::new("Deck").color(theme::TEXT_MUTED));
            crate::theme::kit::menu_button(ui, format!("Theme: {} ▾", th.name), |ui| {
                for (i, t) in THEMES.iter().enumerate() {
                    ui.horizontal(|ui| {
                        for c in t.c {
                            let (r, _) = ui.allocate_exact_size(vec2(12.0, 18.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                        }
                        if crate::theme::kit::selectable_label(ui, self.deck.theme as usize == i, t.name).clicked() {
                            self.deck.theme = i as u8;
                            ui.close();
                        }
                    });
                }
            });
            crate::theme::kit::menu_button(ui, "Master background ▾", |ui| {
                let cur = self.deck.bg.unwrap_or(Col::T(0));
                if let Some(c) = Self::col_menu(ui, th, cur, false) {
                    self.deck.bg = Some(c);
                }
                ui.separator();
                if crate::ui::menu::item(ui, "portrait", "Picture behind every slide…").clicked() {
                    self.todo.push("bgimage");
                    ui.close();
                }
                if !self.deck.bg_media.is_empty() && crate::ui::menu::item(ui, "delete", "Remove the picture").clicked() {
                    self.deck.bg_media.clear();
                }
            });
            return;
        }
        let Some(o) = self.objs().iter().find(|o| self.sel.contains(&o.id)).cloned() else { return };
        ui.label(
            egui::RichText::new(if self.sel.len() > 1 { format!("{} objects", self.sel.len()) } else { o.kind.name().to_string() })
                .color(theme::TEXT_MUTED),
        );
        if !o.kind.is_line() && o.kind != Kind::Image {
            let r =
                ui.add(crate::theme::kit::Button::new("Fill").fill(c32(o.fill.rgba(th)).gamma_multiply(0.6))).on_hover_text("Fill colour");
            crate::ui::menu::of(&r).show(|ui| {
                if let Some(c) = Self::col_menu(ui, th, o.fill, true) {
                    self.each_sel(|q| q.fill = c);
                }
            });
        }
        let r = ui
            .add(crate::theme::kit::Button::new(if o.kind.is_line() { "Line" } else { "Border" }))
            .on_hover_text("Line colour and thickness");
        crate::ui::menu::of(&r).show(|ui| {
            if let Some(c) = Self::col_menu(ui, th, o.stroke, !o.kind.is_line()) {
                self.each_sel(|q| q.stroke = c);
            }
            let mut w = o.stroke_w;
            if ui.add(crate::theme::kit::Slider::new(&mut w, 1.0..=40.0).text("Thickness")).changed() {
                self.each_sel(|q| q.stroke_w = w);
            }
        });
        if o.kind.holds_text() {
            ui.separator();
            crate::theme::kit::menu_button(ui, FONTS[o.font as usize % 4], |ui| {
                for (i, f) in FONTS.iter().enumerate() {
                    if crate::ui::menu::choice(ui, o.font as usize == i, &f).clicked() {
                        self.each_sel(|q| q.font = i as u8);
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text("Font");
            if crate::theme::icon_btn(ui, "minus", "").on_hover_text("Smaller").clicked() {
                self.each_sel(|q| q.size = (q.size / 1.12).max(8.0));
            }
            crate::theme::kit::menu_button(ui, format!("{:.0}", o.size), |ui| {
                for z in [20.0, 28.0, 36.0, 44.0, 56.0, 72.0, 96.0, 128.0, 180.0] {
                    if crate::ui::menu::item(ui, "", &format!("{z:.0}")).clicked() {
                        self.each_sel(|q| q.size = z);
                        ui.close();
                    }
                }
            });
            if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Bigger").clicked() {
                self.each_sel(|q| q.size = (q.size * 1.12).min(400.0));
            }
            if ui
                .add(crate::theme::kit::Button::new(egui::RichText::new("B").strong()).selected(o.bold))
                .on_hover_text("Bold (Ctrl+B)")
                .clicked()
            {
                let b = !o.bold;
                self.each_sel(|q| q.bold = b);
            }
            if ui
                .add(crate::theme::kit::Button::new(egui::RichText::new("I").italics()).selected(o.italic))
                .on_hover_text("Italic (Ctrl+I)")
                .clicked()
            {
                let b = !o.italic;
                self.each_sel(|q| q.italic = b);
            }
            let r = ui
                .add(crate::theme::kit::Button::new(egui::RichText::new("A").strong().color(c32(o.color.rgba(th)))))
                .on_hover_text("Text colour");
            crate::ui::menu::of(&r).show(|ui| {
                if let Some(c) = Self::col_menu(ui, th, o.color, false) {
                    self.each_sel(|q| q.color = c);
                }
            });
            for (a, g, tip) in [(0u8, "⬅", "Align left"), (1, "↔", "Centre"), (2, "➡", "Align right")] {
                if ui.add(crate::theme::kit::Button::new(g).selected(o.align == a)).on_hover_text(tip).clicked() {
                    self.each_sel(|q| q.align = a);
                }
            }
            for (a, g, tip) in [(0u8, "⇑", "Top"), (1, "↕", "Middle"), (2, "⤓", "Bottom")] {
                if ui.add(crate::theme::kit::Button::new(g).selected(o.valign == a)).on_hover_text(tip).clicked() {
                    self.each_sel(|q| q.valign = a);
                }
            }
            for (a, g, tip) in [(1u8, "•≡", "Bullets"), (2, "1≡", "Numbers")] {
                if ui
                    .add(crate::theme::kit::Button::new(g).selected(o.list == a))
                    .on_hover_text(format!("{tip} (Tab / Shift+Tab indents while typing)"))
                    .clicked()
                {
                    let v = if o.list == a { 0 } else { a };
                    self.each_sel(|q| q.list = v);
                }
            }
        }
        ui.separator();
        crate::theme::kit::menu_button(ui, "Arrange ▾", |ui| {
            ui.set_min_width(200.0);
            let sel = self.sel.clone();
            for (h, n) in [(2i8, "Bring to front"), (1, "Bring forward"), (-1, "Send backward"), (-2, "Send to back")] {
                if crate::ui::menu::item(ui, "", &n).clicked() {
                    reorder(&mut self.slide().objs, &sel, h);
                }
            }
            ui.separator();
            for (h, n) in ["Align left", "Align centres", "Align right", "Align tops", "Align middles", "Align bottoms"].iter().enumerate()
            {
                if crate::ui::menu::item(ui, "", &n).on_hover_text("One object: to the slide").clicked() {
                    align(&mut self.slide().objs, &sel, h as u8);
                }
            }
            ui.separator();
            if crate::ui::menu::item_if(ui, sel.len() > 2, "grid", "Distribute across")
                .on_disabled_hover_text("Select at least three things")
                .clicked()
            {
                distribute(&mut self.slide().objs, &sel, false);
            }
            if crate::ui::menu::item_if(ui, sel.len() > 2, "grid", "Distribute down")
                .on_disabled_hover_text("Select at least three things")
                .clicked()
            {
                distribute(&mut self.slide().objs, &sel, true);
            }
            ui.separator();
            if crate::ui::menu::item_if(ui, sel.len() > 1, "group", "Group   Ctrl+G")
                .on_disabled_hover_text("Select at least two things")
                .clicked()
            {
                self.group(true);
            }
            if crate::ui::menu::item(ui, "group", "Ungroup   Ctrl+Shift+G").clicked() {
                self.group(false);
            }
        });
        let next = next_step(self.objs());
        crate::theme::kit::menu_button(ui, format!("Build: {} ▾", BUILDS[o.build as usize % 4]), |ui| {
            for (i, n) in BUILDS.iter().enumerate() {
                if crate::ui::menu::choice(ui, o.build as usize == i, &n).clicked() {
                    let st = if i == 0 {
                        0
                    } else if o.build > 0 {
                        o.step
                    } else {
                        next
                    };
                    self.each_sel(|q| {
                        q.build = i as u8;
                        q.step = st;
                    });
                    ui.close();
                }
            }
            if o.build > 0 {
                let mut st = o.step as i32;
                ui.horizontal(|ui| {
                    ui.label("On click");
                    if ui.add(crate::theme::kit::DragValue::new(&mut st).range(1..=50)).changed() {
                        self.each_sel(|q| q.step = st as u32);
                    }
                });
            }
        })
        .response
        .on_hover_text("How it appears when you play (one click each)");
        if crate::theme::btn_any(ui, egui::RichText::new("Delete").color(theme::DANGER)).on_hover_text("Delete").clicked() {
            self.delete_sel();
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let r = fit(full.shrink(28.0));
        let th = theme(self.deck.theme);
        let k = r.width() / SW;
        let resp = ui.interact(full, egui::Id::unique("present_canvas"), egui::Sense::click_and_drag());
        if (resp.clicked() || resp.drag_started())
            && let Some(f) = ctx.memory(|m| m.focused())
        {
            ctx.memory_mut(|m| m.surrender_focus(f));
        }
        let to_slide = |q: Pos2| -> P { [(q.x - r.left()) / k, (q.y - r.top()) / k] };
        let sp = |q: P| pos2(r.left() + q[0] * k, r.top() + q[1] * k);
        let p = ui.painter().clone();
        p.rect_filled(r.translate(vec2(0.0, 6.0)).expand(2.0), 4.0, crate::theme::a(crate::theme::SHADOW, 90));
        crate::wallpaper::exclude(r);
        let v = View { r, th, tex: &self.tex, hide: self.edit, hints: true, build: None, alpha: 1.0 };
        paint_slide(&p, &ctx, &self.deck, self.cur, &v);
        let drops: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        let at = ctx.input(|i| i.pointer.hover_pos()).filter(|q| r.contains(*q)).map(to_slide);
        for d in drops {
            let ext = d.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if crate::imgfmt::is_ext(&ext)
                && let Ok(b) = std::fs::read(&d)
            {
                self.add_image(b, &ext, at);
            }
        }
        let pointer = resp.interact_pointer_pos().or(ctx.input(|i| i.pointer.hover_pos()));
        let mods = ctx.input(|i| i.modifiers);
        let tol = 6.0 / k;
        let one = self.one().cloned();
        let handles: Vec<(usize, Pos2)> = match &one {
            Some(o) if !o.kind.is_line() => (0..8).map(|h| (h, sp(o.to_world([HX[h] * o.w / 2.0, HY[h] * o.h / 2.0])))).collect(),
            _ => vec![],
        };
        let knob = one.as_ref().filter(|o| !o.kind.is_line()).map(|o| sp(o.to_world([0.0, -o.h / 2.0 - 28.0 / k])));
        let ends = one.as_ref().filter(|o| o.kind.is_line()).map(|o| {
            let (a, b) = o.ends();
            [sp(a), sp(b)]
        });
        if resp.drag_started() || (resp.clicked() && matches!(self.drag, Drag::None)) {
            if let Some(q) = pointer {
                let s = to_slide(q);
                let edit_hit = self.edit.and_then(|id| self.objs().iter().find(|o| o.id == id)).is_some_and(|o| o.hit(s, tol));
                if !edit_hit {
                    self.edit = None;
                }
                if edit_hit {
                } else if let Some(kind) = self.tool {
                    self.drag = Drag::Create { kind, from: s };
                } else if let (Some(o), Some(kb)) = (&one, knob)
                    && kb.distance(q) < 10.0
                {
                    self.drag = Drag::Rotate { orig: o.clone() };
                } else if let (Some(o), Some(h)) = (&one, handles.iter().find(|h| h.1.distance(q) < 8.0)) {
                    self.drag = Drag::Resize { h: h.0, orig: o.clone() };
                } else if let (Some(o), Some(e)) = (&one, ends.and_then(|e| e.iter().position(|x| x.distance(q) < 9.0))) {
                    self.drag = Drag::End { which: e as u8, orig: o.clone() };
                } else if r.contains(q)
                    && let Some(i) = hit_top(self.objs(), s, tol)
                {
                    let id = self.objs()[i].id;
                    if mods.shift {
                        if self.sel.contains(&id) {
                            let g = with_groups(self.objs(), &[id]);
                            self.sel.retain(|x| !g.contains(x));
                        } else {
                            let g = with_groups(self.objs(), &[id]);
                            self.sel.extend(g);
                        }
                    } else if !self.sel.contains(&id) {
                        self.sel = with_groups(self.objs(), &[id]);
                    }
                    let sel = self.sel.clone();
                    self.drag = Drag::Move { from: s, orig: self.objs().iter().filter(|o| sel.contains(&o.id)).cloned().collect() };
                } else {
                    if !mods.shift {
                        self.sel.clear();
                    }
                    self.drag = Drag::Marquee { from: s };
                }
            }
        }
        if resp.double_clicked()
            && let Some(q) = pointer
        {
            let s = to_slide(q);
            if let Some(i) = hit_top(self.objs(), s, tol) {
                let (id, t) = (self.objs()[i].id, self.objs()[i].kind.holds_text());
                if t {
                    self.sel = vec![id];
                    self.edit = Some(id);
                }
            }
        }
        if let Some(q) = pointer
            && resp.dragged()
        {
            let s = to_slide(q);
            self.guides.clear();
            match self.drag.clone() {
                Drag::Move { from, orig } => {
                    let (dx, dy) = (s[0] - from[0], s[1] - from[1]);
                    let b = union(orig.iter().map(|o| o.aabb())).unwrap_or([0.0; 4]);
                    let mb = [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy];
                    let ids: Vec<u64> = orig.iter().map(|o| o.id).collect();
                    let (xs, ys) = snap_targets(self.objs(), &ids);
                    let (sx, sy, g) = if mods.alt { (0.0, 0.0, vec![]) } else { snap_box(mb, &xs, &ys, 8.0 / k) };
                    self.guides = g;
                    for o0 in &orig {
                        if let Some(o) = self.slide().objs.iter_mut().find(|o| o.id == o0.id) {
                            o.x = o0.x + dx + sx;
                            o.y = o0.y + dy + sy;
                        }
                    }
                }
                Drag::Resize { h, orig } => {
                    let n = resize(&orig, h, s, mods.shift || orig.kind == Kind::Image);
                    if let Some(o) = self.slide().objs.iter_mut().find(|o| o.id == orig.id) {
                        *o = n;
                    }
                }
                Drag::Rotate { orig } => {
                    let c = orig.center();
                    let mut a = (s[1] - c[1]).atan2(s[0] - c[0]).to_degrees() + 90.0;
                    if mods.shift {
                        a = (a / 15.0).round() * 15.0;
                    }
                    if let Some(o) = self.slide().objs.iter_mut().find(|o| o.id == orig.id) {
                        o.rot = a.rem_euclid(360.0);
                    }
                }
                Drag::End { which, orig } => {
                    let (a, b) = orig.ends();
                    if let Some(o) = self.slide().objs.iter_mut().find(|o| o.id == orig.id) {
                        if which == 0 { o.set_ends(s, b) } else { o.set_ends(a, s) }
                    }
                }
                Drag::Marquee { from } => {
                    self.marquee = Some([from[0], from[1], s[0], s[1]]);
                }
                Drag::Create { kind, from } => {
                    self.marquee = Some([from[0], from[1], s[0], s[1]]);
                    let _ = kind;
                }
                Drag::None => {}
            }
        }
        if resp.drag_stopped() || (resp.clicked() && !matches!(self.drag, Drag::Move { .. } | Drag::None)) {
            match std::mem::replace(&mut self.drag, Drag::None) {
                Drag::Marquee { .. } => {
                    if let Some(m) = self.marquee.take() {
                        let hit = marquee(self.objs(), m);
                        let g = with_groups(self.objs(), &hit);
                        for id in g {
                            if !self.sel.contains(&id) {
                                self.sel.push(id);
                            }
                        }
                    }
                }
                Drag::Create { kind, from } => {
                    let to = pointer.map(to_slide).unwrap_or(from);
                    self.marquee = None;
                    let (x0, y0, x1, y1) = (from[0].min(to[0]), from[1].min(to[1]), from[0].max(to[0]), from[1].max(to[1]));
                    if kind.is_line() {
                        let id = self.deck.fresh();
                        let mut o = Obj::shape(id, kind, [0.0; 4]);
                        o.stroke = Col::T(1);
                        o.stroke_w = 6.0;
                        let b = if (x1 - x0).hypot(y1 - y0) < 10.0 { [from[0] + 300.0, from[1]] } else { to };
                        o.set_ends(from, b);
                        self.slide().objs.push(o);
                        self.sel = vec![id];
                    } else {
                        let b = if x1 - x0 < 10.0 && y1 - y0 < 10.0 {
                            let (w, h) = if kind == Kind::Text { (700.0, 120.0) } else { (360.0, 240.0) };
                            [from[0] - w / 2.0, from[1] - h / 2.0, w, h]
                        } else {
                            [x0, y0, x1 - x0, y1 - y0]
                        };
                        self.insert(kind, b);
                    }
                    self.tool = None;
                }
                _ => {}
            }
            self.guides.clear();
        }
        let ember = theme::ACCENT;
        for o in self.objs().iter().filter(|o| self.sel.contains(&o.id)) {
            if o.kind.is_line() {
                let (a, b) = o.ends();
                p.line_segment([sp(a), sp(b)], Stroke::new(1.0, ember));
            } else {
                p.add(egui::Shape::closed_line(o.corners().iter().map(|c| sp(*c)).collect(), Stroke::new(1.2, ember)));
            }
        }
        if self.edit.is_none() {
            for (_, h) in &handles {
                p.rect_filled(Rect::from_center_size(*h, vec2(9.0, 9.0)), 2.0, crate::theme::TEXT);
                p.rect_stroke(Rect::from_center_size(*h, vec2(9.0, 9.0)), 2.0, Stroke::new(1.0, ember), egui::StrokeKind::Inside);
            }
            if let (Some(kb), Some(o)) = (knob, &one) {
                p.line_segment([sp(o.to_world([0.0, -o.h / 2.0])), kb], Stroke::new(1.0, ember));
                p.circle_filled(kb, 5.0, ember);
            }
            if let Some(e) = ends {
                for x in e {
                    p.circle_filled(x, 5.5, crate::theme::TEXT);
                    p.circle_stroke(x, 5.5, Stroke::new(1.0, ember));
                }
            }
        }
        for g in &self.guides {
            if g.vertical {
                p.line_segment([sp([g.at, 0.0]), sp([g.at, SH])], Stroke::new(1.0, crate::theme::DANGER));
            } else {
                p.line_segment([sp([0.0, g.at]), sp([SW, g.at])], Stroke::new(1.0, crate::theme::DANGER));
            }
        }
        if let Some(m) = self.marquee {
            let rr = Rect::from_two_pos(sp([m[0], m[1]]), sp([m[2], m[3]]));
            p.rect_filled(rr, 0.0, ember.gamma_multiply(0.08));
            p.rect_stroke(rr, 0.0, Stroke::new(1.0, ember), egui::StrokeKind::Inside);
        }
        if self.tool.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            p.text(
                r.center_bottom() + vec2(0.0, 14.0),
                egui::Align2::CENTER_TOP,
                "Drag on the slide to place it (Esc cancels)",
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::TEXT_SECONDARY,
            );
        }
        if let Some(id) = self.edit
            && let Some(i) = self.objs().iter().position(|o| o.id == id)
        {
            let o = self.objs()[i].clone();
            let pad = export::pad(&o) * k;
            let box_r = Rect::from_min_size(sp([o.x, o.y]), vec2(o.w * k, o.h * k)).shrink(pad);
            let face = face(o.font, th);
            let fam = if face == 2 {
                egui::FontFamily::Monospace
            } else if o.bold {
                theme::semibold()
            } else {
                egui::FontFamily::Proportional
            };
            let mut text = o.text.clone();
            let te = crate::theme::kit::TextEdit::multiline(&mut text)
                .id(egui::Id::unique(("present_edit", id)))
                .frame(egui::Frame::NONE)
                .font(egui::FontId::new((o.size * k).max(6.0), fam))
                .text_color(c32(o.color.rgba(th)))
                .desired_width(box_r.width())
                .align(match o.align {
                    1 => egui::Align2::CENTER_TOP,
                    2 => egui::Align2::RIGHT_TOP,
                    _ => egui::Align2::LEFT_TOP,
                })
                .lock_focus(true);
            let out = ui.put(box_r, te);
            if !out.has_focus() && !out.lost_focus() {
                out.request_focus();
            }
            if out.changed() {
                self.slide().objs[i].text = text;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.edit = None;
            }
        }
    }

    fn strip(&mut self, ui: &mut egui::Ui) {
        let w = (ui.available_width() * 0.15).clamp(150.0, 220.0);
        egui::Panel::left("present_strip").default_size(w).size_range(130.0..=280.0).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| {
                let ctx = ui.ctx().clone();
                let th = theme(self.deck.theme);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let tw = ui.available_width() - 26.0;
                    let mut from_to = None;
                    let mut menu_act: Option<(&'static str, usize)> = None;
                    for i in 0..self.deck.slides.len() {
                        let (row, resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), tw * SH / SW + 10.0), egui::Sense::click_and_drag());
                        let tr = Rect::from_min_size(row.min + vec2(22.0, 4.0), vec2(tw, tw * SH / SW));
                        ui.painter().text(
                            pos2(row.left() + 10.0, tr.top()),
                            egui::Align2::CENTER_TOP,
                            format!("{}", i + 1),
                            egui::FontId::proportional(crate::theme::text::SMALL),
                            if i == self.cur { theme::ACCENT } else { theme::TEXT_MUTED },
                        );
                        if ui.is_rect_visible(row) {
                            let v = View { r: tr, th, tex: &self.tex, hide: None, hints: false, build: None, alpha: 1.0 };
                            paint_slide(ui.painter(), &ctx, &self.deck, i, &v);
                        }
                        ui.painter().rect_stroke(
                            tr,
                            3.0,
                            Stroke::new(
                                if i == self.cur { 2.0 } else { 1.0 },
                                if i == self.cur { theme::ACCENT } else { theme::SEPARATOR },
                            ),
                            egui::StrokeKind::Outside,
                        );
                        if resp.clicked() {
                            self.cur = i;
                            self.sel.clear();
                            self.edit = None;
                        }
                        if resp.dragged()
                            && let Some(q) = ctx.pointer_interact_pos()
                        {
                            let h = tw * SH / SW + 10.0;
                            let to =
                                ((q.y - (row.top() - i as f32 * h)) / h).floor().clamp(0.0, (self.deck.slides.len() - 1) as f32) as usize;
                            ui.painter().hline(
                                row.x_range(),
                                if to > i { row.bottom() + (to - i - 1) as f32 * h + h } else { row.top() - (i - to) as f32 * h },
                                Stroke::new(2.0, theme::ACCENT),
                            );
                            if resp.drag_stopped() || ctx.input(|i| i.pointer.any_released()) {
                                from_to = Some((i, to));
                            }
                        }
                        crate::ui::menu::right_click(&resp, |ui| {
                            for (a, icon, l) in [
                                ("new", "plus", "New slide after"),
                                ("dupslide", "duplicate", "Duplicate"),
                                ("up", "up", "Move up"),
                                ("down", "down", "Move down"),
                                ("delslide", "delete", "Delete"),
                            ] {
                                if crate::ui::menu::item(ui, icon, l).clicked() {
                                    menu_act = Some((a, i));
                                    ui.close();
                                }
                            }
                        });
                    }
                    if let Some((a, b)) = from_to
                        && a != b
                    {
                        let s = self.deck.slides.remove(a);
                        self.deck.slides.insert(b, s);
                        self.cur = b;
                    }
                    if let Some((a, i)) = menu_act {
                        self.cur = i;
                        self.run(a, &ctx);
                    }
                    ui.add_space(6.0);
                    if ui.add_sized([ui.available_width(), 28.0], crate::theme::kit::Button::new("+ New slide")).clicked() {
                        self.run("new", &ctx);
                    }
                });
            })
        });
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.edit.is_none() && !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.sel.clear();
            self.tool = None;
        }
        if self.edit.is_some() || ctx.text_edit_focused() {
            return;
        }
        let evs = ctx.input(|i| i.events.clone());
        for e in evs {
            match e {
                egui::Event::Copy => self.copy_sel(),
                egui::Event::Cut => {
                    self.copy_sel();
                    self.delete_sel();
                }
                egui::Event::Paste(t) => {
                    if !self.clip.is_empty() {
                        self.paste();
                    } else if !t.trim().is_empty() {
                        let id = self.deck.fresh();
                        let mut o = Obj::text_box(id, [460.0, 440.0, 1000.0, 200.0], t.trim(), 40.0);
                        o.ph = 0;
                        self.slide().objs.push(o);
                        self.sel = vec![id];
                    }
                }
                _ => {}
            }
        }
        let (m, del) = ctx.input(|i| (i.modifiers, i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)));
        if del && !self.sel.is_empty() {
            self.delete_sel();
        }
        let k = |key| ctx.input(|i| i.key_pressed(key));
        if m.command && k(egui::Key::D) {
            self.dup();
        }
        if m.command && k(egui::Key::G) {
            self.group(!m.shift);
        }
        if m.command && k(egui::Key::A) {
            self.sel = self.objs().iter().map(|o| o.id).collect();
        }
        if m.command && k(egui::Key::Z) {
            self.todo.push(if m.shift { "redo" } else { "undo" });
        }
        if m.command && k(egui::Key::Y) {
            self.todo.push("redo");
        }
        if m.command && k(egui::Key::B) {
            let b = !self.one().is_some_and(|o| o.bold);
            self.each_sel(|q| q.bold = b);
        }
        if m.command && k(egui::Key::I) {
            let b = !self.one().is_some_and(|o| o.italic);
            self.each_sel(|q| q.italic = b);
        }
        if k(egui::Key::Escape) {
            self.sel.clear();
            self.tool = None;
        }
        if k(egui::Key::Enter)
            && let Some(o) = self.one()
            && o.kind.holds_text()
        {
            self.edit = Some(o.id);
        }
        if k(egui::Key::F5) {
            self.todo.push(if m.shift { "playhere" } else { "play" });
        }
        if !m.command {
            if k(egui::Key::T) {
                self.tool = Some(Kind::Text);
            }
            if k(egui::Key::R) {
                self.tool = Some(Kind::Rect);
            }
            if k(egui::Key::O) {
                self.tool = Some(Kind::Ellipse);
            }
            if k(egui::Key::L) {
                self.tool = Some(Kind::Line);
            }
        }
        let step = if m.shift { 10.0 } else { 1.0 };
        let mut d = [0.0f32, 0.0];
        if k(egui::Key::ArrowLeft) {
            d[0] -= step;
        }
        if k(egui::Key::ArrowRight) {
            d[0] += step;
        }
        if k(egui::Key::ArrowUp) {
            d[1] -= step;
        }
        if k(egui::Key::ArrowDown) {
            d[1] += step;
        }
        if d != [0.0, 0.0] {
            if self.sel.is_empty() {
                if d[1] < 0.0 || d[0] < 0.0 {
                    self.cur = self.cur.saturating_sub(1);
                } else {
                    self.cur = (self.cur + 1).min(self.deck.slides.len() - 1);
                }
            } else {
                self.each_sel(|o| {
                    o.x += d[0];
                    o.y += d[1];
                });
            }
        }
    }

    fn player(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let t = (now - self.t0) as f32;
        let steps =
            |d: &Deck, i: usize| d.slides.get(i).map_or(0, |s| s.objs.iter().filter(|o| o.build > 0).map(|o| o.step).max().unwrap_or(0));
        let (fwd, back, esc) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowRight)
                    || i.key_pressed(egui::Key::Space)
                    || i.key_pressed(egui::Key::PageDown)
                    || i.key_pressed(egui::Key::Enter)
                    || i.pointer.primary_clicked(),
                i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::PageUp),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let (more_fwd, more_back, more_esc) = std::mem::take(&mut self.remote);
        let (fwd, back, esc) = (fwd || more_fwd, back || more_back, esc || more_esc);
        if esc {
            self.todo.push("stop");
            return;
        }
        if fwd {
            if self.step < steps(&self.deck, self.cur) {
                self.step += 1;
                self.t0 = now;
            } else if self.cur + 1 < self.deck.slides.len() {
                self.prev = Some(self.cur);
                self.cur += 1;
                self.step = 0;
                self.t0 = now;
            } else {
                self.todo.push("stop");
                return;
            }
        }
        if back {
            if self.step > 0 {
                self.step -= 1;
            } else if self.cur > 0 {
                self.cur -= 1;
                self.step = steps(&self.deck, self.cur);
                self.prev = None;
            }
            self.t0 = now - 10.0;
        }
        let screen = ctx.content_rect();
        let th = theme(self.deck.theme);
        egui::Area::new(egui::Id::unique("present_play")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (rr, _) = crate::theme::kit::hand_drawn(ui, screen.size(), egui::Sense::click(), "Slide");
            crate::wallpaper::exclude(rr);
            let p = ui.painter();
            p.rect_filled(rr, 0.0, crate::theme::BACKGROUND);
            let r = fit(rr);
            let trans = self.deck.slides.get(self.cur).map_or(0, |s| s.trans);
            let u = (t / 0.5).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - u).powi(3);
            let moving = self.prev.filter(|_| u < 1.0 && trans > 0);
            if let Some(pv) = moving.filter(|_| trans != 6 || u < 0.5) {
                let off = if trans == 2 { vec2(-e * r.width(), 0.0) } else { vec2(0.0, 0.0) };
                paint_slide(
                    &p.with_clip_rect(r),
                    ctx,
                    &self.deck,
                    pv,
                    &View {
                        r: r.translate(off),
                        th,
                        tex: &self.tex,
                        hide: None,
                        hints: false,
                        build: Some((u32::MAX, 10.0)),
                        alpha: if trans == 6 { 1.0 - u * 2.0 } else { 1.0 },
                    },
                );
            }
            let (mut area, mut clip, mut alpha) = (r, r, 1.0);
            if moving.is_some() {
                match trans {
                    1 => alpha = e,
                    2 => area = r.translate(vec2((1.0 - e) * r.width(), 0.0)),
                    3 => clip = Rect::from_min_max(pos2(r.right() - e * r.width(), r.top()), r.max),
                    4 => {
                        area = Rect::from_center_size(r.center(), r.size() * (0.8 + 0.2 * e));
                        alpha = e;
                    }
                    5 => area = r.translate(vec2(0.0, (1.0 - e) * r.height())),
                    _ => alpha = (u * 2.0 - 1.0).max(0.0),
                }
            }
            if alpha > 0.0 {
                paint_slide(
                    &p.with_clip_rect(clip),
                    ctx,
                    &self.deck,
                    self.cur,
                    &View { r: area, th, tex: &self.tex, hide: None, hints: false, build: Some((self.step, t)), alpha },
                );
            }
            p.text(
                rr.right_bottom() - vec2(16.0, 12.0),
                egui::Align2::RIGHT_BOTTOM,
                format!("{} / {}", self.cur + 1, self.deck.slides.len()),
                egui::FontId::proportional(crate::theme::text::BODY),
                crate::theme::a(crate::theme::TEXT, 70),
            );
        });
        if t < 0.6 {
            ctx.request_repaint();
        }
        if self.presenter {
            self.presenter_window(ctx, now);
        }
    }

    fn presenter_window(&mut self, ctx: &egui::Context, now: f64) {
        let b = egui::ViewportBuilder::default().with_title("Presenter view — Kiln").with_inner_size([960.0, 600.0]);
        let id = egui::ViewportId::from_hash_of("kiln_presenter");
        let mut keys = (false, false, false);
        let mut shut = false;
        ctx.show_viewport_immediate(id, b, |ui, _| {
            let vctx = ui.ctx().clone();
            keys = vctx.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::PageDown),
                    i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::PageUp),
                    i.key_pressed(egui::Key::Escape),
                )
            });
            shut = vctx.input(|i| i.viewport().close_requested());
            let th = theme(self.deck.theme);
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(14))).show(
                ui,
                |ui| {
                    let secs = (now - self.started).max(0.0) as u64;
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{:02}:{:02}", secs / 60, secs % 60))
                                .font(egui::FontId::monospace(crate::theme::text::DISPLAY))
                                .color(theme::DECORATION),
                        );
                        ui.label(
                            egui::RichText::new(format!("Slide {} of {}", self.cur + 1, self.deck.slides.len()))
                                .color(theme::TEXT_SECONDARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::btn(ui, "Next ▶").clicked() {
                                keys.0 = true;
                            }
                            if crate::theme::btn(ui, "◀ Back").clicked() {
                                keys.1 = true;
                            }
                            if crate::theme::btn(ui, "End show").clicked() {
                                keys.2 = true;
                            }
                        });
                    });
                    ui.add_space(8.0);
                    let w = ui.available_width();
                    let main = (w * 0.64 - 6.0).max(80.0);
                    let side = (w - main - 12.0).max(60.0);
                    ui.horizontal_top(|ui| {
                        let (a, _) = ui.allocate_exact_size(vec2(main, main * SH / SW), egui::Sense::hover());
                        paint_slide(
                            &ui.painter().with_clip_rect(a),
                            &vctx,
                            &self.deck,
                            self.cur,
                            &View { r: a, th, tex: &self.tex, hide: None, hints: false, build: Some((self.step, 10.0)), alpha: 1.0 },
                        );
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(if self.cur + 1 < self.deck.slides.len() { "Next" } else { "Last slide" })
                                    .color(theme::TEXT_MUTED),
                            );
                            let (n, _) = ui.allocate_exact_size(vec2(side, side * SH / SW), egui::Sense::hover());
                            if self.cur + 1 < self.deck.slides.len() {
                                paint_slide(
                                    &ui.painter().with_clip_rect(n),
                                    &vctx,
                                    &self.deck,
                                    self.cur + 1,
                                    &View { r: n, th, tex: &self.tex, hide: None, hints: false, build: Some((u32::MAX, 10.0)), alpha: 1.0 },
                                );
                            }
                        });
                    });
                    ui.add_space(10.0);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let notes = self.deck.slides.get(self.cur).map_or("", |s| s.notes.as_str());
                        ui.label(
                            egui::RichText::new(if notes.is_empty() { "No notes for this slide" } else { notes })
                                // Speaker notes are read at a glance while presenting, so they stay at the heading size.
                                .size(crate::theme::text::HEADING)
                                .color(theme::TEXT),
                        );
                    });
                },
            );
            vctx.request_repaint_after(std::time::Duration::from_millis(500));
        });
        if shut {
            self.presenter = false;
        }
        if keys != (false, false, false) {
            self.remote = keys;
            ctx.request_repaint();
        }
    }
}

impl Tab for Present {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.todo.push(if redo { "redo" } else { "undo" });
        true
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        if !matches!(ext.as_str(), "md" | "markdown" | "txt") {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(p) else { return false };
        self.import_markdown(&text)
    }
    fn catches_drop(&self, p: &std::path::Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e))
    }
    fn id(&self) -> &'static str {
        "present"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(p) = crate::ui::files::take("present_img")
            && let Ok(b) = std::fs::read(&p)
        {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
            self.add_image(b, &ext, None);
        }
        if let Some(p) = crate::ui::files::take("present_bg")
            && let Ok(b) = std::fs::read(&p)
        {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
            let key = key_for(&b, &ext);
            self.media.insert(key.clone(), b);
            self.deck.bg_media = key;
        }
        if let Some(dir) = crate::ui::files::take("present_png") {
            let (deck, media) = (self.deck.clone(), self.media.clone());
            std::thread::spawn(move || {
                match save_slide_pictures(deck.slides.len(), &dir, |i| export::png_rgb(&export::render(&deck, i, &media, 1920))) {
                    Ok(n) => notify(Level::Info, format!("Saved {n} slide pictures in {}", dir.display())),
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
            });
        }
        self.cur = self.cur.min(self.deck.slides.len().saturating_sub(1));
        self.textures(&ctx);
        if self.play {
            self.player(&ctx);
            for t in std::mem::take(&mut self.todo) {
                self.run(t, &ctx);
            }
            return;
        }
        let mut rt: Vec<&'static str> = vec![];
        let mut notes = self.notes;
        theme::top_bar(
            ui,
            "present",
            |ui| {
                ui.separator();
                crate::theme::kit::menu_button(ui, "+ Slide ▾", |ui| {
                    for (i, (n, tip)) in LAYOUTS.iter().enumerate() {
                        if crate::ui::menu::item(ui, "", &n).on_hover_text(*tip).clicked() {
                            let s = self.deck.slide_from_layout(i);
                            self.cur = (self.cur + 1).min(self.deck.slides.len());
                            self.deck.slides.insert(self.cur, s);
                            self.sel.clear();
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("New slide after this one");
                ui.separator();
                let tb = |ui: &mut egui::Ui, on: bool, t: &str, tip: &str| {
                    ui.add(crate::theme::kit::Button::new(t).selected(on).min_size(vec2(0.0, crate::theme::size::CONTROL)))
                        .on_hover_text(tip)
                        .clicked()
                };
                if tb(ui, self.tool == Some(Kind::Text), "T  Text", "T - drag on the slide for a text box") {
                    self.tool = Some(Kind::Text);
                }
                let shape_on = self.tool.is_some_and(|k| k != Kind::Text);
                crate::theme::kit::menu_button(ui, if shape_on { "◆ Shape ▾ (placing)" } else { "◆ Shape ▾" }, |ui| {
                    for (k, n) in SHAPES {
                        if crate::ui::menu::item(ui, "", &n).clicked() {
                            self.tool = Some(k);
                            ui.close();
                        }
                    }
                })
                .response
                .on_hover_text("R rectangle, O ellipse, L line");
                if tb(ui, false, "▣  Picture…", "Or drop a picture file on the slide") {
                    self.todo.push("image");
                }
                ui.label(egui::RichText::new(format!("Slide {} of {}", self.cur + 1, self.deck.slides.len())).color(theme::TEXT_MUTED));
            },
            |ui| {
                if theme::primary_button(
                    ui,
                    "play",
                    "Play",
                    "Present from the first slide (F5; Shift+F5 from this one). Click or → next, ← back, Esc ends",
                )
                .clicked()
                {
                    rt.push("play");
                }
                let r = theme::quiet_button(ui, "Export", "PDF, PowerPoint, pictures or a web page");
                crate::ui::menu::of(&r).show(|ui| {
                    ui.set_min_width(240.0);
                    if crate::ui::menu::item(ui, "export", "PDF (.pdf)").clicked() {
                        rt.push("pdf");
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "export", "PowerPoint (.pptx)")
                        .on_hover_text("Opens in PowerPoint, Keynote, Google Slides, LibreOffice")
                        .clicked()
                    {
                        rt.push("pptx");
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "export", "Pictures, one PNG per slide…").clicked() {
                        rt.push("png");
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "export", "Web page (.html)").on_hover_text("One file that plays in any browser").clicked()
                    {
                        rt.push("html");
                        ui.close();
                    }
                });
                crate::ui::menu::more(ui, "More", |ui| {
                    if crate::ui::menu::item(ui, "play", "Play from this slide").clicked() {
                        rt.push("playhere");
                        ui.close();
                    }
                    crate::ui::menu::check(ui, &mut self.presenter, "Presenter window while playing")
                        .on_hover_text("A second window with the notes, the next slide and a clock: drag it to your screen");
                    ui.separator();
                    for (a, icon, l) in [
                        ("dupslide", "duplicate", "Duplicate slide"),
                        ("up", "up", "Move slide up"),
                        ("down", "down", "Move slide down"),
                        ("delslide", "delete", "Delete slide"),
                    ] {
                        if crate::ui::menu::item(ui, icon, l).clicked() {
                            rt.push(a);
                            ui.close();
                        }
                    }
                    ui.separator();
                    crate::ui::menu::check(ui, &mut notes, "Show presenter notes");
                });
            },
        );
        self.todo.extend(rt);
        self.notes = notes;
        egui::Panel::top("present_format")
            .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin { left: 10, right: 10, top: 4, bottom: 4 }))
            .show(ui, |ui| egui::ScrollArea::horizontal().id_salt("present_fmt").show(ui, |ui| ui.horizontal(|ui| self.format_bar(ui))));
        self.strip(ui);
        if self.notes {
            egui::Panel::bottom("present_notes").default_size(90.0).size_range(50.0..=260.0).resizable(true).frame(theme::card()).show(
                ui,
                |ui| {
                    let s = self.slide();
                    ui.add_sized(
                        ui.available_size(),
                        crate::theme::kit::TextEdit::multiline(&mut s.notes)
                            .hint_text("Presenter notes for this slide")
                            .frame(egui::Frame::NONE),
                    );
                },
            );
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| self.canvas(ui));
        self.keys(&ctx);
        for t in std::mem::take(&mut self.todo) {
            self.run(t, &ctx);
        }
        self.sel.retain(|id| self.deck.slides.get(self.cur).is_some_and(|s| s.objs.iter().any(|o| o.id == *id)));
        if self.hist.changed(&self.deck) && matches!(self.drag, Drag::None) {
            self.hist.record(&self.deck);
            self.rev += 1;
        }
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let mut d = Deck::default();
        if let Some(s) = d.slides.get_mut(0) {
            s.objs[0].text = "Ferry Lights".into();
            s.objs[1].text = "A visual novel pitch".into();
        }
        let mut s = d.slide_from_layout(1);
        s.objs[0].text = "Core loop".into();
        s.objs[1].text = "Serve a drink, hear a line\nPick what to say\n\tGifts unlock **new routes**".into();
        let id = d.fresh();
        let mut st = Obj::shape(id, Kind::Star, [1500.0, 700.0, 260.0, 260.0]);
        st.fill = Col::T(3);
        st.rot = 12.0;
        s.objs.push(st);
        d.slides.push(s);
        self.deck = d;
        self.hist.sync(&self.deck);
        self.cur = 1;
        self.sel = vec![id];
    }
    fn help(&self) -> &'static str {
        "Top bar: + Slide (pick a layout), Text (T), Shape (R rectangle, O ellipse, L line), Picture… (or drop a file on the slide)\nClick to select, Shift+click adds, drag empty space to box-select; drag to move (snaps to edges and centres, Alt = no snapping); white squares resize (Shift keeps shape), the dot turns\nDouble-click or Enter edits text; Esc stops\nCtrl+C / X / V / D copy, cut, paste, duplicate; Ctrl+G group, Ctrl+Shift+G ungroup; arrows nudge (Shift = 10); Delete removes\nThe bar under the top bar formats the selection (fill, border, font, size, colour, align, bullets, Arrange, Build), or the slide when nothing is picked (layout, background, transition, theme)\nSlides on the left: drag to reorder, right-click for more. Play (F5): click or → next, ← back, Esc ends. Export: PDF, PowerPoint, PNG pictures, web page"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.deck == Deck::default() {
            return vec![];
        }
        let mut v = vec![("deck.json".to_string(), serde_json::to_vec(&self.deck).unwrap_or_default())];
        for k in self.deck.uses_media() {
            if let Some(b) = self.media.get(&k) {
                v.push((format!("media/{k}"), b.clone()));
            }
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Present { rev, ..Present::fresh() };
        if let Some(b) = e.get("deck.json") {
            let old = serde_json::from_slice::<serde_json::Value>(b).ok().is_some_and(|v| v.get("v").is_none());
            if let Some(mut d) = crate::project::parse::<Deck>(b) {
                if old {
                    d.v = 0;
                }
                d.migrate();
                self.deck = d;
            }
        }
        for (k, b) in e {
            if let Some(n) = k.strip_prefix("media/") {
                self.media.insert(n.to_string(), b.clone());
            }
        }
        self.hist.sync(&self.deck);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Present { rev, ..Present::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Play the slides", "play"),
            ("New slide", "new"),
            ("Export slides as PDF", "pdf"),
            ("Export slides as PowerPoint", "pptx"),
            ("Export slides as a web page", "html"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["play", "new", "pdf", "pptx", "html", "png"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

fn save_slide_pictures(count: usize, dir: &std::path::Path, mut picture: impl FnMut(usize) -> Vec<u8>) -> anyhow::Result<usize> {
    for i in 0..count {
        let path = dir.join(format!("slide-{:02}.png", i + 1));
        std::fs::write(&path, picture(i))
            .map_err(|e| anyhow::anyhow!("Only {i} of {count} slide pictures were saved. {} failed: {e}", path.display()))?;
    }
    Ok(count)
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/present/tabs/present/slide_save_tests.rs"]
mod slide_save_tests;
