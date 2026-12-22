use crate::gpu::Gpu;
use crate::modules::texture::tabs::generate::{flip_settings, theme};
use crate::modules::*;
use crate::texgen::{
    Lab,
    anim::{self, ADDABLE, Graph, OUT_ID, OUT_PORTS, Ty},
    animenc::{self, Format},
    ui::{self, FlipSettings, PrevOpts, Preview, SharedGpu},
};
use crate::ui::nodekit::{self, Picks, Wire};
#[allow(unused_imports)]
use eframe::egui_wgpu;
use egui::{Color32, Pos2, Rect, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use std::{any::Any, collections::HashMap, path::Path, sync::Arc, sync::Mutex};

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(NodesTab::new(gpu, rs))
}

const NODE_W: f32 = 190.0;
const ROW: f32 = 24.0;
const HEAD: f32 = 24.0;
const PRESETS: &[(&str, &str)] = &[
    ("scroll", "Scroll"),
    ("diagonal", "Diagonal scroll"),
    ("water", "Water"),
    ("pulse", "Pulse glow"),
    ("flicker", "Flicker"),
    ("flipbook", "Flipbook"),
    ("spin", "Spin"),
    ("blink", "Blink"),
    ("empty", "Empty"),
];

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    graphs: Vec<(u32, Graph)>,
    selected: Option<u32>,
    flip: Option<FlipSettings>,
}

struct Link {
    from: u32,
}
struct NodesTab {
    gpu: Gpu,
    rs: egui_wgpu::RenderState,
    lab: Arc<Lab>,
    sel_tex: Option<u32>,
    sel_node: Option<u32>,
    scene: Rect,
    link: Option<Link>,
    playing: bool,
    speed: f32,
    t: f32,
    pv: Preview,
    sgpu: SharedGpu,
    status: String,
    flip: FlipSettings,
    fit_for: Option<u32>,
    out_fps: f32,
    picks: Picks,
}
fn parse_graph_msg(payload: &str) -> Option<(u32, Graph)> {
    let v: serde_json::Value = serde_json::from_str(payload).ok()?;
    let id = v.get("texture")?.as_u64()? as u32;
    let q: anim::QuickOpts = serde_json::from_value(v.get("graph")?.get("quick")?.clone()).ok()?;
    Some((id, anim::build_quick(&q)?))
}
fn node_rows(g: &Graph, id: u32) -> (usize, usize, bool, usize) {
    let n = g.node(id).unwrap();
    let d = anim::ndef(n.ty);
    let bound: Vec<usize> = d.inputs.iter().filter_map(|i| if let anim::Dflt::Param(j) = i.d { Some(j) } else { None }).collect();
    let free = d.params.len() - bound.len();
    let sel = (!d.sels.is_empty()) as usize;
    let extra = if n.ty == Ty::Out { 3 } else { 0 };
    (d.inputs.len(), sel + free + extra, n.ty == Ty::Wave, d.inputs.len() + sel + free + extra)
}
fn node_h(g: &Graph, id: u32) -> f32 {
    let (_, _, plot, total) = node_rows(g, id);
    HEAD + total as f32 * ROW + if plot { 48.0 } else { 0.0 } + 6.0
}
fn in_pos(g: &Graph, id: u32, port: usize) -> Pos2 {
    let n = g.node(id).unwrap();
    pos2(n.x, n.y + HEAD + port as f32 * ROW + ROW / 2.0)
}
fn out_pos(g: &Graph, id: u32) -> Pos2 {
    let n = g.node(id).unwrap();
    pos2(n.x + NODE_W, n.y + HEAD / 2.0)
}
fn wire(painter: &egui::Painter, a: Pos2, b: Pos2, st: Stroke) {
    let dx = ((b.x - a.x).abs() * 0.5).max(50.0);
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        [a, a + vec2(dx, 0.0), b - vec2(dx, 0.0), b],
        false,
        Color32::TRANSPARENT,
        st,
    ));
}

