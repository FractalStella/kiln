use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[path = "mind/draw.rs"]
pub mod draw;
#[path = "mind/model.rs"]
pub mod model;
#[path = "mind/render.rs"]
pub mod render;
#[path = "mind/templates.rs"]
pub mod templates;
use draw::View;
use model::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Select,
    Hand,
    Sticky,
    Text,
    Shape(Form),
    Node,
    Pen,
    Marker,
    Eraser,
    Connect,
    Frame,
    Stamp,
}
#[derive(Clone)]
enum Drag {
    None,
    Pan,
    Move { last: Pos2, ids: Vec<u32> },
    Resize { corner: usize, orig: Obj },
    Rotate { orig: Obj },
    Marquee { from: Pos2 },
    Make { from: Pos2 },
    Stroke(Vec<Pos2>),
    Link { from: u32, side: Side },
    Erase,
}
const STAMPS: [&str; 8] = ["👍", "❤", "⭐", "✅", "❓", "❗", "🔥", "💡"];

pub struct Mind {
    doc: Doc,
    hist: crate::ui::history::History<Doc>,
    rev: u64,
    org: Pos2,
    zoom: f32,
    placed: bool,
    sel: Vec<u32>,
    sel_conn: Option<u32>,
    edit: Option<u32>,
    edit_conn: Option<u32>,
    tool: Tool,
    drag: Drag,
    pen_col: Col,
    sticky_col: Col,
    stamp: usize,
    imgs: HashMap<u32, Arc<Vec<u8>>>,
    tex: HashMap<u32, egui::TextureHandle>,
    clip: Option<Doc>,
    minimap: bool,
    todo: Vec<&'static str>,
    canvas: Rect,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Mind::fresh())
}

impl Mind {
    fn fresh() -> Mind {
        Mind {
            doc: Doc { version: VERSION, ..Doc::default() },
            hist: crate::ui::history::History::new(Doc { version: VERSION, ..Doc::default() }, 200),
            rev: 0,
            org: pos2(400.0, 300.0),
            zoom: 1.0,
            placed: false,
            sel: vec![],
            sel_conn: None,
            edit: None,
            edit_conn: None,
            tool: Tool::Select,
            drag: Drag::None,
            pen_col: [246, 160, 104, 255],
            sticky_col: PALETTE[3].1,
            stamp: 0,
            imgs: HashMap::new(),
            tex: HashMap::new(),
            clip: None,
            minimap: true,
            todo: vec![],
            canvas: Rect::NOTHING,
        }
    }
    fn view(&self) -> View {
        View { org: self.org, zoom: self.zoom }
    }
    fn centre(&self) -> Pos2 {
        // Before the board is first drawn there is no screen size: return zero, or NaN positions get saved and the file reads as damaged.
        if self.canvas.is_finite() && self.canvas.is_positive() { self.view().b(self.canvas.center()) } else { Pos2::ZERO }
    }
    fn fit(&mut self, r: Option<Rect>) {
        let Some(r) = r else { return };
        let c = self.canvas.shrink(60.0);
        let z = (c.width() / r.width().max(1.0)).min(c.height() / r.height().max(1.0)).clamp(0.05, 2.0);
        self.zoom = z;
        self.org = c.center() - r.center().to_vec2() * z;
    }
    fn zoom_at(&mut self, at: Pos2, f: f32) {
        let before = self.zoom;
        self.zoom = (self.zoom * f).clamp(0.05, 8.0);
        self.org = crate::ui::canvas2d::zoom_about(self.org.to_vec2(), at.to_vec2(), before, self.zoom).to_pos2();
    }
    fn add(&mut self, o: Obj) -> u32 {
        let id = self.doc.push(o);
        self.sel = vec![id];
        self.sel_conn = None;
        id
    }
    fn child(&mut self, sibling: bool) {
        let Some(&id) = self.sel.first() else { return };
        let parent = if sibling { self.doc.parent(id) } else { Some(id) };
        let Some(pid) = parent else { return };
        let Some(p) = self.doc.get(pid).cloned() else { return };
        let n = self.doc.children(pid).len() as f32;
        let col = if p.kind == Kind::Node { BRANCH[(self.doc.children(self.doc.root_of(pid)).len()) % BRANCH.len()] } else { p.fill };
        let at = pos2(p.x + p.w + 120.0, p.y + p.h * 0.5 + n * 70.0);
        let o = if p.kind == Kind::Node {
            node(at, "", false, if pid == self.doc.root_of(pid) && !sibling { col } else { p.fill })
        } else {
            sticky(at + vec2(80.0, 0.0), p.fill)
        };
        let nid = self.add(o);
        self.doc.link(End::on(pid, Side::Auto), End::on(nid, Side::Auto), true);
        self.edit = Some(nid);
    }
    fn hit(&self, b: Pos2) -> Option<u32> {
        let tol = 4.0 / self.zoom;
        let v = self.view();
        if let Some(o) = self.doc.objs.iter().rev().find(|o| o.kind != Kind::Frame && o.hit(b, tol)) {
            return Some(o.id);
        }
        let s = v.s(b);
        self.doc.objs.iter().rev().find(|o| o.kind == Kind::Frame && draw::frame_title_rect(o, &v, 13.0).contains(s)).map(|o| o.id)
    }
    fn hit_conn(&self, b: Pos2) -> Option<u32> {
        let tol = 6.0 / self.zoom;
        self.doc.conns.iter().rev().find(|c| poly_dist(b, &self.doc.path(c)) <= tol + c.width).map(|c| c.id)
    }
    fn add_picture(&mut self, bytes: Vec<u8>, at: Pos2) {
        let bytes = crate::imgfmt::web_bytes(bytes);
        let Ok(img) = crate::imgfmt::load(&bytes) else {
            notify(Level::Warn, "That picture could not be read. Use a PNG, JPG, WebP, GIF or BMP file".to_string());
            return;
        };
        let (w, h) = (img.width() as f32, img.height() as f32);
        let k = (480.0 / w.max(h)).min(1.0);
        let id = self.doc.new_id();
        self.imgs.insert(id, Arc::new(bytes));
        self.add(Obj {
            kind: Kind::Image,
            x: at.x - w * k / 2.0,
            y: at.y - h * k / 2.0,
            w: w * k,
            h: h * k,
            img: id,
            fill: NONE,
            ..Obj::default()
        });
    }
    fn textures(&mut self, ctx: &egui::Context) {
        for o in &self.doc.objs {
            if o.kind != Kind::Image || self.tex.contains_key(&o.img) {
                continue;
            }
            if let Some(b) = self.imgs.get(&o.img)
                && let Ok(i) = crate::imgfmt::load(b)
            {
                let i = i.to_rgba8();
                let (w, h) = i.dimensions();
                self.tex.insert(
                    o.img,
                    crate::ui::texture::upload(ctx, format!("mind-{}", o.img), [w as usize, h as usize], &i, egui::TextureOptions::LINEAR),
                );
            }
        }
    }
    fn shapes(&self, p: &egui::Painter, v: &View, only: Option<&HashSet<u32>>, hide: Option<u32>) -> Vec<egui::Shape> {
        let keep = |id: u32| only.is_none_or(|s| s.contains(&id));
        let mut out = vec![];
        for o in self.doc.objs.iter().filter(|o| o.kind == Kind::Frame && keep(o.id)) {
            draw::frame(&mut out, p, o, v, 13.0, self.sel.contains(&o.id));
        }
        for c in self.doc.conns.iter().filter(|c| (c.a.obj == 0 || keep(c.a.obj)) && (c.b.obj == 0 || keep(c.b.obj))) {
            let pts: Vec<Pos2> = self.doc.path(c).iter().map(|q| v.s(*q)).collect();
            draw::conn(&mut out, p, c, &pts, v.zoom, self.sel_conn == Some(c.id), self.edit_conn == Some(c.id));
        }
        for o in self.doc.objs.iter().filter(|o| o.kind != Kind::Frame && keep(o.id)) {
            draw::obj(&mut out, p, o, v, self.tex.get(&o.img).map(|t| t.id()), hide == Some(o.id));
        }
        out
    }
    fn delete(&mut self) {
        if let Some(c) = self.sel_conn.take() {
            self.doc.conns.retain(|x| x.id != c);
        }
        let s = std::mem::take(&mut self.sel);
        self.doc.remove(&s);
        self.edit = None;
    }
    fn copy(&mut self) {
        if !self.sel.is_empty() {
            let ids = self.doc.carried(&self.sel);
            self.clip = Some(self.doc.extract(&ids));
        }
    }
    fn paste_doc(&mut self, src: &Doc, at: Option<Pos2>) {
        let b = src.all_bounds().map_or(Pos2::ZERO, |r| r.center());
        let to = at.unwrap_or(b + vec2(30.0, 30.0));
        self.sel = self.doc.paste(src, to - b);
        self.sel_conn = None;
        self.doc.reparent(&self.sel.clone());
    }

