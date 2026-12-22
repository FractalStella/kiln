use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, StrokeKind, pos2, vec2};
use image::RgbaImage;
use std::{collections::HashMap, sync::Arc};

pub mod ops;
use ops::{Adjust, Filter, Layer, Photo};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Move,
    Crop,
    Pen,
    Arrow,
    Box,
    Text,
    Hide,
}
#[derive(Clone, PartialEq)]
enum Held {
    None,
    Layer(usize, i32, i32),
    Size(usize),
    Pan,
    Mark(egui::Vec2, egui::Vec2),
    Pen(Vec<(f32, f32)>),
}

#[derive(Clone, Default)]
struct Step {
    doc: Photo,
    adjust: Adjust,
    sel: usize,
}

pub struct PhotoTab {
    doc: Photo,
    last: Step,
    undo: Vec<Step>,
    redo: Vec<Step>,
    rev: u64,
    sel: usize,
    tool: Tool,
    held: Held,
    view: crate::ui::canvas2d::View2D,
    colour: [u8; 3],
    width: f32,
    words: String,
    text_size: f32,
    crop: Option<(egui::Vec2, egui::Vec2)>,
    size: (u32, u32),
    keep_ratio: bool,
    smooth: bool,
    size_for: (u32, u32),
    adjust: Adjust,
    preview: Option<(usize, Adjust, Arc<RgbaImage>)>,
    textures: HashMap<usize, egui::TextureHandle>,
    quality: u8,
    todo: Vec<&'static str>,
}

impl Default for PhotoTab {
    fn default() -> Self {
        PhotoTab {
            doc: Photo::default(),
            last: Step::default(),
            undo: vec![],
            redo: vec![],
            rev: 0,
            sel: 0,
            tool: Tool::Move,
            held: Held::None,
            view: {
                let mut v = crate::ui::canvas2d::View2D::new(crate::ui::canvas2d::Anchor::Center, 1.0, 0.02, 40.0);
                v.request_fit();
                v
            },
            colour: [232, 72, 56],
            width: 6.0,
            words: "Text".into(),
            text_size: 48.0,
            crop: None,
            size: (0, 0),
            keep_ratio: true,
            smooth: true,
            size_for: (0, 0),
            adjust: Adjust::default(),
            preview: None,
            textures: HashMap::new(),
            quality: 90,
            todo: vec![],
        }
    }
}
pub fn new() -> Box<dyn Tab> {
    Box::new(PhotoTab::default())
}

fn constrain(tool: Tool, from: egui::Vec2, to: egui::Vec2) -> egui::Vec2 {
    let d = to - from;
    if tool == Tool::Arrow {
        let turn = std::f32::consts::FRAC_PI_4;
        let a = (d.y.atan2(d.x) / turn).round() * turn;
        return from + vec2(a.cos(), a.sin()) * d.length();
    }
    let side = d.x.abs().max(d.y.abs());
    from + vec2(side.copysign(d.x), side.copysign(d.y))
}