impl NodesTab {
    fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Self {
        Self {
            gpu: gpu.clone(),
            rs: rs.clone(),
            lab: Lab::global(gpu),
            sel_tex: None,
            sel_node: None,
            scene: Rect::ZERO,
            link: None,
            playing: true,
            speed: 1.0,
            t: 0.0,
            pv: Preview::default(),
            sgpu: SharedGpu::default(),
            status: String::new(),
            flip: FlipSettings::default(),
            fit_for: None,
            out_fps: 12.0,
            picks: Picks::default(),
        }
    }
    fn graph(&self) -> Option<Graph> {
        self.sel_tex.and_then(anim::store_get)
    }
    fn set_graph(&self, g: Option<Graph>) {
        if let Some(id) = self.sel_tex {
            anim::store_set(id, g);
        }
    }

    fn export_menu(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, g: &Graph, id: u32) {
        let name = cx.shared.texture(id).map(|t| t.name.clone()).unwrap_or_default();
        let n = ui::slug(&name);
        let Some(s) = self.sgpu.get(&self.lab, cx, id) else { return };
        theme::section(ui, "Frames");
        flip_settings(ui, &mut self.flip, &mut self.out_fps);
        theme::section(ui, "Sprite sheet");
        if crate::theme::btn(ui, "PNG…").on_hover_text("Every frame of one loop in a grid").clicked() {
            let sh = self.lab.bake_flipbook(&s, g, self.flip.cols, self.flip.rows, self.flip.frame_px, self.flip.duration);
            let px = sh.read(&self.gpu);
            ui::save_png(sh.w, sh.h, &px, &format!("{n}_sheet"));
            ui.close();
        }
        if crate::theme::btn(ui, "Add to the project").on_hover_text("As a new project texture (name_flipbook)").clicked() {
            let t0 = std::time::Instant::now();
            let sh = self.lab.bake_flipbook(&s, g, self.flip.cols, self.flip.rows, self.flip.frame_px, self.flip.duration);
            let px = sh.read(&self.gpu);
            let nid = cx.shared.add_texture(&format!("{name}_flipbook"), sh.w, sh.h, px);
            self.status = format!("Added a {}x{} flipbook (#{nid}) in {:.0} ms", sh.w, sh.h, t0.elapsed().as_secs_f64() * 1000.0);
            ui.close();
        }
        theme::section(ui, "Animated image or video");
        ui.horizontal_wrapped(|ui| {
            for f in Format::ALL.into_iter().filter(|f| animenc::video_available(*f)) {
                if crate::theme::btn_any(ui, format!("{}…", f.label()))
                    .on_hover_text("One loop, transparent where the format allows")
                    .clicked()
                {
                    if let Some(m) =
                        animenc::save_texture_anim(&self.gpu, &s, g, &n, self.flip.frame_px, self.out_fps, self.flip.duration, f)
                    {
                        self.status = m;
                    }
                    ui.close();
                }
            }
        });
        theme::section(ui, "Engine");
        if crate::theme::btn_any(ui, format!("{} shader…", "Godot"))
            .on_hover_text("The animation as a shader for your game engine")
            .clicked()
        {
            match g.godot_shader(&name) {
                Some(sh) => {
                    let (ext, text) = ("gdshader", sh);
                    ui::save_text(&n, ext, &text);
                }
                None => self.status = "Graph has a cycle".into(),
            }
            ui.close();
        }
    }
    fn editor(&mut self, ui: &mut egui::Ui, g: &mut Graph) -> bool {
        let mut changed = false;
        let t = self.t;
        let rect = if self.scene.is_positive() && self.fit_for == self.sel_tex {
            self.scene
        } else {
            let mut r = Rect::NOTHING;
            for n in &g.nodes {
                r = r.union(Rect::from_min_size(pos2(n.x, n.y), vec2(NODE_W, node_h(g, n.id))));
            }
            self.fit_for = self.sel_tex;
            r.expand(30.0)
        };
        self.scene = rect;
        let sc = egui::containers::Scene::new().zoom_range(0.25..=1.5).max_inner_size(vec2(6000.0, 6000.0)).scroll_zooms(false);
        let mut scene = self.scene;
        let mut link = self.link.take();
        let mut sel = self.sel_node;
        sc.show(ui, &mut scene, |ui| {
            let ptr =
                ui.ctx().layer_transform_from_global(ui.layer_id()).and_then(|tr| ui.input(|i| i.pointer.latest_pos()).map(|p| tr * p));
            let same = |p: Pos2| p;
            let rects: Vec<(u32, Rect)> =
                g.nodes.iter().map(|n| (n.id, Rect::from_min_size(pos2(n.x, n.y), vec2(NODE_W, node_h(g, n.id))))).collect();
            let rect_of = |id: u32| rects.iter().find(|r| r.0 == id).map(|r| r.1);
            let mut wires: Vec<Wire> = vec![];
            for n in &g.nodes {
                for port in 0..anim::ndef(n.ty).inputs.len() {
                    if let Some(s) = n.inp[port].filter(|s| g.node(*s).is_some()) {
                        wires.push(Wire {
                            key: nodekit::link_key(s, 0, n.id, port),
                            a: out_pos(g, s),
                            b: in_pos(g, n.id, port),
                            stroke: Stroke::new(3.0, crate::theme::TEXT_SECONDARY),
                        });
                    }
                }
            }
            nodekit::draw_frames(ui, &g.layout, &rect_of, &same);
            nodekit::draw_wires(ui, &g.layout, &wires, &same);
            if let (Some(l), Some(p)) = (&link, ptr) {
                wire(ui.painter(), out_pos(g, l.from), p, Stroke::new(3.0, crate::theme::ACCENT));
            }
            let ids: Vec<u32> = g.nodes.iter().map(|n| n.id).collect();
            let mut remove = None;
            let mut connect: Option<(u32, usize, u32)> = None;
            let mut cut: Option<(u32, usize)> = None;
            let mut start: Option<u32> = None;
            for id in ids {
                let (n_in, _, plot, _) = node_rows(g, id);
                let h = node_h(g, id);
                let (x, y, ty) = {
                    let n = g.node(id).unwrap();
                    (n.x, n.y, n.ty)
                };
                let d = anim::ndef(ty);
                let r = Rect::from_min_size(pos2(x, y), vec2(NODE_W, h));
                ui.painter().rect_filled(r.translate(vec2(3.0, 3.0)), 3.0, crate::theme::a(crate::theme::SHADOW, 90));
                ui.painter().rect_filled(r, 3.0, crate::theme::DOCK);
                let head = Rect::from_min_size(r.min, vec2(NODE_W, HEAD));
                ui.painter().rect_filled(head, 3.0, Color32::from_rgb(d.color[0], d.color[1], d.color[2]));
                let lit = sel == Some(id) || self.picks.set.contains(&id);
                ui.painter().rect_stroke(
                    r,
                    3.0,
                    Stroke::new(if lit { 3.0 } else { 1.5 }, if lit { crate::theme::SUCCESS } else { crate::theme::BAR }),
                    egui::StrokeKind::Outside,
                );
                ui.painter().text(
                    head.min + vec2(10.0, HEAD / 2.0),
                    egui::Align2::LEFT_CENTER,
                    d.label,
                    egui::FontId::proportional(crate::theme::text::SMALL),
                    crate::theme::TEXT,
                );
                let hr = ui.interact(head, egui::Id::unique(("nhead", id)), egui::Sense::click_and_drag());
                if hr.clicked() || hr.drag_started() {
                    sel = Some(id);
                    self.picks.click(id, ui.input(|i| i.modifiers.command));
                }
                if hr.dragged() {
                    let dl = hr.drag_delta();
                    for m in self.picks.moving(id) {
                        if let Some(n) = g.node_mut(m) {
                            n.x += dl.x;
                            n.y += dl.y;
                        }
                    }
                    changed = true;
                }
                if ty != Ty::Out {
                    let xr = Rect::from_center_size(pos2(r.right() - 34.0, y + HEAD / 2.0), vec2(16.0, 16.0));
                    if ui.put(xr, crate::theme::kit::Button::new("x").small().frame(false)).on_hover_text("delete node").clicked() {
                        remove = Some(id);
                    }
                    let o = out_pos(g, id);
                    ui.painter().circle(o, 6.5, crate::theme::ACCENT, Stroke::new(2.0, crate::theme::BACKGROUND));
                    let or = ui.interact(Rect::from_center_size(o, vec2(18.0, 18.0)), egui::Id::unique(("nout", id)), egui::Sense::drag());
                    if or.drag_started() {
                        start = Some(id);
                    }
                }
                let mut row_y = y + HEAD;
                for port in 0..n_in {
                    let idef = &d.inputs[port];
                    let ip = in_pos(g, id, port);
                    let linked = g.node(id).unwrap().inp[port].is_some_and(|s| g.node(s).is_some());
                    ui.painter().circle(
                        ip,
                        6.0,
                        if linked { crate::theme::SUCCESS } else { crate::theme::PLAY },
                        Stroke::new(2.0, crate::theme::BACKGROUND),
                    );
                    let pr = ui.interact(
                        Rect::from_center_size(ip, vec2(18.0, 18.0)),
                        egui::Id::unique(("nin", id, port)),
                        egui::Sense::click_and_drag(),
                    );
                    if pr.drag_started() || pr.clicked() {
                        if linked {
                            cut = Some((id, port));
                            if let Some(s) = g.node(id).unwrap().inp[port] {
                                if pr.drag_started() {
                                    start = Some(s);
                                }
                            }
                        }
                    }
                    let label = if ty == Ty::Out { OUT_PORTS[port] } else { idef.label };
                    let row = Rect::from_min_size(pos2(x + 12.0, row_y), vec2(NODE_W - 20.0, ROW));
                    ui.painter().text(
                        row.min + vec2(0.0, ROW / 2.0),
                        egui::Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_SECONDARY,
                    );
                    if !linked {
                        match idef.d {
                            anim::Dflt::Param(j) => {
                                let pd = &d.params[j];
                                let mut v = g.node(id).unwrap().p[j];
                                let rr = Rect::from_min_size(pos2(row.right() - 76.0, row_y + 2.0), vec2(76.0, ROW - 4.0));
                                if ui.put(rr, crate::theme::drag_value(&mut v).speed(pd.step as f64)).changed() {
                                    g.node_mut(id).unwrap().p[j] = v;
                                    changed = true;
                                }
                            }
                            anim::Dflt::Time => {
                                ui.painter().text(
                                    pos2(row.right(), row_y + ROW / 2.0),
                                    egui::Align2::RIGHT_CENTER,
                                    "TIME",
                                    egui::FontId::proportional(crate::theme::text::SMALL),
                                    crate::theme::TEXT_MUTED,
                                );
                            }
                            anim::Dflt::Const(c) => {
                                ui.painter().text(
                                    pos2(row.right(), row_y + ROW / 2.0),
                                    egui::Align2::RIGHT_CENTER,
                                    format!("{c}"),
                                    egui::FontId::proportional(crate::theme::text::SMALL),
                                    crate::theme::TEXT_MUTED,
                                );
                            }
                        }
                    }
                    row_y += ROW;
                }
                if !d.sels.is_empty() {
                    let mut s = g.node(id).unwrap().sel as usize;
                    let rr = Rect::from_min_size(pos2(x + 8.0, row_y + 2.0), vec2(NODE_W - 16.0, ROW - 4.0));
                    ui.put(rr, |ui: &mut egui::Ui| {
                        crate::theme::kit::ComboBox::from_id_salt(("nsel", id))
                            .selected_text(format!("{}: {}", d.sel_label, d.sels[s]))
                            .width(NODE_W - 28.0)
                            .show_ui(ui, |ui| {
                                for (k, o) in d.sels.iter().enumerate() {
                                    if crate::theme::kit::selectable_value(ui, &mut s, k, *o).clicked() {
                                        changed = true;
                                    }
                                }
                            })
                            .response
                    });
                    g.node_mut(id).unwrap().sel = s as u8;
                    row_y += ROW;
                }
                let bound: Vec<usize> =
                    d.inputs.iter().filter_map(|i| if let anim::Dflt::Param(j) = i.d { Some(j) } else { None }).collect();
                for (j, pd) in d.params.iter().enumerate() {
                    if bound.contains(&j) {
                        continue;
                    }
                    ui.painter().text(
                        pos2(x + 12.0, row_y + ROW / 2.0),
                        egui::Align2::LEFT_CENTER,
                        pd.label,
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_SECONDARY,
                    );
                    let mut v = g.node(id).unwrap().p[j];
                    let rr = Rect::from_min_size(pos2(x + NODE_W - 88.0, row_y + 2.0), vec2(76.0, ROW - 4.0));
                    if ui.put(rr, crate::theme::drag_value(&mut v).speed(pd.step as f64)).changed() {
                        g.node_mut(id).unwrap().p[j] = v;
                        changed = true;
                    }
                    row_y += ROW;
                }
                if plot {
                    let pr = Rect::from_min_size(pos2(x + 8.0, row_y + 2.0), vec2(NODE_W - 16.0, 42.0));
                    ui.painter().rect_filled(pr, 2.0, crate::theme::BAR);
                    let pts: Vec<f32> = (0..=80).map(|i| g.eval_node(id, i as f32 / 80.0 * 4.0)).collect();
                    let (mut mn, mut mx) =
                        pts.iter().filter(|v| v.is_finite()).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
                    if mn > mx {
                        mn = 0.0;
                        mx = 1.0;
                    }
                    if mx - mn < 1e-6 {
                        mn -= 1.0;
                        mx += 1.0;
                    }
                    let mut line: Vec<Pos2> = vec![];
                    let st = Stroke::new(1.5, crate::theme::ACCENT);
                    for (i, v) in pts.iter().enumerate() {
                        if v.is_finite() {
                            line.push(pos2(
                                pr.left() + i as f32 / 80.0 * pr.width(),
                                pr.bottom() - 4.0 - (v - mn) / (mx - mn) * (pr.height() - 8.0),
                            ));
                        } else if !line.is_empty() {
                            ui.painter().add(egui::Shape::line(std::mem::take(&mut line), st));
                        }
                    }
                    if line.len() > 1 {
                        ui.painter().add(egui::Shape::line(line, st));
                    }
                    let ph = pr.left() + ((t % 4.0) / 4.0) * pr.width();
                    ui.painter().line_segment([pos2(ph, pr.top()), pos2(ph, pr.bottom())], Stroke::new(1.0, crate::theme::WARNING));
                    row_y += 48.0;
                }
                if ty == Ty::Out {
                    ui.painter().text(
                        pos2(x + 12.0, row_y + ROW / 2.0),
                        egui::Align2::LEFT_CENTER,
                        "flipbook",
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_SECONDARY,
                    );
                    let (mut c, mut rw) = (g.cols, g.rows);
                    ui.put(
                        Rect::from_min_size(pos2(x + 78.0, row_y + 2.0), vec2(48.0, ROW - 4.0)),
                        crate::theme::drag_value(&mut c).range(1..=16).prefix("c "),
                    );
                    ui.put(
                        Rect::from_min_size(pos2(x + 130.0, row_y + 2.0), vec2(48.0, ROW - 4.0)),
                        crate::theme::drag_value(&mut rw).range(1..=16).prefix("r "),
                    );
                    if c != g.cols || rw != g.rows {
                        g.cols = c;
                        g.rows = rw;
                        changed = true;
                    }
                    row_y += ROW;
                    ui.painter().text(
                        pos2(x + 12.0, row_y + ROW / 2.0),
                        egui::Align2::LEFT_CENTER,
                        "glow color",
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_SECONDARY,
                    );
                    let mut gc = g.glow;
                    if ui
                        .put(Rect::from_min_size(pos2(x + 130.0, row_y + 2.0), vec2(40.0, ROW - 4.0)), |ui: &mut egui::Ui| {
                            crate::theme::kit::color_edit_button_srgb(ui, &mut gc)
                        })
                        .changed()
                    {
                        g.glow = gc;
                        changed = true;
                    }
                    row_y += ROW;
                    ui.painter().text(
                        pos2(x + 12.0, row_y + ROW / 2.0),
                        egui::Align2::LEFT_CENTER,
                        "cols x rows > 1 = flipbook",
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_MUTED,
                    );
                }
            }
            let area = ui.clip_rect();
            let kit =
                nodekit::interact(ui, ("tex_nodes", self.sel_tex), area, &mut g.layout, &mut self.picks, &wires, &rects, &same, &same);
            for (id, d) in kit.moves {
                if let Some(n) = g.node_mut(id) {
                    n.x += d.x;
                    n.y += d.y;
                }
            }
            changed |= kit.changed;
            let mut gone: Vec<u32> = remove.into_iter().collect();
            if ui.rect_contains_pointer(area) && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
                gone.extend(self.picks.set.iter().copied().filter(|id| *id != OUT_ID));
            }
            for i in gone {
                g.remove(i);
                self.picks.set.remove(&i);
                if sel == Some(i) {
                    sel = None;
                }
                changed = true;
            }
            if let Some((n, p)) = cut {
                if let Some(nn) = g.node_mut(n) {
                    nn.inp[p] = None;
                    changed = true;
                }
            }
            if let Some(f) = start {
                link = Some(Link { from: f });
            }
            if let Some(l) = &link {
                if ui.input(|i| i.pointer.any_released()) {
                    if let Some(p) = ptr {
                        for n in g.nodes.clone() {
                            for port in 0..anim::ndef(n.ty).inputs.len() {
                                if in_pos(g, n.id, port).distance(p) < 12.0 {
                                    connect = Some((n.id, port, l.from));
                                }
                            }
                        }
                    }
                    link = None;
                }
            }
            if let Some((to, port, from)) = connect {
                if !g.would_cycle(from, to) {
                    g.node_mut(to).unwrap().inp[port] = Some(from);
                    changed = true;
                } else {
                    self.status = "That would make a loop".into();
                }
            }
        });
        self.scene = scene;
        self.link = link;
        self.sel_node = sel;
        changed
    }
}