    fn run(&mut self, what: &str, cx: &mut TabCtx, ctx: &egui::Context) {
        match what {
            "undo" => {
                if self.hist.step(&mut self.doc, false) {
                    self.sel.clear();
                    self.sel_conn = None;
                }
            }
            "redo" => {
                if self.hist.step(&mut self.doc, true) {
                    self.sel.clear();
                    self.sel_conn = None;
                }
            }
            "tidy" => {
                let root = self.sel.first().map(|i| self.doc.root_of(*i));
                self.doc.tidy(root);
            }
            "fit" => {
                let r = self.doc.all_bounds();
                self.fit(r);
            }
            "fitsel" => {
                let r = self.doc.bounds(&self.sel);
                self.fit(r);
            }
            "import" => crate::ui::files::pick("mind_outline", || {
                crate::ui::files::Dialog::new()
                    .set_title("Import an outline (Markdown list or indented text)")
                    .add_filter("Text", &["md", "txt"])
            }),
            "picture" => crate::ui::files::pick("mind_pic", || {
                crate::ui::files::Dialog::new().set_title("Add a picture").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "md" => {
                let t = self.doc.outline().into_bytes();
                crate::ui::files::save_bytes(
                    || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export the mind map as a Markdown outline")
                            .add_filter("Markdown", &["md"])
                            .set_file_name("mind.md")
                    },
                    t,
                );
            }
            "svg" | "png" | "pngframe" => {
                let only: Option<HashSet<u32>> = match what {
                    "pngframe" => {
                        let f = self.sel.iter().copied().find(|i| self.doc.get(*i).is_some_and(|o| o.kind == Kind::Frame));
                        match f {
                            Some(f) => {
                                let mut s: HashSet<u32> = self.doc.members(f).into_iter().collect();
                                s.insert(f);
                                Some(s)
                            }
                            None => {
                                notify(Level::Info, "Select a frame first".to_string());
                                return;
                            }
                        }
                    }
                    _ => None,
                };
                let ids: Vec<u32> =
                    only.as_ref().map_or_else(|| self.doc.objs.iter().map(|o| o.id).collect(), |s| s.iter().copied().collect());
                let Some(area) = (if only.is_some() { self.doc.bounds(&ids) } else { self.doc.all_bounds() }).map(|r| r.expand(40.0))
                else {
                    notify(Level::Info, "The board is empty".to_string());
                    return;
                };
                let p = ctx.layer_painter(egui::LayerId::background());
                if what == "svg" {
                    let imgs = self.imgs.clone();
                    let s = draw::svg(&self.doc, &p, area, only.as_ref(), Some(FRAME_FILL), &|id| imgs.get(&id).cloned()).into_bytes();
                    crate::ui::files::save_bytes(
                        || crate::ui::files::Dialog::new().set_title("Export SVG").add_filter("SVG", &["svg"]).set_file_name("board.svg"),
                        s,
                    );
                    return;
                }
                let max = render::max_side(cx.rs) as f32;
                let k = (max / area.width().max(area.height())).min(2.0);
                let (w, h) = ((area.width() * k).ceil() as u32, (area.height() * k).ceil() as u32);
                let v = View { org: pos2(0.0, 0.0) - area.min.to_vec2() * k, zoom: k };
                let mut sh =
                    vec![egui::Shape::rect_filled(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32)), 0.0, theme::BACKGROUND)];
                sh.extend(self.shapes(&p, &v, only.as_ref(), None));
                match render::rgba(ctx, cx.rs, sh, w, h, false)
                    .and_then(|px| crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).ok())
                {
                    Some(b) => crate::ui::files::save_bytes(
                        || crate::ui::files::Dialog::new().set_title("Export PNG").add_filter("PNG", &["png"]).set_file_name("board.png"),
                        b,
                    ),
                    None => notify(Level::Error, "The picture could not be drawn. Try a smaller export size".to_string()),
                }
            }
            _ => {
                if let Some(t) = what.strip_prefix("tpl:") {
                    let d = templates::build(t);
                    let c = self.centre();
                    self.paste_doc(&d, Some(c));
                }
            }
        }
    }

    fn rail(&mut self, ui: &mut egui::Ui) {
        let mut tool = self.tool;
        let column = crate::ui::dock::side_panel("mind_rail", crate::ui::dock::Edge::Left, theme::size::DOCK_NARROW)
            .exact_size(theme::rail_width(ui.ctx(), "mind_rail"))
            .resizable(false);
        column.frame(theme::flush_dock()).show(ui, |ui| {
            theme::rail(
                ui,
                "mind_rail",
                0.0,
                |ui, _| {
                    fn b(ui: &mut egui::Ui, cur: &mut Tool, t: Tool, g: &str, tip: &str) {
                        if ui
                            .add(
                                crate::theme::kit::Button::new(egui::RichText::new(g).size(crate::theme::text::ICON))
                                    .wrap_mode(egui::TextWrapMode::Extend)
                                    .selected(*cur == t)
                                    .wide(theme::size::TOOL_BUTTON),
                            )
                            .on_hover_text(tip)
                            .clicked()
                        {
                            *cur = t;
                        }
                    }
                    b(ui, &mut tool, Tool::Select, "➚", "Select (V)");
                    b(ui, &mut tool, Tool::Hand, "✋", "Move around (H, or hold Space)");
                    b(ui, &mut tool, Tool::Sticky, "▤", "Sticky note (N)");
                    b(ui, &mut tool, Tool::Text, "T", "Text (T)");
                    let shape_on = matches!(tool, Tool::Shape(_));
                    let f = if let Tool::Shape(f) = tool { f } else { Form::Rect };
                    let r = ui
                        .add(
                            crate::theme::kit::Button::new(egui::RichText::new("◆").size(crate::theme::text::ICON))
                                .wrap_mode(egui::TextWrapMode::Extend)
                                .selected(shape_on)
                                .wide(theme::size::TOOL_BUTTON),
                        )
                        .on_hover_text("Shapes (S)");
                    if r.clicked() {
                        tool = Tool::Shape(f);
                    }
                    crate::ui::menu::right_click(&r, |ui| {
                        for (fm, n) in FORMS {
                            if crate::ui::menu::item(ui, "", &n).clicked() {
                                tool = Tool::Shape(fm);
                                ui.close();
                            }
                        }
                    });
                    if shape_on {
                        egui::Popup::from_response(&r).open(true).align(egui::RectAlign::RIGHT_START).show(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.set_max_width(230.0);
                                for (fm, n) in FORMS {
                                    if ui.add(crate::theme::kit::Button::new(n).selected(f == fm)).clicked() {
                                        tool = Tool::Shape(fm);
                                    }
                                }
                            })
                        });
                    }
                    b(ui, &mut tool, Tool::Node, "◉", "Mind-map node (M); Tab adds a child, Enter a sibling");
                    b(ui, &mut tool, Tool::Connect, "↗", "Connector (C): drag from one thing to another");
                    b(ui, &mut tool, Tool::Pen, "✎", "Pen (P)");
                    b(ui, &mut tool, Tool::Marker, "▰", "Highlighter");
                    b(ui, &mut tool, Tool::Eraser, "⌫", "Eraser (E): rub out pen strokes");
                    b(ui, &mut tool, Tool::Frame, "⬚", "Frame (F): a named area that carries what is in it");
                    b(ui, &mut tool, Tool::Stamp, STAMPS[self.stamp], "Stamp: click to place; right-click to choose");
                    let r = ui
                        .add(
                            crate::theme::kit::Button::new(egui::RichText::new("▣").size(crate::theme::text::ICON))
                                .wrap_mode(egui::TextWrapMode::Extend)
                                .wide(theme::size::TOOL_BUTTON),
                        )
                        .on_hover_text("Picture (or drop / paste one)");
                    if r.clicked() {
                        self.todo.push("picture");
                    }
                    ui.separator();
                    let r = ui
                        .add(
                            crate::theme::kit::Button::new(egui::RichText::new("⊞").size(crate::theme::text::ICON))
                                .wrap_mode(egui::TextWrapMode::Extend)
                                .wide(theme::size::TOOL_BUTTON),
                        )
                        .on_hover_text("Templates");
                    crate::ui::menu::of(&r).beside().show(|ui| {
                        ui.set_min_width(220.0);
                        for (id, n, tip) in templates::ALL {
                            if crate::ui::menu::item(ui, "", &n).on_hover_text(tip).clicked() {
                                self.todo.push(Box::leak(format!("tpl:{id}").into_boxed_str()));
                                ui.close();
                            }
                        }
                    });
                    if matches!(tool, Tool::Sticky | Tool::Pen | Tool::Marker | Tool::Stamp) {
                        ui.separator();
                        let col = if tool == Tool::Sticky { self.sticky_col } else { self.pen_col };
                        let r = ui
                            .add(
                                crate::theme::kit::Button::new("")
                                    .wrap_mode(egui::TextWrapMode::Extend)
                                    .fill(draw::c32(col))
                                    .wide(theme::size::TOOL_BUTTON),
                            )
                            .on_hover_text("Colour");
                        crate::ui::menu::of(&r).beside().show(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.set_max_width(180.0);
                                for (n, c) in PALETTE.iter().skip(1) {
                                    if ui
                                        .add(
                                            crate::theme::kit::Button::new("")
                                                .wrap_mode(egui::TextWrapMode::Extend)
                                                .fill(draw::c32(*c))
                                                .wide(24.0),
                                        )
                                        .on_hover_text(*n)
                                        .clicked()
                                    {
                                        if tool == Tool::Sticky {
                                            self.sticky_col = *c;
                                        } else {
                                            self.pen_col = *c;
                                        }
                                        ui.close();
                                    }
                                }
                            })
                        });
                    }
                    if tool == Tool::Stamp {
                        ui.horizontal_wrapped(|ui| {
                            for (i, s) in STAMPS.iter().enumerate() {
                                if crate::theme::kit::selectable_label(ui, self.stamp == i, *s).clicked() {
                                    self.stamp = i;
                                }
                            }
                        });
                    }
                },
                |_| {},
            )
        });
        self.tool = tool;
        let zr = Rect::from_min_size(self.canvas.right_bottom() - vec2(212.0, 46.0), vec2(200.0, 34.0));
        egui::Area::new(egui::Id::unique("mind_zoom")).fixed_pos(zr.min).order(egui::Order::Middle).show(ui.ctx(), |ui| {
            theme::bar_card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let c = self.canvas.center();
                    if crate::theme::icon_btn(ui, "minus", "").on_hover_text("Zoom out").clicked() {
                        self.zoom_at(c, 1.0 / 1.25);
                    }
                    if crate::theme::btn_any(ui, format!("{:.0}%", self.zoom * 100.0)).on_hover_text("Back to 100%").clicked() {
                        let f = 1.0 / self.zoom;
                        self.zoom_at(c, f);
                    }
                    if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Zoom in").clicked() {
                        self.zoom_at(c, 1.25);
                    }
                    if crate::theme::small(ui, "⛶").on_hover_text("Fit everything (Shift+1)").clicked() {
                        self.todo.push("fit");
                    }
                    if ui.add(crate::theme::kit::Button::new("▦").selected(self.minimap)).on_hover_text("Minimap").clicked() {
                        self.minimap = !self.minimap;
                    }
                    let frames: Vec<(u32, String)> = self
                        .doc
                        .objs
                        .iter()
                        .filter(|o| o.kind == Kind::Frame)
                        .map(|o| (o.id, if o.text.is_empty() { "Frame".into() } else { o.text.clone() }))
                        .collect();
                    if !frames.is_empty() {
                        crate::theme::kit::menu_button(ui, "Frames", |ui| {
                            for (id, n) in frames {
                                if crate::ui::menu::item(ui, "", &n).clicked() {
                                    self.sel = vec![id];
                                    self.todo.push("fitsel");
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("Go to a frame");
                    }
                })
            })
        });
        if self.minimap
            && let Some(all) = self.doc.all_bounds()
        {
            let mr = Rect::from_min_size(zr.min - vec2(0.0, 132.0), vec2(200.0, 124.0));
            let p = ui.painter().with_clip_rect(mr);
            p.rect_filled(mr, 8.0, theme::BAR);
            p.rect_stroke(mr, 8.0, Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Inside);
            let view_b = Rect::from_min_max(self.view().b(self.canvas.min), self.view().b(self.canvas.max));
            let world = all.union(view_b).expand(40.0);
            let k = ((mr.width() - 12.0) / world.width()).min((mr.height() - 12.0) / world.height());
            let off = mr.center() - world.center().to_vec2() * k;
            let m = |q: Pos2| off + q.to_vec2() * k;
            for o in &self.doc.objs {
                p.rect_filled(
                    Rect::from_min_max(m(o.aabb().min), m(o.aabb().max)),
                    1.0,
                    if o.kind == Kind::Frame { theme::DOCK } else { draw::c32(o.fill).gamma_multiply(0.9) },
                );
            }
            p.rect_stroke(Rect::from_min_max(m(view_b.min), m(view_b.max)), 2.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
            let resp = ui.interact(mr, egui::Id::unique("mind_minimap"), egui::Sense::click_and_drag());
            if (resp.clicked() || resp.dragged())
                && let Some(q) = resp.interact_pointer_pos()
            {
                let b = ((q - off) / k).to_pos2();
                self.org = self.canvas.center() - b.to_vec2() * self.zoom;
            }
        }
    }

    fn context_bar(&mut self, ui: &mut egui::Ui) {
        let v = self.view();
        let anchor = if let Some(c) = self.sel_conn.and_then(|c| self.doc.conn(c)) {
            let pts = self.doc.path(c);
            along(&pts, 0.5).0
        } else if let Some(r) = self.doc.bounds(&self.sel) {
            pos2(r.center().x, r.min.y)
        } else {
            return;
        };
        let at = v.s(anchor) - vec2(0.0, 56.0);
        let at = pos2(at.x.min(self.canvas.right() - 200.0).max(self.canvas.left() + 70.0), at.y.max(self.canvas.top() + 6.0));
        egui::Area::new(egui::Id::unique("mind_ctx")).fixed_pos(at).pivot(egui::Align2::CENTER_TOP).order(egui::Order::Middle).show(
            ui.ctx(),
            |ui| {
                theme::bar_card().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let swatches = |ui: &mut egui::Ui, none: bool| -> Option<Col> {
                            let mut out = None;
                            ui.horizontal_wrapped(|ui| {
                                ui.set_max_width(190.0);
                                for (n, c) in PALETTE.iter().skip(if none { 0 } else { 1 }) {
                                    if ui
                                        .add(
                                            crate::theme::kit::Button::new(if *c == NONE { "∅" } else { "" })
                                                .wrap_mode(egui::TextWrapMode::Extend)
                                                .fill(draw::c32(*c))
                                                .wide(24.0),
                                        )
                                        .on_hover_text(*n)
                                        .clicked()
                                    {
                                        out = Some(*c);
                                    }
                                }
                            });
                            out
                        };
                        if let Some(cid) = self.sel_conn {
                            let Some(c) = self.doc.conn_mut(cid) else { return };
                            for (r, g, tip) in
                                [(Route::Straight, "╱", "Straight"), (Route::Elbow, "⌐", "Elbow"), (Route::Curved, "∿", "Curved")]
                            {
                                if ui.add(crate::theme::kit::Button::new(g).selected(c.route == r)).on_hover_text(tip).clicked() {
                                    c.route = r;
                                }
                            }
                            crate::theme::kit::menu_button(ui, "Ends ▾", |ui| {
                                ui.label("Start");
                                for (h, n) in HEADS {
                                    if crate::ui::menu::choice(ui, c.head_a == h, &n).clicked() {
                                        c.head_a = h;
                                    }
                                }
                                ui.separator();
                                ui.label("End");
                                for (h, n) in HEADS {
                                    if crate::ui::menu::choice(ui, c.head_b == h, &n).clicked() {
                                        c.head_b = h;
                                    }
                                }
                            });
                            let r = ui
                                .add(
                                    crate::theme::kit::Button::new("")
                                        .wrap_mode(egui::TextWrapMode::Extend)
                                        .fill(draw::c32(c.color))
                                        .wide(22.0),
                                )
                                .on_hover_text("Colour");
                            crate::ui::menu::of(&r).show(|ui| {
                                if let Some(col) = swatches(ui, false) {
                                    c.color = col;
                                }
                            });
                            ui.add(crate::theme::kit::DragValue::new(&mut c.width).range(1.0..=12.0).speed(0.1).suffix(" px"));
                            crate::forge_ui::toggle(ui, &mut c.dash, "Dashed", "");
                            if crate::theme::btn(ui, "Label").on_hover_text("Double-click the line too").clicked() {
                                self.edit_conn = Some(cid);
                            }
                            if crate::theme::btn_any(ui, egui::RichText::new("Delete").color(theme::DANGER)).clicked() {
                                self.todo.push("delete");
                            }
                            return;
                        }
                        let sel = self.sel.clone();
                        let Some(first) = sel.first().and_then(|i| self.doc.get(*i)).cloned() else { return };
                        let each = |d: &mut Doc, f: &dyn Fn(&mut Obj)| {
                            for o in d.objs.iter_mut().filter(|o| sel.contains(&o.id)) {
                                f(o);
                            }
                        };
                        if first.kind != Kind::Image {
                            let r = ui
                                .add(
                                    crate::theme::kit::Button::new("")
                                        .wrap_mode(egui::TextWrapMode::Extend)
                                        .fill(draw::c32(if first.kind == Kind::Pen { first.stroke } else { first.fill }))
                                        .wide(22.0),
                                )
                                .on_hover_text("Colour");
                            crate::ui::menu::of(&r).show(|ui| {
                                if let Some(c) = swatches(ui, first.kind != Kind::Pen) {
                                    each(&mut self.doc, &|o| if o.kind == Kind::Pen { o.stroke = c } else { o.fill = c });
                                }
                            });
                        }
                        if first.kind == Kind::Shape {
                            crate::theme::kit::menu_button(ui, "Shape ▾", |ui| {
                                for (f, n) in FORMS {
                                    if crate::ui::menu::choice(ui, first.form == f, &n).clicked() {
                                        each(&mut self.doc, &|o| o.form = f);
                                    }
                                }
                            });
                            let r = ui.add(crate::theme::kit::Button::new("Border")).on_hover_text("Outline colour");
                            crate::ui::menu::of(&r).show(|ui| {
                                if let Some(c) = swatches(ui, true) {
                                    each(&mut self.doc, &|o| o.stroke = c);
                                }
                            });
                        }
                        if first.has_text() {
                            if crate::theme::small(ui, "A−").on_hover_text("Smaller text").clicked() {
                                each(&mut self.doc, &|o| o.font = (if o.font <= 0.0 { 20.0 } else { o.font } / 1.15).max(6.0));
                            }
                            if crate::theme::small(ui, "A+").on_hover_text("Bigger text").clicked() {
                                each(&mut self.doc, &|o| o.font = (if o.font <= 0.0 { 20.0 } else { o.font } * 1.15).min(300.0));
                            }
                            if first.kind == Kind::Sticky
                                && first.font > 0.0
                                && crate::theme::small(ui, "Auto").on_hover_text("Fit the text to the note").clicked()
                            {
                                each(&mut self.doc, &|o| o.font = 0.0);
                            }
                            if ui
                                .add(crate::theme::kit::Button::new(egui::RichText::new("B").strong()).selected(first.bold))
                                .on_hover_text("Bold (Ctrl+B)")
                                .clicked()
                            {
                                let b = !first.bold;
                                each(&mut self.doc, &|o| o.bold = b);
                            }
                            for (a, g) in [(0u8, "⬅"), (1, "↔"), (2, "➡")] {
                                if ui.add(crate::theme::kit::Button::new(g).selected(first.align == a)).clicked() {
                                    each(&mut self.doc, &|o| o.align = a);
                                }
                            }
                        }
                        if matches!(first.kind, Kind::Sticky | Kind::Node | Kind::Shape)
                            && crate::theme::btn(ui, "+ Child").on_hover_text("Tab").clicked()
                        {
                            self.child(false);
                        }
                        crate::ui::menu::more(ui, "Arrange, align, group, lock", |ui| {
                            for (h, n) in [(2i8, "Bring to front"), (-2, "Send to back")] {
                                if crate::ui::menu::item(ui, "", &n).clicked() {
                                    self.doc.reorder(&sel, h);
                                }
                            }
                            if sel.len() > 1 {
                                ui.separator();
                                for (h, n) in ["Align left", "Align centres", "Align right", "Align tops", "Align middles", "Align bottoms"]
                                    .iter()
                                    .enumerate()
                                {
                                    if crate::ui::menu::item(ui, "", &n).clicked() {
                                        self.doc.align(&sel, h as u8);
                                    }
                                }
                                if sel.len() > 2 {
                                    if crate::ui::menu::item(ui, "grid", "Distribute across").clicked() {
                                        self.doc.distribute(&sel, false);
                                    }
                                    if crate::ui::menu::item(ui, "grid", "Distribute down").clicked() {
                                        self.doc.distribute(&sel, true);
                                    }
                                }
                            }
                            ui.separator();
                            if sel.len() > 1 && crate::ui::menu::item(ui, "group", "Group   Ctrl+G").clicked() {
                                self.doc.group(&sel);
                            }
                            if crate::ui::menu::item(ui, "group", "Ungroup   Ctrl+Shift+G").clicked() {
                                self.doc.ungroup(&sel);
                            }
                            let locked = first.locked;
                            if crate::ui::menu::item(ui, "lock", if locked { "Unlock" } else { "Lock" })
                                .on_hover_text("Locked things cannot be moved")
                                .clicked()
                            {
                                each(&mut self.doc, &|o| o.locked = !locked);
                            }
                            if crate::ui::menu::item(ui, "duplicate", "Duplicate   Ctrl+D").clicked() {
                                self.todo.push("dup");
                            }
                            if first.kind == Kind::Frame && crate::ui::menu::item(ui, "export", "Export this frame as PNG").clicked() {
                                self.todo.push("pngframe");
                            }
                            if matches!(first.kind, Kind::Node) && crate::ui::menu::item(ui, "grid", "Tidy this map").clicked() {
                                self.todo.push("tidy");
                            }
                        });
                        if crate::theme::btn_any(ui, egui::RichText::new("🗑").color(theme::DANGER)).on_hover_text("Delete").clicked() {
                            self.todo.push("delete");
                        }
                    })
                })
            },
        );
    }

    fn board(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        self.canvas = rect;
        if !self.placed {
            self.placed = true;
            if !self.doc.objs.is_empty() {
                self.todo.push("fit");
            } else {
                self.org = rect.center();
            }
        }
        let resp = ui.interact(rect, egui::Id::unique("mind_board"), egui::Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, theme::BACKGROUND);
        theme::heat_lines(ui, rect, 0.3);
        let v = self.view();
        let mut grid = vec![];
        draw::grid(&mut grid, rect, &v);
        p.extend(grid);
        if resp.hovered() {
            let (sc, zd, shift) = ctx.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.shift));
            let at = ctx.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
            if zd != 1.0 {
                self.zoom_at(at, zd);
            } else if shift || sc.x.abs() > sc.y.abs() {
                self.org += if shift && sc.x == 0.0 { vec2(sc.y, 0.0) } else { sc };
            } else if sc.y != 0.0 {
                self.zoom_at(at, (sc.y * 0.0025).exp());
            }
        }
        let v = self.view();
        p.extend(self.shapes(&p, &v, None, self.edit));
        let pointer = resp.interact_pointer_pos().or(ctx.input(|i| i.pointer.hover_pos()));
        let b = pointer.map(|q| v.b(q));
        let mods = ctx.input(|i| i.modifiers);
        let space = ctx.input(|i| i.key_down(egui::Key::Space)) && self.edit.is_none() && !ctx.text_edit_focused();
        let one = (self.sel.len() == 1).then(|| self.doc.get(self.sel[0]).cloned()).flatten().filter(|o| !o.locked && o.kind != Kind::Pen);
        let corners: Vec<Pos2> = one.as_ref().map_or(vec![], |o| o.corners().iter().map(|c| v.s(*c)).collect());
        let knob = one
            .as_ref()
            .filter(|o| o.rotatable())
            .map(|o| v.s(o.world(vec2(0.0, -o.h * 0.5))) + egui::emath::Rot2::from_angle(o.rot) * vec2(0.0, -24.0));
        let anchors: Vec<(Side, Pos2)> = one.as_ref().filter(|o| o.kind != Kind::Frame && self.tool == Tool::Select).map_or(vec![], |o| {
            SIDES
                .iter()
                .map(|s| {
                    let (a, d) = o.anchor(*s);
                    (*s, v.s(a) + d * 16.0)
                })
                .collect()
        });
        let middle = ctx.input(|i| i.pointer.middle_down());
        let grip = self.edit.and_then(|i| self.doc.get(i)).filter(|o| !o.locked && o.kind != Kind::Frame).map(|o| {
            let r = v.r(o.aabb());
            Rect::from_center_size(pos2(r.center().x, r.min.y - 14.0), vec2(52.0, 18.0))
        });
        if resp.drag_started()
            && let (Some(g), Some(id)) = (grip, self.edit)
            && let (Some(from), Some(bp)) = (ctx.input(|i| i.pointer.press_origin()), b)
            && g.expand(4.0).contains(from)
        {
            self.sel = self.doc.with_groups(&[id]);
            self.drag = Drag::Move { last: v.b(from), ids: self.doc.carried(&self.sel) };
            let _ = bp;
        } else if resp.drag_started() {
            let (Some(q), Some(bp)) = (pointer, b) else { return };
            self.drag = if middle || space || self.tool == Tool::Hand {
                Drag::Pan
            } else {
                match self.tool {
                    Tool::Pen | Tool::Marker => Drag::Stroke(vec![bp]),
                    Tool::Eraser => Drag::Erase,
                    Tool::Shape(_) | Tool::Frame => Drag::Make { from: bp },
                    Tool::Connect => match self.hit(bp) {
                        Some(id) => Drag::Link { from: id, side: Side::Auto },
                        None => Drag::None,
                    },
                    _ => {
                        if let (Some(o), Some(k)) = (&one, knob)
                            && k.distance(q) < 10.0
                        {
                            Drag::Rotate { orig: o.clone() }
                        } else if let (Some(o), Some(c)) = (&one, corners.iter().position(|c| c.distance(q) < 9.0)) {
                            Drag::Resize { corner: c, orig: o.clone() }
                        } else if let (Some(o), Some((s, _))) = (
                            &one,
                            anchors.iter().filter(|a| a.1.distance(q) < 15.0).min_by(|a, b| a.1.distance(q).total_cmp(&b.1.distance(q))),
                        ) {
                            Drag::Link { from: o.id, side: *s }
                        } else if let Some(id) = self.hit(bp) {
                            if !self.sel.contains(&id) {
                                self.sel = if mods.shift {
                                    let mut s = self.sel.clone();
                                    s.extend(self.doc.with_groups(&[id]));
                                    s
                                } else {
                                    self.doc.with_groups(&[id])
                                };
                                self.sel_conn = None;
                            }
                            if self.edit != Some(id) {
                                self.edit = None;
                            }
                            Drag::Move { last: bp, ids: self.doc.carried(&self.sel) }
                        } else {
                            if !mods.shift {
                                self.sel.clear();
                            }
                            self.sel_conn = None;
                            self.edit = None;
                            Drag::Marquee { from: bp }
                        }
                    }
                }
            };
        }
        if resp.dragged()
            && let (Some(q), Some(bp)) = (pointer, b)
        {
            match &mut self.drag {
                Drag::Pan => self.org += resp.drag_delta(),
                Drag::Move { last, ids } => {
                    let d = bp - *last;
                    *last = bp;
                    let ids = ids.clone();
                    self.doc.translate(&ids, d);
                }
                Drag::Resize { corner, orig } => {
                    let opp = orig.corners()[(*corner + 2) % 4];
                    let l = rot(bp - opp, -orig.rot);
                    let sgn = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)][*corner];
                    let (mut w, mut h) = ((l.x * sgn.x).max(16.0), (l.y * sgn.y).max(16.0));
                    if mods.shift || orig.kind == Kind::Image || orig.kind == Kind::Stamp {
                        let k = (w / orig.w).max(h / orig.h);
                        w = orig.w * k;
                        h = orig.h * k;
                    }
                    let c = opp + rot(vec2(w * sgn.x, h * sgn.y) * 0.5, orig.rot);
                    let id = orig.id;
                    if let Some(o) = self.doc.get_mut(id) {
                        o.w = w;
                        o.h = h;
                        o.x = c.x - w * 0.5;
                        o.y = c.y - h * 0.5;
                    }
                }
                Drag::Rotate { orig } => {
                    let c = orig.center();
                    let mut a = (bp - c).angle() + std::f32::consts::FRAC_PI_2;
                    if mods.shift {
                        let st = 15f32.to_radians();
                        a = (a / st).round() * st;
                    }
                    let id = orig.id;
                    if let Some(o) = self.doc.get_mut(id) {
                        o.rot = a;
                    }
                }
                Drag::Marquee { from } => {
                    let r = Rect::from_two_pos(v.s(*from), q);
                    p.rect_filled(r, 2.0, theme::ACCENT.gamma_multiply(0.08));
                    p.rect_stroke(r, 2.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                }
                Drag::Make { from } => {
                    let r = Rect::from_two_pos(v.s(*from), q);
                    p.rect_stroke(r, 4.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                }
                Drag::Stroke(pts) => {
                    if pts.last().is_none_or(|l| l.distance(bp) > 1.5 / self.zoom) {
                        pts.push(bp);
                    }
                    let sp: Vec<Pos2> = pts.iter().map(|x| v.s(*x)).collect();
                    let w = if self.tool == Tool::Marker { 18.0 } else { 3.0 } * self.zoom;
                    let mut c = draw::c32(self.pen_col);
                    if self.tool == Tool::Marker {
                        c = c.gamma_multiply(0.45);
                    }
                    p.add(egui::Shape::line(sp, Stroke::new(w.max(1.0), c)));
                }
                Drag::Link { from, side } => {
                    if let Some(o) = self.doc.get(*from) {
                        let a = if *side == Side::Auto { o.anchor(o.facing(bp)).0 } else { o.anchor(*side).0 };
                        p.line_segment([v.s(a), q], Stroke::new(2.0, theme::ACCENT));
                        p.circle_filled(q, 4.0, theme::ACCENT);
                    }
                }
                Drag::Erase => {
                    let tol = 8.0 / self.zoom;
                    let hit: Vec<u32> = self.doc.objs.iter().filter(|o| o.kind == Kind::Pen && o.hit(bp, tol)).map(|o| o.id).collect();
                    if !hit.is_empty() {
                        self.doc.remove(&hit);
                    }
                    p.circle_stroke(q, 8.0, Stroke::new(1.0, theme::TEXT_SECONDARY));
                }
                Drag::None => {}
            }
        }
        if resp.drag_stopped() {
            let bp = b.unwrap_or(Pos2::ZERO);
            match std::mem::replace(&mut self.drag, Drag::None) {
                Drag::Move { ids, .. } => self.doc.reparent(&ids),
                Drag::Marquee { from } => {
                    let r = Rect::from_two_pos(from, bp);
                    let mut hit: Vec<u32> = self
                        .doc
                        .objs
                        .iter()
                        .filter(|o| if o.kind == Kind::Frame { r.contains_rect(o.rect()) } else { r.intersects(o.aabb()) })
                        .map(|o| o.id)
                        .collect();
                    hit = self.doc.with_groups(&hit);
                    for h in hit {
                        if !self.sel.contains(&h) {
                            self.sel.push(h);
                        }
                    }
                }
                Drag::Make { from } => {
                    let r = Rect::from_two_pos(from, bp);
                    let r = if r.width() < 8.0 && r.height() < 8.0 {
                        Rect::from_center_size(from, if self.tool == Tool::Frame { vec2(800.0, 500.0) } else { vec2(160.0, 110.0) })
                    } else {
                        r
                    };
                    if self.tool == Tool::Frame {
                        let n = self.doc.objs.iter().filter(|o| o.kind == Kind::Frame).count() + 1;
                        let id = self.add(frame(r, &format!("Frame {n}")));
                        self.doc.adopt(id);
                    } else if let Tool::Shape(f) = self.tool {
                        let id = self.add(shape(r, f));
                        self.edit = Some(id);
                    }
                    self.tool = Tool::Select;
                }
                Drag::Stroke(pts) => {
                    let marker = self.tool == Tool::Marker;
                    let mut c = self.pen_col;
                    if marker {
                        c[3] = 110;
                    }
                    if let Some(o) = pen(&pts, c, if marker { 18.0 } else { 3.0 }, marker) {
                        self.doc.push(o);
                    }
                }
                Drag::Link { from, side } => {
                    let a = End::on(from, side);
                    let e = match self.hit(bp).filter(|t| *t != from) {
                        Some(t) => End::on(t, Side::Auto),
                        None => End::at(bp),
                    };
                    let id = self.doc.link(a, e, false);
                    self.sel.clear();
                    self.sel_conn = Some(id);
                    if e.obj == 0
                        && let Some(o) = self.doc.get(from).cloned()
                    {
                        let n = self.add(Obj { fill: o.fill, ..sticky(bp, if o.kind == Kind::Sticky { o.fill } else { self.sticky_col }) });
                        if let Some(c) = self.doc.conn_mut(id) {
                            c.b = End::on(n, Side::Auto);
                        }
                        self.sel_conn = None;
                        self.edit = Some(n);
                    }
                }
                _ => {}
            }
        }
        if resp.clicked()
            && let Some(bp) = b
            && !middle
        {
            match self.tool {
                Tool::Sticky => {
                    let id = self.add(sticky(bp, self.sticky_col));
                    self.edit = Some(id);
                    self.tool = Tool::Select;
                }
                Tool::Text => {
                    let id = self.add(text(bp, ""));
                    self.edit = Some(id);
                    self.tool = Tool::Select;
                }
                Tool::Node => {
                    let col = BRANCH[self.doc.roots().len() % BRANCH.len()];
                    let id = self.add(node(bp, "", true, col));
                    self.edit = Some(id);
                    self.tool = Tool::Select;
                }
                Tool::Stamp => {
                    let s = STAMPS[self.stamp];
                    self.add(stamp(bp, s, self.pen_col));
                }
                Tool::Shape(f) => {
                    let id = self.add(shape(Rect::from_center_size(bp, vec2(160.0, 110.0)), f));
                    self.edit = Some(id);
                    self.tool = Tool::Select;
                }
                Tool::Frame => {
                    let n = self.doc.objs.iter().filter(|o| o.kind == Kind::Frame).count() + 1;
                    let id = self.add(frame(Rect::from_center_size(bp, vec2(800.0, 500.0)), &format!("Frame {n}")));
                    self.doc.adopt(id);
                    self.tool = Tool::Select;
                }
                _ => {
                    self.edit = None;
                    self.edit_conn = None;
                    if let Some(id) = self.hit(bp) {
                        if mods.shift {
                            let g = self.doc.with_groups(&[id]);
                            if self.sel.contains(&id) {
                                self.sel.retain(|x| !g.contains(x));
                            } else {
                                self.sel.extend(g);
                            }
                        } else {
                            self.sel = self.doc.with_groups(&[id]);
                        }
                        self.sel_conn = None;
                    } else if let Some(c) = self.hit_conn(bp) {
                        self.sel_conn = Some(c);
                        self.sel.clear();
                    } else {
                        self.sel.clear();
                        self.sel_conn = None;
                    }
                }
            }
        }
        if resp.double_clicked()
            && let Some(bp) = b
        {
            if let Some(id) = self.hit(bp) {
                if self.doc.get(id).is_some_and(|o| o.has_text()) {
                    self.sel = vec![id];
                    self.edit = Some(id);
                }
            } else if let Some(c) = self.hit_conn(bp) {
                self.sel_conn = Some(c);
                self.edit_conn = Some(c);
            } else if self.tool == Tool::Select {
                let id = self.add(sticky(bp, self.sticky_col));
                self.edit = Some(id);
            }
        }
        let ember = theme::ACCENT;
        for id in &self.sel {
            if let Some(o) = self.doc.get(*id) {
                let c: Vec<Pos2> = o.corners().iter().map(|x| v.s(*x)).collect();
                p.add(egui::Shape::closed_line(c, Stroke::new(1.5, if o.locked { theme::TEXT_MUTED } else { ember })));
            }
        }
        if self.edit.is_none() && matches!(self.drag, Drag::None | Drag::Resize { .. } | Drag::Rotate { .. }) {
            for c in &corners {
                p.rect_filled(Rect::from_center_size(*c, vec2(9.0, 9.0)), 2.0, crate::theme::TEXT);
                p.rect_stroke(Rect::from_center_size(*c, vec2(9.0, 9.0)), 2.0, Stroke::new(1.0, ember), egui::StrokeKind::Inside);
            }
            if let Some(k) = knob {
                p.circle_filled(k, 5.0, ember);
            }
            for (_, a) in &anchors {
                let hot = resp.hover_pos().is_some_and(|q| a.distance(q) < 15.0);
                let r = if hot { 10.0 } else { 7.0 };
                p.circle_filled(*a, r, if hot { ember } else { theme::BAR });
                p.circle_stroke(*a, r, Stroke::new(2.0, ember));
                if hot {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
            }
        }
        let cursor = match self.tool {
            Tool::Hand => egui::CursorIcon::Grab,
            Tool::Select => egui::CursorIcon::Default,
            _ => egui::CursorIcon::Crosshair,
        };
        if resp.hovered() {
            ctx.set_cursor_icon(if matches!(self.drag, Drag::Pan) || space { egui::CursorIcon::Grabbing } else { cursor });
        }
        if let Some(id) = self.edit
            && let Some(o) = self.doc.get(id).cloned()
        {
            let (fs, r) = match draw::layout(&p, &o, self.zoom) {
                Some((_, s)) => (s, Rect::from_center_size(v.s(o.center()), vec2(o.w, o.h) * self.zoom).shrink(8.0 * self.zoom)),
                None => (20.0, v.r(o.rect())),
            };
            let r = if o.kind == Kind::Frame { draw::frame_title_rect(&o, &v, 13.0).expand2(vec2(80.0, 0.0)) } else { r };
            let fs = if o.kind == Kind::Frame { 13.0 } else { fs * self.zoom };
            let mut t = o.text.clone();
            let out = ui.put(
                r,
                crate::theme::kit::TextEdit::multiline(&mut t)
                    .id(egui::Id::unique(("mind_edit", id)))
                    .frame(egui::Frame::NONE)
                    .font(egui::FontId::new(fs.max(6.0), draw::family(o.bold)))
                    .text_color(draw::ink(&o))
                    .desired_width(r.width())
                    .desired_rows(1)
                    .align(match o.align {
                        0 => egui::Align2::LEFT_CENTER,
                        2 => egui::Align2::RIGHT_CENTER,
                        _ => egui::Align2::CENTER_CENTER,
                    })
                    .lock_focus(true),
            );
            if !out.has_focus() && !out.lost_focus() {
                out.request_focus();
            }
            if out.changed()
                && let Some(m) = self.doc.get_mut(id)
            {
                m.text = t;
                if m.kind == Kind::Text || m.kind == Kind::Node {
                    let lines = m.text.lines().count().max(1) as f32;
                    let f = if m.font > 0.0 { m.font } else { 20.0 };
                    m.h = m.h.max(lines * f * 1.35 + 8.0);
                    if m.kind == Kind::Node {
                        let wmax = m.text.lines().map(|l| l.chars().count()).max().unwrap_or(4) as f32 * f * 0.56 + 40.0;
                        m.w = m.w.max(wmax.min(420.0));
                    }
                }
            }
            if out.changed()
                && let Some(m) = self.doc.get_mut(id)
                && let Some(h) = draw::needed_height(&p, m)
            {
                m.h = h;
            }
            if let Some(g) = grip {
                p.rect_filled(g, 9.0, theme::DOCK);
                p.rect_stroke(g, 9.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
                for dx in [-10.0, 0.0, 10.0] {
                    p.circle_filled(g.center() + vec2(dx, 0.0), 2.0, theme::TEXT);
                }
                if resp.hover_pos().is_some_and(|q| g.contains(q)) {
                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                }
            }
            let moving = matches!(self.drag, Drag::Move { .. })
                || grip.is_some_and(|g| ctx.input(|i| i.pointer.press_origin()).is_some_and(|q| g.expand(4.0).contains(q)));
            let (esc, tab, enter) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Tab),
                    i.key_pressed(egui::Key::Enter) && !i.modifiers.shift && o.kind == Kind::Node,
                )
            });
            if esc || out.lost_focus() && !tab && !enter && !moving {
                self.edit = None;
            }
            if tab && matches!(o.kind, Kind::Node | Kind::Sticky) {
                self.edit = None;
                self.child(false);
            }
            if enter {
                self.edit = None;
                if self.doc.parent(id).is_some() {
                    self.child(true);
                }
            }
        }
        if let Some(cid) = self.edit_conn
            && let Some(c) = self.doc.conn(cid).cloned()
        {
            let mid = v.s(along(&self.doc.path(&c), 0.5).0);
            let mut t = c.label.clone();
            let out = ui.put(
                Rect::from_center_size(mid, vec2(180.0, 26.0)),
                crate::theme::kit::TextEdit::singleline(&mut t)
                    .id(egui::Id::unique(("mind_label", cid)))
                    .hint_text("Label")
                    .align(egui::Align2::CENTER_CENTER),
            );
            if !out.has_focus() && !out.lost_focus() {
                out.request_focus();
            }
            if out.changed()
                && let Some(m) = self.doc.conn_mut(cid)
            {
                m.label = t;
            }
            if out.lost_focus() {
                self.edit_conn = None;
            }
        }
        let drops: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for d in drops {
            if d.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e))
                && let Ok(bytes) = std::fs::read(&d)
            {
                let at = b.unwrap_or(self.centre());
                self.add_picture(bytes, at);
            }
        }
        if !matches!(self.drag, Drag::None) {
            ctx.request_repaint();
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.edit.is_some() || self.edit_conn.is_some() || ctx.text_edit_focused() {
            return;
        }
        for e in ctx.input(|i| i.events.clone()) {
            match e {
                egui::Event::Copy => self.copy(),
                egui::Event::Cut => {
                    self.copy();
                    self.todo.push("delete");
                }
                egui::Event::Paste(t) => {
                    if let Some(c) = self.clip.clone() {
                        self.paste_doc(&c, None);
                    } else if !t.trim().is_empty() {
                        let at = self.centre();
                        if t.lines().count() > 1 && t.trim_start().starts_with(['-', '*']) {
                            self.sel = self.doc.import_outline(&t, at);
                        } else {
                            let id = self.add(sticky(at, self.sticky_col));
                            if let Some(o) = self.doc.get_mut(id) {
                                o.text = t.trim().to_string();
                                if let Some(h) = draw::needed_height(&ctx.layer_painter(egui::LayerId::background()), o) {
                                    o.h = h;
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        let (m, k) = ctx.input(|i| (i.modifiers, i.keys_down.clone()));
        let _ = k;
        let press = |key| ctx.input(|i| i.key_pressed(key));
        if press(egui::Key::Delete) || press(egui::Key::Backspace) {
            self.todo.push("delete");
        }
        if m.command {
            if press(egui::Key::Z) {
                self.todo.push(if m.shift { "redo" } else { "undo" });
            }
            if press(egui::Key::Y) {
                self.todo.push("redo");
            }
            if press(egui::Key::D) {
                self.todo.push("dup");
            }
            if press(egui::Key::A) {
                self.sel = self.doc.objs.iter().map(|o| o.id).collect();
            }
            if press(egui::Key::G) {
                let s = self.sel.clone();
                if m.shift { self.doc.ungroup(&s) } else { self.doc.group(&s) }
            }
            return;
        }
        if m.shift && press(egui::Key::Num1) {
            self.todo.push("fit");
        }
        if m.shift && press(egui::Key::Num2) {
            self.todo.push("fitsel");
        }
        if press(egui::Key::Escape) {
            self.sel.clear();
            self.sel_conn = None;
            self.tool = Tool::Select;
        }
        if press(egui::Key::Tab) {
            self.child(false);
        }
        if press(egui::Key::Enter) {
            if let [id] = self.sel[..] {
                if self.doc.parent(id).is_some() && self.doc.get(id).is_some_and(|o| o.kind == Kind::Node) {
                    self.child(true);
                } else if self.doc.get(id).is_some_and(|o| o.has_text()) {
                    self.edit = Some(id);
                }
            }
        }
        for (key, t) in [
            (egui::Key::V, Tool::Select),
            (egui::Key::H, Tool::Hand),
            (egui::Key::N, Tool::Sticky),
            (egui::Key::T, Tool::Text),
            (egui::Key::S, Tool::Shape(Form::Rect)),
            (egui::Key::M, Tool::Node),
            (egui::Key::P, Tool::Pen),
            (egui::Key::E, Tool::Eraser),
            (egui::Key::C, Tool::Connect),
            (egui::Key::F, Tool::Frame),
        ] {
            if !m.shift && press(key) {
                self.tool = t;
            }
        }
        let step = if m.shift { 10.0 } else { 1.0 };
        let mut d = Vec2::ZERO;
        if press(egui::Key::ArrowLeft) {
            d.x -= step;
        }
        if press(egui::Key::ArrowRight) {
            d.x += step;
        }
        if press(egui::Key::ArrowUp) {
            d.y -= step;
        }
        if press(egui::Key::ArrowDown) {
            d.y += step;
        }
        if d != Vec2::ZERO && !self.sel.is_empty() {
            let ids = self.doc.carried(&self.sel);
            self.doc.translate(&ids, d);
        }
    }
}

impl Tab for Mind {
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
        let outline = crate::formats::md::md_to_outline(&text);
        if outline.trim().is_empty() {
            return false;
        }
        let at = self.centre();
        self.sel = self.doc.import_outline(&outline, at);
        true
    }
    fn catches_drop(&self, p: &std::path::Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e))
    }
    fn id(&self) -> &'static str {
        "mind"
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if crate::ui::menu::item(ui, "import", "Import an outline…").clicked() {
            self.todo.push("import");
            ui.close();
        }
        if crate::ui::menu::item(ui, "grid", "Tidy the mind map").clicked() {
            self.todo.push("tidy");
            ui.close();
        }
        crate::ui::menu::check(ui, &mut self.minimap, "Minimap");
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(p) = crate::ui::files::take("mind_outline")
            && let Ok(t) = std::fs::read_to_string(&p)
        {
            let at = self.centre();
            self.sel = self.doc.import_outline(&t, at);
        }
        if let Some(p) = crate::ui::files::take("mind_pic")
            && let Ok(b) = std::fs::read(&p)
        {
            let at = self.centre();
            self.add_picture(b, at);
        }
        self.textures(&ctx);
        let mut rt: Vec<&'static str> = vec![];
        theme::module_bar(
            ui,
            "mind",
            |ui| {
                ui.label(
                    egui::RichText::new(match self.tool {
                        Tool::Connect => "Drag from one thing to another",
                        Tool::Pen | Tool::Marker => "Draw on the board",
                        Tool::Eraser => "Rub over pen strokes",
                        Tool::Hand => "Drag to move around",
                        Tool::Select => "",
                        _ => "Click or drag on the board",
                    })
                    .color(theme::TEXT_MUTED),
                );
            },
            |ui| {
                let r = theme::primary_button(ui, "export", "Export", "PNG picture, SVG, or the mind map as a Markdown outline");
                crate::ui::export_card::buttons_under(&r, |ui| {
                    for (a, l) in [
                        ("png", "Whole board as PNG"),
                        ("pngframe", "Selected frame as PNG"),
                        ("svg", "Whole board as SVG"),
                        ("md", "Mind map as a Markdown outline"),
                    ] {
                        if crate::theme::btn_any(ui, l).clicked() {
                            rt.push(a);
                            ui.close();
                        }
                    }
                });
            },
        );
        self.todo.extend(rt);
        self.rail(ui);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            self.board(ui);
            if self.edit.is_none() && matches!(self.drag, Drag::None) {
                self.context_bar(ui);
            }
        });
        self.keys(&ctx);
        for t in std::mem::take(&mut self.todo) {
            match t {
                "delete" => self.delete(),
                "dup" => {
                    self.copy();
                    if let Some(c) = self.clip.clone() {
                        self.paste_doc(&c, None);
                    }
                }
                t => self.run(t, cx, &ctx),
            }
        }
        if self.hist.changed(&self.doc) && matches!(self.drag, Drag::None) {
            self.hist.record(&self.doc);
            self.rev += 1;
        }
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.doc = templates::build("mindmap");
        let k = templates::build("kanban");
        self.doc.paste(&k, vec2(0.0, 520.0));
        self.hist.sync(&self.doc);
        self.placed = false;
    }
    fn help(&self) -> &'static str {
        "Tools on the left: Select (V), Hand (H / Space / middle drag), Sticky (N), Text (T), Shapes (S, right-click for forms), Mind-map node (M), Connector (C), Pen (P), Highlighter, Eraser (E), Frame (F), Stamp, Picture, Templates\nWheel zooms at the cursor, Shift+wheel pans; Shift+1 fits everything, Shift+2 the selection; minimap and frame list bottom right\nClick selects, Shift adds, drag empty space to box-select; white squares resize (Shift keeps shape), the dot turns; drag a blue dot to connect or to grow a new sticky\nDouble-click edits text (empty space: new sticky); Tab adds a child, Enter a sibling; Esc stops\nThe bar over the selection: colour, shape, border, text size, bold, align, + Child, ⋯ (order, align, group, lock, duplicate); connectors: straight / elbow / curved, ends, colour, width, dash, label\nCtrl+C / X / V / D, Ctrl+G group, Ctrl+Z / Y, arrows nudge. Drop or paste pictures. Export: PNG (board or frame), SVG, Markdown outline"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc.objs.is_empty() && self.doc.conns.is_empty() {
            return vec![];
        }
        let mut v = vec![("mind.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for o in self.doc.objs.iter().filter(|o| o.kind == Kind::Image) {
            if let Some(b) = self.imgs.get(&o.img) {
                v.push((format!("img/{}", o.img), b.to_vec()));
            }
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Mind { rev, ..Mind::fresh() };
        if let Some(d) = e.get("mind.json").and_then(|b| Doc::load(b)) {
            self.doc = d;
        }
        for (k, b) in e {
            if let Some(id) = k.strip_prefix("img/").and_then(|n| n.parse::<u32>().ok()) {
                self.imgs.insert(id, Arc::new(b.clone()));
            }
        }
        self.hist.sync(&self.doc);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Mind { rev, ..Mind::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Tidy the mind map", "tidy"),
            ("Fit the board in view", "fit"),
            ("Export board as PNG", "png"),
            ("Export board as SVG", "svg"),
            ("Export Markdown outline", "md"),
            ("Import an outline", "import"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["tidy", "fit", "png", "svg", "md", "import"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}