impl PhotoTab {
    fn changed(&mut self) {
        self.rev += 1;
        self.preview = None;
    }
    fn step(&self) -> Step {
        Step { doc: self.doc.clone(), adjust: self.adjust, sel: self.sel }
    }
    fn remember(&mut self) {
        if ops::same(&self.doc, &self.last.doc) && self.adjust == self.last.adjust {
            self.last.sel = self.sel;
            return;
        }
        let now = self.step();
        let before = std::mem::replace(&mut self.last, now);
        if before.doc.is_empty() {
            self.changed();
            return;
        }
        let moved = !ops::same(&self.doc, &before.doc);
        if !(moved && self.adjust.is_neutral() && !before.adjust.is_neutral()) {
            self.undo.push(before);
            if self.undo.len() > 40 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        if moved {
            self.changed();
        }
    }
    fn history(&mut self, back: bool) {
        self.remember();
        let now = self.step();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(step) = from.pop() else { return };
        to.push(now);
        if (step.doc.w, step.doc.h) != (self.doc.w, self.doc.h) {
            self.view.request_fit();
        }
        self.doc = step.doc;
        self.adjust = step.adjust;
        self.sel = step.sel.min(self.doc.layers.len().saturating_sub(1));
        self.crop = None;
        self.held = Held::None;
        self.last = self.step();
        self.changed();
    }
    fn bring_in(&mut self, name: &str, image: RgbaImage) {
        if image.width() == 0 || image.width() > ops::LARGEST || image.height() > ops::LARGEST {
            notify(Level::Warn, format!("That picture is larger than {} pixels on a side", ops::LARGEST));
            return;
        }
        let first = self.doc.is_empty();
        let (x, y) =
            if first { (0, 0) } else { ((self.doc.w as i32 - image.width() as i32) / 2, (self.doc.h as i32 - image.height() as i32) / 2) };
        self.sel = self.doc.add(Layer::new(name, image, x, y));
        self.tool = Tool::Move;
        if first {
            self.view.request_fit();
        }
    }
    fn open_file(&mut self, path: &std::path::Path) -> bool {
        match crate::imgfmt::open(path) {
            Ok(i) => {
                let name = path.file_stem().map_or_else(|| "Picture".to_string(), |s| s.to_string_lossy().to_string());
                self.bring_in(&name, i.to_rgba8());
                true
            }
            Err(e) => {
                notify(Level::Warn, format!("Couldn't read {}: {e}", path.display()));
                false
            }
        }
    }
    fn paste(&mut self) {
        match arboard::Clipboard::new().and_then(|mut c| c.get_image()) {
            Ok(i) => match RgbaImage::from_raw(i.width as u32, i.height as u32, i.bytes.into_owned()) {
                Some(img) => self.bring_in("Pasted", img),
                None => notify(Level::Warn, "The clipboard picture is damaged. Copy it again"),
            },
            Err(_) => notify(Level::Info, "There is no picture on the clipboard. Take a screenshot or copy an image first"),
        }
    }
    fn copy_out(&mut self) {
        if self.doc.is_empty() {
            return;
        }
        let flat = self.doc.flat();
        let (w, h) = (flat.width() as usize, flat.height() as usize);
        match crate::platform::clipboard::copy_image(w, h, flat.into_raw()) {
            Ok(()) => notify(Level::Success, "Copied the picture"),
            Err(e) => notify(Level::Warn, format!("Could not copy: {e:#}")),
        }
    }
    fn encoded(&self, ext: &str) -> anyhow::Result<Vec<u8>> {
        let flat = self.doc.flat();
        let mut out = std::io::Cursor::new(Vec::new());
        match ext {
            "jpg" => {
                let rgb = image::RgbImage::from_fn(flat.width(), flat.height(), |x, y| {
                    let p = flat.get_pixel(x, y).0;
                    let a = p[3] as u32;
                    image::Rgb(std::array::from_fn(|k| ((p[k] as u32 * a + 255 * (255 - a)) / 255) as u8))
                });
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, self.quality.clamp(10, 100)).encode_image(&rgb)?;
            }
            "webp" => flat.write_to(&mut out, image::ImageFormat::WebP)?,
            _ => flat.write_to(&mut out, image::ImageFormat::Png)?,
        }
        Ok(out.into_inner())
    }
    fn export(&mut self, ext: &'static str) {
        if self.doc.is_empty() {
            return;
        }
        match self.encoded(ext) {
            Ok(bytes) => {
                let name = format!("{}.{ext}", self.doc.layers.first().map_or("picture", |l| l.name.as_str()));
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export the picture")
                            .add_filter(ext.to_uppercase(), &[ext])
                            .set_file_name(name)
                    },
                    bytes,
                )
            }
            Err(e) => notify(Level::Error, format!("{e:#}")),
        }
    }
    fn bake(&mut self, draw: impl FnOnce(&mut RgbaImage)) {
        let mut layer = RgbaImage::new(self.doc.w.max(1), self.doc.h.max(1));
        draw(&mut layer);
        self.sel = self.doc.add(Layer::new("Drawing", layer, 0, 0));
    }
    fn finish_mark(&mut self, from: egui::Vec2, to: egui::Vec2) {
        let (a, b) = ((from.x, from.y), (to.x, to.y));
        let colour = [self.colour[0], self.colour[1], self.colour[2], 255];
        let width = self.width;
        match self.tool {
            Tool::Crop => {
                if (to.x - from.x).abs() >= 2.0 && (to.y - from.y).abs() >= 2.0 {
                    self.crop = Some((from.min(to), from.max(to)));
                }
            }
            Tool::Arrow => {
                let lines = ops::arrow_lines(a, b, width);
                if !lines.is_empty() {
                    self.bake(|img| ops::stroke(img, &lines, width, colour));
                    self.name_last("Arrow");
                }
            }
            Tool::Box => {
                if (to - from).length() >= 3.0 {
                    self.bake(|img| ops::stroke(img, &ops::box_lines(a, b), width, colour));
                    self.name_last("Box");
                }
            }
            Tool::Hide => {
                let (lo, hi) = (from.min(to), from.max(to));
                if hi.x - lo.x >= 3.0 && hi.y - lo.y >= 3.0 {
                    let flat = self.doc.flat();
                    let (x, y, w, h) = (lo.x.max(0.0) as u32, lo.y.max(0.0) as u32, (hi.x - lo.x) as u32, (hi.y - lo.y) as u32);
                    let (w, h) = (w.min(flat.width().saturating_sub(x)), h.min(flat.height().saturating_sub(y)));
                    if w > 0 && h > 0 {
                        let mut part = image::imageops::crop_imm(&flat, x, y, w, h).to_image();
                        let block = (w.min(h) / 5).clamp(8, 40);
                        ops::pixelate(&mut part, 0, 0, w, h, block);
                        self.sel = self.doc.add(Layer::new("Hidden part", part, x as i32, y as i32));
                    }
                }
            }
            _ => {}
        }
    }
    fn name_last(&mut self, name: &str) {
        if let Some(l) = self.doc.layers.last_mut() {
            l.name = name.into();
        }
    }
    fn apply_crop(&mut self) {
        if let Some((lo, hi)) = self.crop.take() {
            self.doc.crop(lo.x.round() as i32, lo.y.round() as i32, (hi.x - lo.x).round() as u32, (hi.y - lo.y).round() as u32);
            self.view.request_fit();
            self.tool = Tool::Move;
        }
    }
    fn change_layer(&mut self, f: impl FnOnce(&RgbaImage) -> RgbaImage) {
        if let Some(l) = self.doc.layers.get_mut(self.sel) {
            l.image = Arc::new(f(&l.image));
        }
    }

    fn texture(&mut self, ctx: &egui::Context, image: &Arc<RgbaImage>) -> egui::TextureId {
        let key = Arc::as_ptr(image) as usize;
        self.textures
            .entry(key)
            .or_insert_with(|| {
                let side = ctx.input(|i| i.max_texture_side).min(4096) as u32;
                let shown = if image.width().max(image.height()) > side {
                    image::DynamicImage::ImageRgba8((**image).clone()).thumbnail(side, side).to_rgba8()
                } else {
                    (**image).clone()
                };
                crate::ui::texture::upload(
                    ctx,
                    format!("photo_{key}"),
                    [shown.width() as usize, shown.height() as usize],
                    shown.as_raw(),
                    egui::TextureOptions { magnification: egui::TextureFilter::Nearest, ..egui::TextureOptions::LINEAR },
                )
            })
            .id()
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(rect);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, theme::BACKGROUND);
        if self.doc.is_empty() {
            let card = Rect::from_center_size(rect.center(), vec2(360.0f32.min(rect.width() - 20.0), 150.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(card.width() - 24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Start with a picture").size(crate::theme::text::HEADING).strong());
                        if ui.add(crate::theme::kit::Button::new("Open a picture…").min_size(egui::vec2(240.0, 0.0))).clicked() {
                            self.todo.push("open");
                        }
                        if ui.add(crate::theme::kit::Button::new("Paste a screenshot (Ctrl+V)").min_size(egui::vec2(240.0, 0.0))).clicked()
                        {
                            self.todo.push("paste");
                        }
                        ui.label(RichText::new("Or drop a picture here").small().color(theme::TEXT_MUTED));
                    });
                });
            });
            return;
        }
        let (dw, dh) = (self.doc.w as f32, self.doc.h as f32);
        if self.view.fit_pending && rect.width() > 40.0 {
            self.view.fit(rect, vec2(dw, dh), 20.0);
            self.view.zoom = self.view.zoom.min(8.0);
        }
        let panning = self.view.input(ui, &resp, rect);
        let zoom = self.view.zoom;
        let origin = self.view.origin(rect, vec2(dw, dh));
        let to_screen = |v: egui::Vec2| origin + v * zoom;
        let to_doc = |q: Pos2| (q - origin) / zoom;
        let page = Rect::from_min_size(origin, vec2(dw, dh) * zoom);
        let seen = page.intersect(rect);
        if seen.is_positive() {
            let s = 12.0;
            let mut row = 0;
            let mut y = seen.top();
            while y < seen.bottom() {
                let mut x = seen.left() + if row % 2 == 0 { 0.0 } else { s };
                while x < seen.right() {
                    p.rect_filled(
                        Rect::from_min_max(pos2(x, y), pos2((x + s).min(seen.right()), (y + s).min(seen.bottom()))),
                        0.0,
                        crate::theme::SELECTED,
                    );
                    x += s * 2.0;
                }
                y += s;
                row += 1;
            }
        }
        let clip = ui.painter_at(seen);
        let layers: Vec<(Arc<RgbaImage>, i32, i32, f32, bool)> =
            self.doc.layers.iter().map(|l| (l.image.clone(), l.x, l.y, l.opacity, l.shown)).collect();
        for (k, (image, x, y, opacity, shown)) in layers.iter().enumerate() {
            if !*shown {
                continue;
            }
            let image = match (&self.preview, k == self.sel) {
                (Some((at, _, made)), true) if *at == k => made.clone(),
                _ => image.clone(),
            };
            let id = self.texture(ui.ctx(), &image);
            clip.image(
                id,
                Rect::from_min_size(to_screen(vec2(*x as f32, *y as f32)), vec2(image.width() as f32, image.height() as f32) * zoom),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                crate::theme::TEXT.gamma_multiply(*opacity),
            );
        }
        p.rect_stroke(page, 0.0, Stroke::new(1.0, theme::SEPARATOR), StrokeKind::Outside);
        let box_of = |k: usize, doc: &Photo| {
            doc.layers.get(k).map(|l| {
                Rect::from_min_size(to_screen(vec2(l.x as f32, l.y as f32)), vec2(l.image.width() as f32, l.image.height() as f32) * zoom)
            })
        };
        if self.tool == Tool::Move
            && let Some(r) = box_of(self.sel, &self.doc)
        {
            p.rect_stroke(r, 0.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Outside);
            p.circle(r.right_bottom(), 6.0, theme::BACKGROUND, Stroke::new(2.0, theme::ACCENT));
        }
        let pointer = resp.interact_pointer_pos();
        if resp.drag_started()
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
        {
            let middle = resp.dragged_by(egui::PointerButton::Secondary);
            self.held = if panning {
                Held::None
            } else if middle {
                Held::Pan
            } else {
                match self.tool {
                    Tool::Move => {
                        if box_of(self.sel, &self.doc).is_some_and(|r| r.right_bottom().distance(at) < 10.0) {
                            Held::Size(self.sel)
                        } else if let Some(k) = (0..self.doc.layers.len())
                            .rev()
                            .find(|k| self.doc.layers[*k].shown && box_of(*k, &self.doc).is_some_and(|r| r.contains(at)))
                        {
                            self.sel = k;
                            self.preview = None;
                            self.adjust = Adjust::default();
                            let l = &self.doc.layers[k];
                            Held::Layer(k, l.x, l.y)
                        } else {
                            Held::Pan
                        }
                    }
                    Tool::Pen => {
                        let v = to_doc(at);
                        Held::Pen(vec![(v.x, v.y)])
                    }
                    Tool::Text => Held::None,
                    _ => {
                        self.crop = None;
                        Held::Mark(to_doc(at), to_doc(at))
                    }
                }
            };
        }
        if resp.clicked()
            && self.tool == Tool::Text
            && let Some(q) = pointer
        {
            let v = to_doc(q);
            match ops::text(&self.words, self.text_size, [self.colour[0], self.colour[1], self.colour[2], 255]) {
                Some(img) => {
                    self.sel = self.doc.add(Layer::new(
                        self.words.lines().next().unwrap_or("Text").to_string(),
                        img,
                        v.x.round() as i32,
                        v.y.round() as i32,
                    ));
                    self.tool = Tool::Move;
                }
                None => notify(Level::Info, "Type the words first (panel on the right)"),
            }
        } else if resp.clicked()
            && self.tool == Tool::Move
            && let Some(q) = pointer
            && let Some(k) = (0..self.doc.layers.len()).rev().find(|k| box_of(*k, &self.doc).is_some_and(|r| r.contains(q)))
        {
            self.sel = k;
            self.preview = None;
            self.adjust = Adjust::default();
        }
        if resp.dragged()
            && let Some(q) = pointer
        {
            match &mut self.held {
                Held::Pan => self.view.pan += resp.drag_delta(),
                Held::Layer(k, x, y) => {
                    if let Some(start) = ui.input(|i| i.pointer.press_origin()) {
                        let d = (q - start) / zoom;
                        let (k, x, y) = (*k, *x, *y);
                        let d = if !ui.input(|i| i.modifiers.shift) {
                            d
                        } else if d.x.abs() > d.y.abs() {
                            vec2(d.x, 0.0)
                        } else {
                            vec2(0.0, d.y)
                        };
                        if let Some(l) = self.doc.layers.get_mut(k) {
                            l.x = x + d.x.round() as i32;
                            l.y = y + d.y.round() as i32;
                        }
                    }
                }
                Held::Mark(from, to) => {
                    let at = to_doc(q);
                    *to = if ui.input(|i| i.modifiers.shift) { constrain(self.tool, *from, at) } else { at };
                }
                Held::Pen(points) => {
                    let v = to_doc(q);
                    if points.last().is_none_or(|l| (l.0 - v.x).abs() + (l.1 - v.y).abs() > 1.0) {
                        points.push((v.x, v.y));
                    }
                }
                Held::Size(_) | Held::None => {}
            }
        }
        match &self.held {
            Held::Mark(a, b) => {
                let (x, y) = (to_screen(*a), to_screen(*b));
                let ink = Color32::from_rgb(self.colour[0], self.colour[1], self.colour[2]);
                match self.tool {
                    Tool::Arrow => {
                        for l in ops::arrow_lines((x.x, x.y), (y.x, y.y), self.width * zoom) {
                            p.line_segment([pos2(l.0.0, l.0.1), pos2(l.1.0, l.1.1)], Stroke::new((self.width * zoom).max(1.0), ink));
                        }
                    }
                    _ => {
                        p.rect_stroke(
                            Rect::from_two_pos(x, y),
                            0.0,
                            Stroke::new(
                                if self.tool == Tool::Box { (self.width * zoom).max(1.0) } else { 1.5 },
                                if self.tool == Tool::Box { ink } else { theme::ACCENT },
                            ),
                            StrokeKind::Middle,
                        );
                        p.text(
                            y + vec2(8.0, 8.0),
                            egui::Align2::LEFT_TOP,
                            format!("{:.0} × {:.0}", (b.x - a.x).abs(), (b.y - a.y).abs()),
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::TEXT,
                        );
                    }
                }
            }
            Held::Pen(points) => {
                let pts: Vec<Pos2> = points.iter().map(|q| to_screen(vec2(q.0, q.1))).collect();
                p.add(egui::Shape::line(
                    pts,
                    Stroke::new((self.width * zoom).max(1.0), Color32::from_rgb(self.colour[0], self.colour[1], self.colour[2])),
                ));
            }
            Held::Size(k) => {
                if let (Some(q), Some(r)) = (ui.input(|i| i.pointer.latest_pos()), box_of(*k, &self.doc)) {
                    let free = ui.input(|i| i.modifiers.shift);
                    let mut size = (q - r.min).max(vec2(4.0, 4.0));
                    if !free {
                        let k = (size.x / r.width()).max(size.y / r.height());
                        size = r.size() * k;
                    }
                    p.rect_stroke(Rect::from_min_size(r.min, size), 0.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Middle);
                    p.text(
                        r.min + size + vec2(8.0, 8.0),
                        egui::Align2::LEFT_TOP,
                        format!("{:.0} × {:.0}", size.x / zoom, size.y / zoom),
                        egui::FontId::proportional(crate::theme::text::BODY),
                        theme::TEXT,
                    );
                }
            }
            _ => {}
        }
        if resp.drag_stopped() || (self.held != Held::None && !ui.input(|i| i.pointer.any_down())) {
            match std::mem::replace(&mut self.held, Held::None) {
                Held::Mark(a, b) => self.finish_mark(a, b),
                Held::Pen(points) => {
                    let lines: Vec<_> = points.windows(2).map(|w| (w[0], w[1])).collect();
                    if !lines.is_empty() {
                        let (width, colour) = (self.width, [self.colour[0], self.colour[1], self.colour[2], 255]);
                        self.bake(|img| ops::stroke(img, &lines, width, colour));
                        self.name_last("Pen");
                    }
                }
                Held::Size(k) => {
                    if let (Some(q), Some(r)) = (ui.input(|i| i.pointer.latest_pos()), box_of(k, &self.doc)) {
                        let free = ui.input(|i| i.modifiers.shift);
                        let mut size = (q - r.min).max(vec2(4.0, 4.0));
                        if !free {
                            let s = (size.x / r.width()).max(size.y / r.height());
                            size = r.size() * s;
                        }
                        self.doc.scale_layer(k, (size.x / zoom).round() as u32, (size.y / zoom).round() as u32);
                    }
                }
                _ => {}
            }
        }
        if let Some((lo, hi)) = self.crop {
            let area = Rect::from_min_max(to_screen(lo), to_screen(hi));
            for shade in [
                Rect::from_min_max(seen.min, pos2(seen.right(), area.top())),
                Rect::from_min_max(pos2(seen.left(), area.bottom()), seen.max),
                Rect::from_min_max(pos2(seen.left(), area.top()), pos2(area.left(), area.bottom())),
                Rect::from_min_max(pos2(area.right(), area.top()), pos2(seen.right(), area.bottom())),
            ] {
                if shade.is_positive() {
                    p.rect_filled(shade, 0.0, crate::theme::a(crate::theme::SHADOW, 150));
                }
            }
            p.rect_stroke(area, 0.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Middle);
        }
        let hint = match self.tool {
            Tool::Move => "Drag to move, round handle to resize (Shift: free shape). Empty space pans, wheel zooms",
            Tool::Crop => "Drag the part to keep (Shift for a square), then press Crop to this (Enter)",
            Tool::Pen => "Draw freely",
            Tool::Arrow => "Drag from the tail to the point (Shift snaps the angle)",
            Tool::Box => "Drag a box round something (Shift for a square)",
            Tool::Text => "Click where the words go",
            Tool::Hide => "Drag over something private to pixelate it (Shift for a square)",
        };
        theme::text_fit(
            &p,
            rect.left_bottom() + vec2(10.0, -12.0),
            egui::Align2::LEFT_CENTER,
            hint,
            egui::FontId::proportional(crate::theme::text::BODY),
            theme::TEXT_MUTED,
            rect.width() - 20.0,
            false,
        );
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        if self.doc.is_empty() {
            return;
        }
        if matches!(self.tool, Tool::Pen | Tool::Arrow | Tool::Box | Tool::Text) {
            theme::section(ui, "Drawing");
            ui.horizontal_wrapped(|ui| {
                crate::theme::kit::color_edit_button_srgb(ui, &mut self.colour);
                for c in [[232u8, 72, 56], [250, 190, 40], [70, 190, 90], [60, 140, 240], [255, 255, 255], [20, 20, 20]] {
                    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(20.0, 20.0), egui::Sense::click(), "Colour swatch");
                    ui.painter().rect_filled(r, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
                    if resp.clicked() {
                        self.colour = c;
                    }
                }
            });
            if self.tool == Tool::Text {
                ui.add(
                    crate::theme::kit::TextEdit::multiline(&mut self.words).desired_rows(2).desired_width(f32::INFINITY).hint_text("Words"),
                );
                ui.add(theme::slider(&mut self.text_size, 12.0..=240.0).text("Size"));
            } else {
                ui.add(theme::slider(&mut self.width, 1.0..=60.0).text("Width"));
            }
        }
        if self.tool == Tool::Crop {
            theme::section(ui, "Crop");
            if ui
                .add_enabled(self.crop.is_some(), crate::theme::kit::Button::new("Crop to this"))
                .on_disabled_hover_text("Drag a crop box on the picture first")
                .on_hover_text("Enter")
                .clicked()
            {
                self.apply_crop();
            }
            if crate::theme::btn(ui, "Trim see-through edges").clicked() && !self.doc.trim() {
                notify(Level::Info, "There is nothing see-through to trim");
            }
        }
        theme::section(ui, "Picture size");
        if self.size_for != (self.doc.w, self.doc.h) {
            self.size_for = (self.doc.w, self.doc.h);
            self.size = self.size_for;
        }
        ui.horizontal(|ui| {
            let (mut w, mut h) = self.size;
            if ui.add(theme::drag_value(&mut w).range(1..=ops::LARGEST)).changed() {
                if self.keep_ratio {
                    h = ((w as f32 * self.doc.h as f32 / self.doc.w as f32).round() as u32).max(1);
                }
                self.size = (w, h);
            }
            ui.label("×");
            if ui.add(theme::drag_value(&mut h).range(1..=ops::LARGEST)).changed() {
                if self.keep_ratio {
                    w = ((h as f32 * self.doc.w as f32 / self.doc.h as f32).round() as u32).max(1);
                }
                self.size = (w, h);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for share in [25, 50, 200] {
                if crate::theme::btn_any(ui, format!("{share}%")).clicked() {
                    self.size = (((self.doc.w * share) / 100).max(1), ((self.doc.h * share) / 100).max(1));
                }
            }
        });
        crate::theme::kit::checkbox(ui, &mut self.keep_ratio, "Keep the shape");
        crate::theme::kit::checkbox(ui, &mut self.smooth, "Smooth (off for pixel art)");
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.size != (self.doc.w, self.doc.h), crate::theme::kit::Button::new("Resize"))
                .on_disabled_hover_text("Type a new size first")
                .on_hover_text("Scale the whole picture")
                .clicked()
                && !self.doc.resize(self.size.0, self.size.1, self.smooth)
            {
                notify(Level::Warn, "That size is not possible. Each side has to be between 1 and 12000 pixels");
            }
            if ui
                .add_enabled(self.size != (self.doc.w, self.doc.h), crate::theme::kit::Button::new("Canvas only"))
                .on_disabled_hover_text("Type a new size first")
                .on_hover_text("Change the page without scaling what is on it")
                .clicked()
            {
                let (w, h) = self.size;
                let (dx, dy) = ((w as i32 - self.doc.w as i32) / 2, (h as i32 - self.doc.h as i32) / 2);
                for l in &mut self.doc.layers {
                    l.x += dx;
                    l.y += dy;
                }
                self.doc.w = w;
                self.doc.h = h;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Turn left").clicked() {
                self.doc.turn(false);
                self.view.request_fit();
            }
            if crate::theme::btn(ui, "Turn right").clicked() {
                self.doc.turn(true);
                self.view.request_fit();
            }
            if crate::theme::btn(ui, "Flip ↔").clicked() {
                self.doc.flip(true);
            }
            if crate::theme::btn(ui, "Flip ↕").clicked() {
                self.doc.flip(false);
            }
        });
        theme::section(ui, "Layers");
        let mut act: Option<(usize, u8)> = None;
        for k in (0..self.doc.layers.len()).rev() {
            ui.horizontal(|ui| {
                let l = &mut self.doc.layers[k];
                crate::theme::kit::checkbox(ui, &mut l.shown, "").on_hover_text("Shown");
                if k == self.sel {
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut l.name)
                            .id(egui::Id::unique("photo_layer_name"))
                            .desired_width((ui.available_width() - 4.0).max(40.0)),
                    )
                    .on_hover_text("Layer name");
                } else if ui
                    .add(
                        crate::theme::kit::Button::selectable(false, l.name.as_str())
                            .right_text("")
                            .truncate()
                            .min_size(vec2((ui.available_width() - 4.0).max(40.0), 22.0)),
                    )
                    .clicked()
                {
                    self.sel = k;
                    self.preview = None;
                    self.adjust = Adjust::default();
                }
            });
        }
        let count = self.doc.layers.len();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.sel + 1 < count, crate::theme::kit::Button::new("Up"))
                .on_disabled_hover_text("Already at the top")
                .clicked()
            {
                act = Some((self.sel, 0));
            }
            if ui
                .add_enabled(self.sel > 0, crate::theme::kit::Button::new("Down"))
                .on_disabled_hover_text("Already at the bottom")
                .clicked()
            {
                act = Some((self.sel, 1));
            }
            if crate::theme::btn(ui, "Copy layer").clicked() {
                act = Some((self.sel, 2));
            }
            if crate::theme::btn_if(ui, count > 1, crate::theme::danger("Delete"))
                .on_disabled_hover_text("Needs at least two layers")
                .clicked()
            {
                act = Some((self.sel, 3));
            }
            if ui
                .add_enabled(count > 1, crate::theme::kit::Button::new("Merge all"))
                .on_disabled_hover_text("Needs at least two layers")
                .clicked()
            {
                act = Some((self.sel, 4));
            }
        });
        if let Some((k, what)) = act {
            match what {
                0 => {
                    self.doc.layers.swap(k, k + 1);
                    self.sel = k + 1;
                }
                1 => {
                    self.doc.layers.swap(k, k - 1);
                    self.sel = k - 1;
                }
                2 => {
                    let mut c = self.doc.layers[k].clone();
                    c.name = format!("{} copy", c.name);
                    c.x += 16;
                    c.y += 16;
                    self.doc.layers.insert(k + 1, c);
                    self.sel = k + 1;
                }
                3 => {
                    self.doc.layers.remove(k);
                    self.sel = k.saturating_sub(1);
                }
                _ => {
                    self.doc.flatten();
                    self.sel = 0;
                }
            }
            self.preview = None;
        }
        if let Some(l) = self.doc.layers.get_mut(self.sel) {
            ui.add(theme::slider(&mut l.opacity, 0.0..=1.0).text("Opacity"));
        }
        theme::section(ui, "Adjust this layer");
        let mut a = self.adjust;
        for (label, v) in
            [("Brightness", &mut a.brightness), ("Contrast", &mut a.contrast), ("Saturation", &mut a.saturation), ("Warmth", &mut a.warmth)]
        {
            ui.add(theme::slider(v, -1.0..=1.0).text(label));
        }
        self.adjust = a;
        if self.adjust.is_neutral() {
            self.preview = None;
        } else if !ui.input(|i| i.pointer.any_down()) || self.preview.is_none() {
            if self.preview.as_ref().is_none_or(|p| p.0 != self.sel || p.1 != self.adjust)
                && let Some(l) = self.doc.layers.get(self.sel)
            {
                self.preview = Some((self.sel, self.adjust, Arc::new(self.adjust.apply(&l.image))));
            }
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.adjust.is_neutral(), crate::theme::kit::Button::new("Apply"))
                .on_disabled_hover_text("Move a slider first")
                .clicked()
            {
                let a = self.adjust;
                self.change_layer(|i| a.apply(i));
                self.adjust = Adjust::default();
                self.preview = None;
            }
            if ui
                .add_enabled(!self.adjust.is_neutral(), crate::theme::kit::Button::new("Reset"))
                .on_disabled_hover_text("Move a slider first")
                .clicked()
            {
                self.adjust = Adjust::default();
                self.preview = None;
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, how) in
                [("Black & white", Filter::Grey), ("Invert", Filter::Invert), ("Blur", Filter::Blur), ("Sharpen", Filter::Sharpen)]
            {
                if crate::theme::btn_any(ui, label).clicked() {
                    self.change_layer(|i| ops::filtered(i, how));
                    self.preview = None;
                }
            }
        });
    }

    fn run(&mut self, what: &str) {
        match what {
            "open" => crate::ui::files::pick_many("photo_open", || {
                crate::ui::files::Dialog::new().set_title("Open pictures").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "paste" => self.paste(),
            "copy" => self.copy_out(),
            "png" => self.export("png"),
            "jpg" => self.export("jpg"),
            "webp" => self.export("webp"),
            "undo" => self.history(true),
            "redo" => self.history(false),
            _ => {}
        }
    }
}

impl Tab for PhotoTab {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.history(!redo);
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.doc.is_empty() {
            return vec![];
        }
        self.encoded("png").ok().map(|b| vec![crate::auto_export::ForgeFile::new("sprites", format!("{stem}.png"), b)]).unwrap_or_default()
    }
    fn id(&self) -> &'static str {
        "photo"
    }
    fn catches_drop(&self, p: &std::path::Path) -> bool {
        crate::imgfmt::is_image(p)
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        crate::imgfmt::is_image(p) && self.open_file(p)
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "photo_layer_name");
        }
        let ctx = ui.ctx().clone();
        if let Some(paths) = crate::ui::files::take_many("photo_open") {
            for p in paths {
                self.open_file(&p);
            }
        }
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for p in dropped {
            if crate::imgfmt::is_image(&p) {
                self.open_file(&p);
            }
        }
        if !ctx.text_edit_focused() {
            if ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
                    || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
            }) {
                self.todo.push("redo");
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                self.todo.push("undo");
            }
        }
        if ctx.memory(|m| m.focused().is_none()) {
            let paste = ctx.input(|i| {
                i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))) || (i.modifiers.command && i.key_pressed(egui::Key::V))
            });
            if paste {
                self.todo.push("paste");
            }
            let (enter, esc, del, copy, keys) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Enter),
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Delete),
                    i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                    [egui::Key::V, egui::Key::C, egui::Key::P, egui::Key::A, egui::Key::B, egui::Key::T, egui::Key::H]
                        .map(|k| i.modifiers.is_none() && i.key_pressed(k)),
                )
            });
            for (k, tool) in [Tool::Move, Tool::Crop, Tool::Pen, Tool::Arrow, Tool::Box, Tool::Text, Tool::Hide].into_iter().enumerate() {
                if keys[k] {
                    self.tool = tool;
                    self.crop = None;
                }
            }
            if enter {
                self.apply_crop();
            }
            if esc {
                self.crop = None;
                self.tool = Tool::Move;
            }
            if del && self.doc.layers.len() > 1 && self.sel < self.doc.layers.len() {
                self.doc.layers.remove(self.sel);
                self.sel = self.sel.saturating_sub(1);
            }
            if copy {
                self.todo.push("copy");
            }
        }
        let has = !self.doc.is_empty();
        let mut todo = vec![];
        let mut right = vec![];
        let (mut tool, mut fit) = (self.tool, false);
        let size = format!("{} × {} px", self.doc.w, self.doc.h);
        let mut quality = self.quality;
        let mut library = false;
        theme::top_bar(
            ui,
            "photo",
            |ui| {
                if crate::theme::btn(ui, "Open…").clicked() {
                    todo.push("open");
                }
                if crate::theme::btn(ui, "Paste").on_hover_text("Ctrl+V: a screenshot or copied picture becomes a layer").clicked() {
                    todo.push("paste");
                }
                ui.separator();
                theme::segmented(
                    ui,
                    &mut tool,
                    &[
                        (Tool::Move, "Move", "V"),
                        (Tool::Crop, "Crop", "C"),
                        (Tool::Pen, "Pen", "P"),
                        (Tool::Arrow, "Arrow", "A"),
                        (Tool::Box, "Box", "B"),
                        (Tool::Text, "Text", "T"),
                        (Tool::Hide, "Hide", "H: pixelate something private"),
                    ],
                );
            },
            |ui| {
                if has {
                    let r = theme::primary_button(ui, "export", "Export", "Save a copy, or send it to the Assets library");
                    crate::theme::export_window(&r, |ui| {
                        if crate::theme::btn(ui, "PNG…").clicked() {
                            right.push("png");
                            ui.close();
                        }
                        ui.horizontal(|ui| {
                            if crate::theme::btn(ui, "JPG…").clicked() {
                                right.push("jpg");
                                ui.close();
                            }
                            ui.add(theme::slider(&mut quality, 10..=100).text("Quality"));
                        });
                        if crate::theme::btn(ui, "WebP…").clicked() {
                            right.push("webp");
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Copy to the clipboard").clicked() {
                            right.push("copy");
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Send to Assets").clicked() {
                            library = true;
                            ui.close();
                        }
                    });
                }
                if has {
                    if crate::theme::btn(ui, "Fit").clicked() {
                        fit = true;
                    }
                    ui.label(RichText::new(size).color(theme::TEXT_MUTED));
                }
            },
        );
        if tool != self.tool {
            self.tool = tool;
            self.crop = None;
        }
        if fit {
            self.view.request_fit();
        }
        self.quality = quality;
        self.todo.extend(todo);
        self.todo.extend(right);
        if library && !self.doc.is_empty() {
            let flat = self.doc.flat();
            let name = self.doc.layers.first().map_or_else(|| "photo".to_string(), |l| l.name.clone());
            cx.shared.add_texture(&name, flat.width(), flat.height(), flat.into_raw());
            notify(Level::Success, "Added to Assets");
        }
        egui::Panel::right("photo_side").default_size(330.0).size_range(230.0..=400.0).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.side(ui));
            })
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| self.canvas(ui));
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if self.held == Held::None && !ctx.input(|i| i.pointer.any_down()) {
            self.remember();
        }
        let alive: std::collections::HashSet<usize> = self
            .doc
            .layers
            .iter()
            .map(|l| Arc::as_ptr(&l.image) as usize)
            .chain(self.preview.iter().map(|p| Arc::as_ptr(&p.2) as usize))
            .collect();
        self.textures.retain(|k, _| alive.contains(k));
    }
    fn help(&self) -> &'static str {
        "Open a picture or paste a screenshot (Ctrl+V); each new one is a layer you can move and resize\nV move, C crop, P pen, A arrow, B box, T text, H hide (pixelate)\nThe panel resizes the whole picture or only the canvas, turns and flips it, and adjusts the picked layer\nCtrl+Z undo, Ctrl+C copies the result, Export saves PNG, JPG or WebP"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc.is_empty() {
            return vec![];
        }
        let meta = serde_json::json!({ "w": self.doc.w, "h": self.doc.h, "layers": self.doc.layers.iter().map(|l| serde_json::json!({ "name": l.name, "x": l.x, "y": l.y, "opacity": l.opacity, "shown": l.shown })).collect::<Vec<_>>() });
        let mut out = vec![("photo.json".to_string(), serde_json::to_vec(&meta).unwrap_or_default())];
        for (k, l) in self.doc.layers.iter().enumerate() {
            let mut b = std::io::Cursor::new(Vec::new());
            if l.image.write_to(&mut b, image::ImageFormat::Png).is_ok() {
                out.push((format!("layer/{k}.png"), b.into_inner()));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = PhotoTab { rev, ..Default::default() };
        let Some(meta) = e.get("photo.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) else { return };
        let (w, h) = (
            meta["w"].as_u64().unwrap_or(0).min(ops::LARGEST as u64) as u32,
            meta["h"].as_u64().unwrap_or(0).min(ops::LARGEST as u64) as u32,
        );
        let mut doc = Photo { w, h, layers: vec![] };
        for (k, l) in meta["layers"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let Some(img) = e.get(&format!("layer/{k}.png")).and_then(|b| crate::imgfmt::load(b).ok()) else { continue };
            let mut layer = Layer::new(
                l["name"].as_str().unwrap_or("Layer"),
                img.to_rgba8(),
                l["x"].as_i64().unwrap_or(0) as i32,
                l["y"].as_i64().unwrap_or(0) as i32,
            );
            layer.opacity = l["opacity"].as_f64().unwrap_or(1.0) as f32;
            layer.shown = l["shown"].as_bool().unwrap_or(true);
            doc.layers.push(layer);
        }
        self.sel = doc.layers.len().saturating_sub(1);
        self.doc = doc;
        self.last = self.step();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = PhotoTab { rev, ..Default::default() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let sky = RgbaImage::from_fn(640, 400, |x, y| image::Rgba([(90 + y / 4) as u8, (140 + y / 6) as u8, (220 - x / 12) as u8, 255]));
        self.bring_in("screenshot", sky);
        self.bake(|img| ops::stroke(img, &ops::arrow_lines((140.0, 300.0), (360.0, 170.0), 8.0), 8.0, [232, 72, 56, 255]));
        self.name_last("Arrow");
    }
    fn commands(&self) -> Vec<(String, String)> {
        [("Open pictures", "open"), ("Paste a picture", "paste"), ("Export as PNG", "png"), ("Copy the picture", "copy")]
            .iter()
            .map(|(l, i)| (l.to_string(), i.to_string()))
            .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["open", "paste", "png", "copy"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/photo/tabs/photo/tests.rs"]
mod tests;