impl Tab for NodesTab {
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        crate::auto_export::picture(cx.shared, self.sel_tex, stem).into_iter().collect()
    }
    fn id(&self) -> &'static str {
        "nodes"
    }
    fn shell_undo(&self) -> bool {
        true
    }
    fn help(&self) -> &'static str {
        "Drag a node header - move it      Del / Backspace - delete the selected node\nDrag orange dot to green dot - connect      Click a green dot - disconnect\nScroll / drag background - pan      Ctrl+scroll - zoom"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        for (kind, payload) in mailbox::take("nodes") {
            if kind != "graph" {
                continue;
            }
            match parse_graph_msg(&payload) {
                Some((id, g)) if cx.shared.texture(id).is_some() => {
                    anim::store_set(id, Some(g));
                    self.sel_tex = Some(id);
                    self.sel_node = None;
                    self.scene = Rect::ZERO;
                    self.status = "Loaded animation from Paint".into();
                }
                _ => self.status = "Could not load the animation sent from Paint".into(),
            }
        }
        if self.sel_tex.is_some_and(|id| cx.shared.texture(id).is_none()) {
            self.sel_tex = None;
        }
        if self.sel_tex.is_none() {
            self.sel_tex = cx.shared.textures.first().map(|t| t.id);
        }
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        if self.playing {
            self.t += dt * self.speed;
            ui.ctx().request_repaint();
        }
        let mut graph = self.graph();
        let mut exp = None;
        let mut preset: Option<&str> = None;
        let mut remove = false;
        let mut add: Option<Ty> = None;
        let mut pick_tex: Option<u32> = None;
        let texs: Vec<(u32, String)> = cx
            .shared
            .textures
            .iter()
            .map(|t| (t.id, format!("{}{}", t.name, if anim::store_get(t.id).is_some() { "   · animated" } else { "" })))
            .collect();
        let cur_name = self.sel_tex.and_then(|id| cx.shared.texture(id).map(|t| t.name.clone()));
        let (has_tex, has_graph) = (self.sel_tex.is_some(), graph.is_some());
        theme::top_bar(
            ui,
            "nodes",
            |ui| {
                ui.label(egui::RichText::new("Animate").color(theme::TEXT_MUTED));
                crate::theme::kit::ComboBox::from_id_salt("nd_tex")
                    .width(180.0)
                    .selected_text(cur_name.as_deref().unwrap_or("- no texture -"))
                    .show_ui(ui, |ui| {
                        for (id, n) in &texs {
                            if crate::theme::kit::selectable_label(ui, self.sel_tex == Some(*id), n).clicked() {
                                pick_tex = Some(*id);
                            }
                        }
                    })
                    .response
                    .on_hover_text("The project texture this animation belongs to");
                ui.add_space(6.0);
                crate::theme::enabled_group(ui, has_tex, "Pick a texture first", |ui| {
                    crate::theme::kit::menu_button(ui, "Presets", |ui| {
                        ui.label(egui::RichText::new("Start from").small().color(theme::TEXT_MUTED));
                        for (k, l) in PRESETS {
                            if crate::theme::btn_any(ui, *l).clicked() {
                                preset = Some(k);
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Replace the graph with a ready-made animation");
                });
                crate::theme::enabled_group(ui, has_graph, "Open or start a graph first", |ui| {
                    crate::theme::kit::menu_button(ui, "+ Add node", |ui| {
                        for ty in ADDABLE {
                            let d = anim::ndef(*ty);
                            if nodekit::add_item(ui, d.label, d.group, Color32::from_rgb(d.color[0], d.color[1], d.color[2])).clicked() {
                                add = Some(*ty);
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text("Add a node to the graph");
                });
            },
            |ui| {
                crate::theme::enabled_group(ui, has_graph, "Open or start a graph first", |ui| {
                    exp = Some(theme::primary_button(ui, "export", "Export", "Sprite sheet, animated image or video, or an engine shader"));
                });
                theme::more_menu(ui, "Animation", |ui| {
                    if crate::theme::btn_if(ui, has_graph, crate::theme::danger("Remove animation"))
                        .on_disabled_hover_text("This texture has no animation")
                        .on_hover_text("The texture becomes static again")
                        .clicked()
                    {
                        remove = true;
                        ui.close();
                    }
                });
            },
        );
        if let Some(id) = pick_tex {
            self.sel_tex = Some(id);
            self.sel_node = None;
            self.scene = Rect::ZERO;
            graph = self.graph();
        }
        if let Some(k) = preset {
            graph = Some(Graph::preset(k));
            self.set_graph(graph.clone());
            self.scene = Rect::ZERO;
            self.sel_node = None;
        }
        if remove {
            graph = None;
            self.set_graph(None);
        }
        if let (Some(ty), Some(g)) = (add, graph.as_mut()) {
            let c = self.scene.center();
            let id = g.add(ty, c.x - NODE_W / 2.0 + (g.next_id as f32 % 5.0) * 14.0, c.y - 40.0);
            self.sel_node = Some(id);
            self.set_graph(Some(g.clone()));
        }
        if let (Some(r), Some(g), Some(id)) = (exp, graph.clone(), self.sel_tex) {
            if graph.is_some() {
                theme::export_window(&r, |ui| {
                    self.export_menu(ui, cx, &g, id);
                });
            }
        }
        let w = ui.available_width();
        egui::Panel::right("nd_right").default_size((w * 0.24).clamp(250.0, 320.0)).size_range(230.0..=400.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        theme::section(ui, "Preview");
                        let src = self.sel_tex.and_then(|id| self.sgpu.get(&self.lab, cx, id));
                        if let Some(s) = &src {
                            let side = ui.available_width();
                            self.pv.show(
                                ui,
                                &self.rs,
                                &self.lab,
                                s,
                                &PrevOpts { reps: 3, t: self.t, guides: false, ..Default::default() },
                                graph.as_ref(),
                                side,
                            );
                        } else {
                            ui::hint(ui, "No texture yet.");
                        }
                        ui.horizontal_wrapped(|ui| {
                            if crate::theme::btn_any(ui, if self.playing { "Pause" } else { "Play" }).clicked() {
                                self.playing = !self.playing;
                            }
                            if crate::theme::btn(ui, "Restart").clicked() {
                                self.t = 0.0;
                            }
                            ui.label(egui::RichText::new("speed").color(theme::TEXT_MUTED));
                            ui.add(theme::drag_value(&mut self.speed).range(0.0..=8.0).speed(0.05).suffix("×"));
                            ui.label(egui::RichText::new(format!("{:.1} s", self.t)).color(theme::TEXT_MUTED));
                        });
                        if let Some(g) = &graph {
                            ui.add_space(4.0);
                            theme::kit::Fold::new("Output values").default_open(false).show(ui, |ui| {
                                let o = g.eval(self.t).as_array();
                                egui::Grid::new("nd_vals").num_columns(2).show(ui, |ui| {
                                    for (i, n) in OUT_PORTS.iter().enumerate() {
                                        ui.weak(*n);
                                        ui.label(format!("{:.3}", o[i]));
                                        ui.end_row();
                                    }
                                });
                            });
                        }
                    });
                })
            },
        );
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::DOCK)).show(ui, |ui| {
            if let Some(g) = &mut graph {
                if !ui.ctx().egui_wants_keyboard_input()
                    && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
                {
                    if let Some(s) = self.sel_node {
                        if s != OUT_ID {
                            g.remove(s);
                            self.sel_node = None;
                            self.set_graph(Some(g.clone()));
                        }
                    }
                }
            }
            match graph.as_mut() {
                Some(g) => {
                    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .add(crate::theme::kit::Button::new("Fit view").min_size(vec2(0.0, 24.0)))
                                .on_hover_text("Show the whole graph")
                                .clicked()
                            {
                                self.scene = Rect::ZERO;
                            }
                            crate::forge_ui::callout(
                                ui,
                                crate::forge_ui::Tone::Teal,
                                "drag a header to move · Del removes · drag the background to pan · Ctrl+scroll zooms",
                            );
                        })
                    });
                    let mut g2 = g.clone();
                    let hint = ui.max_rect();
                    if self.editor(ui, &mut g2) {
                        self.set_graph(Some(g2));
                    }
                    ui.painter().text(
                        hint.left_bottom() + vec2(8.0, -6.0),
                        egui::Align2::LEFT_BOTTOM,
                        nodekit::HINT,
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        theme::TEXT_MUTED,
                    );
                }
                None => {
                    let r = ui.max_rect();
                    if self.sel_tex.is_some() {
                        match theme::empty_state(
                            ui,
                            r,
                            "Animate this texture",
                            "Start from a preset or an empty graph.",
                            &["Scroll", "Water", "Empty graph"],
                        ) {
                            Some(i) => {
                                let k = ["scroll", "water", "empty"][i];
                                let g = Graph::preset(k);
                                self.set_graph(Some(g));
                                self.scene = Rect::ZERO;
                            }
                            None => {}
                        }
                    } else {
                        match theme::empty_state(
                            ui,
                            r,
                            "No texture to animate",
                            "Make a texture first, then animate it here.",
                            &["Generate one", "Draw a pattern", "Paint one"],
                        ) {
                            Some(0) => crate::modules::request_tab("generate"),
                            Some(1) => crate::modules::request_tab("patterns"),
                            Some(2) => crate::modules::request_tab("paint"),
                            _ => {}
                        }
                    }
                }
            }
        });
        crate::modules::flush_status(&mut self.status);
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        serde_json::to_vec_pretty(&Saved { graphs: anim::store_all(), selected: self.sel_tex, flip: Some(self.flip.clone()) })
            .map(|b| vec![("graphs.json".to_string(), b)])
            .unwrap_or_default()
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        if let Some(s) = e.get("graphs.json").and_then(|b| crate::project::parse::<Saved>(b)) {
            anim::store_replace(s.graphs);
            self.sel_tex = s.selected;
            if let Some(f) = s.flip {
                self.flip = f;
            }
            self.scene = Rect::ZERO;
        }
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        let n = 256u32;
        let mut px = vec![255u8; (n * n * 4) as usize];
        for y in 0..n {
            for x in 0..n {
                let i = ((y * n + x) * 4) as usize;
                let c = if ((x / 32) + (y / 32)) % 2 == 0 { [220, 190, 120] } else { [60, 80, 120] };
                px[i..i + 3].copy_from_slice(&c);
            }
        }
        let id = cx.shared.add_texture("checker_demo", n, n, px);
        self.sel_tex = Some(id);
        let mut g = Graph::preset("water");
        let low: f32 = g.nodes.iter().map(|n| n.y).fold(0.0, f32::max) + 220.0;
        let t = g.add(Ty::Time, 40.0, low);
        let m = g.add(Ty::Math, 250.0, low + 20.0);
        {
            let nn = g.node_mut(m).unwrap();
            nn.sel = 2;
            nn.p[1] = 0.1;
            nn.inp[0] = Some(t);
        }
        g.set_out(3, m);
        let w = g.add(Ty::Wave, 210.0, low + 220.0);
        {
            let nn = g.node_mut(w).unwrap();
            nn.p[0] = 0.5;
            nn.p[1] = 0.5;
            nn.p[3] = 0.5;
        }
        g.set_out(5, w);
        println!("graph compile ok: {}", g.compile().is_some());
        anim::store_set(id, Some(g.clone()));
        let s = crate::texgen::LabTex::from_rgba(&self.gpu, n, n, &cx.shared.texture(id).unwrap().rgba);
        let t0 = std::time::Instant::now();
        let sh = self.lab.bake_flipbook(&s, &g, 4, 4, 256, 2.0);
        let px = sh.read(&self.gpu);
        println!("flipbook {}x{} baked+read {:.1} ms", sh.w, sh.h, t0.elapsed().as_secs_f32() * 1000.0);
        cx.shared.add_texture("checker_demo_flipbook", sh.w, sh.h, px);
        self.t = 0.9;
        self.playing = false;
        self.scene = Rect::ZERO;
    }
}
#[cfg(test)]
#[path = "../../../../tests/unit/modules/texture/tabs/nodes/tests.rs"]
mod tests;
