use super::*;
use eframe::egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

const TYPE_NAMES: [&str; 10] =
    ["Vertex", "Fragment", "Light", "Start", "Process", "Collide", "Start (custom)", "Process (custom)", "Sky", "Fog"];
const MODE_NAMES: [&str; 5] = ["3D material", "2D item", "Particles", "Sky", "Fog"];
const PORT_COLORS: [(u8, u8, u8); 9] = [
    (170, 170, 170),
    (90, 200, 170),
    (90, 170, 200),
    (210, 150, 230),
    (240, 200, 90),
    (230, 120, 90),
    (120, 200, 90),
    (230, 110, 160),
    (235, 235, 235),
];
const INPUT_NAMES: [&str; 22] = [
    "vertex",
    "normal",
    "tangent",
    "binormal",
    "uv",
    "uv2",
    "color",
    "alpha",
    "time",
    "screen_uv",
    "fragcoord",
    "view",
    "point_coord",
    "model_matrix",
    "view_matrix",
    "camera_position_world",
    "node_position_world",
    "front_facing",
    "light",
    "light_color",
    "attenuation",
    "texture",
];
const NODE_WIDTH: f32 = 170.0;
const ROW: f32 = 17.0;
const HEAD: f32 = 22.0;

#[derive(Default)]
pub struct VsEd {
    pub open: bool,
    pub graph: Value,
    pub kind: i64,
    pub classes: Vec<String>,
    pub selected: Option<i64>,
    pub pan: Vec2,
    pub dragging: Option<(i64, Vec2)>,
    pub picks: std::collections::BTreeSet<i64>,
    pub marquee: Option<Pos2>,
    pub wire: Option<(i64, i64, i64)>,
    pub add_at: Pos2,
    pub search: String,
    pub show_code: bool,
    pub preview_wanted: bool,
}

#[derive(Default)]
pub struct ShaderPreview {
    pub file: String,
    pub texture: Option<(std::time::SystemTime, egui::TextureHandle)>,
    pub asked_hash: u64,
    pub asked_at: Option<Instant>,
    pub code_open: bool,
}

fn port_color(kind: i64) -> Color32 {
    let (r, g, b) = PORT_COLORS[(kind.max(0) as usize).min(PORT_COLORS.len() - 1)];
    Color32::from_rgb(r, g, b)
}

pub(super) fn short_class(class: &str) -> String {
    class.trim_start_matches("VisualShaderNode").to_string()
}

pub(super) fn is_visual_shader(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "tres" || e == "res")
        && std::fs::read_to_string(path).is_ok_and(|text| text.lines().next().is_some_and(|line| line.contains("type=\"VisualShader\"")))
}

fn node_size(node: &Value) -> Vec2 {
    if node["frame"].is_object() {
        return vec2(node["frame"]["w"].as_f64().unwrap_or(300.0) as f32, node["frame"]["h"].as_f64().unwrap_or(200.0) as f32);
    }
    let rows: usize = node["inputs"].as_array().map_or(0, |a| a.len()) + node["outputs"].as_array().map_or(0, |a| a.len());
    vec2(NODE_WIDTH, HEAD + rows.max(1) as f32 * ROW + 6.0)
}

fn port_at(origin: Pos2, node: &Value, output: bool, port: usize) -> Pos2 {
    let outputs: usize = node["outputs"].as_array().map_or(0, |a| a.len());
    let row: usize = if output { port } else { outputs + port };
    pos2(if output { origin.x + NODE_WIDTH } else { origin.x }, origin.y + HEAD + row as f32 * ROW + ROW * 0.5)
}

fn wire_points(from: Pos2, to: Pos2) -> Vec<Pos2> {
    let reach: f32 = ((to.x - from.x).abs() * 0.5).max(30.0);
    let (a, b): (Pos2, Pos2) = (from + vec2(reach, 0.0), to - vec2(reach, 0.0));
    (0..=20)
        .map(|step| {
            let t: f32 = step as f32 / 20.0;
            let u: f32 = 1.0 - t;
            pos2(
                u * u * u * from.x + 3.0 * u * u * t * a.x + 3.0 * u * t * t * b.x + t * t * t * to.x,
                u * u * u * from.y + 3.0 * u * u * t * a.y + 3.0 * u * t * t * b.y + t * t * t * to.y,
            )
        })
        .collect()
}

impl Engine {
    pub(super) fn open_visual_shader(&mut self, res: String) {
        if self.xf.x.vs.classes.is_empty() {
            self.call("vs_classes", Value::Null, Rk::VsClasses);
        }
        self.xf.x.vs.pan = vec2(40.0, 40.0);
        self.xf.x.vs.selected = None;
        self.call("vs_open", json!([res]), Rk::Vs);
    }

    pub(super) fn new_visual_shader(&mut self, folder: &Path) {
        let Some(project) = self.project() else { return };
        let target: PathBuf = (1..500)
            .map(|n| folder.join(if n == 1 { "new_visual_shader.tres".to_string() } else { format!("new_visual_shader{n}.tres") }))
            .find(|path| !path.exists())
            .unwrap_or_else(|| folder.join("new_visual_shader_more.tres"));
        self.open_visual_shader(res_path(&project, &target));
    }

    pub(super) fn new_text_shader(&mut self, folder: &Path) -> Option<PathBuf> {
        let target: PathBuf = (1..500)
            .map(|n| folder.join(if n == 1 { "new_shader.gdshader".to_string() } else { format!("new_shader{n}.gdshader") }))
            .find(|path| !path.exists())?;
        let text: &str = "shader_type spatial;\n\nuniform vec4 tint : source_color = vec4(0.9, 0.5, 0.25, 1.0);\n\nvoid fragment() {\n\tALBEDO = tint.rgb;\n}\n";
        if let Err(error) = crate::util::files::save_file(&target, text) {
            notify(Level::Error, format!("Could not make the shader: {error}"));
            return None;
        }
        super::scripts::ensure_uid(&target);
        self.record_created(&[target.clone()]);
        self.scan_files();
        Some(target)
    }

    pub(super) fn take_graph(&mut self, reply: Value) {
        if reply["ok"] != Value::Bool(true) {
            notify(Level::Error, reply["err"].as_str().unwrap_or("The shader graph could not change").to_string());
            return;
        }
        self.xf.x.vs.kind = reply["type"].as_i64().unwrap_or(1);
        if !self.xf.x.vs.open {
            self.xf.x.vs.open = true;
            self.scan_files();
        }
        self.xf.x.vs.graph = reply;
        self.xf.x.vs.preview_wanted = true;
    }

    fn graph_edit(&mut self, action: &str, extra: Vec<Value>) {
        let mut args: Vec<Value> = vec![json!(action), json!(self.xf.x.vs.kind)];
        args.extend(extra);
        self.call("vs_edit", Value::Array(args), Rk::Vs);
    }

    pub(super) fn shader_preview_picture(&mut self, ui: &mut egui::Ui, side: f32) {
        let Some(project) = self.project() else { return };
        let file: PathBuf = project.join(self.xf.x.preview.file.trim_start_matches("res://"));
        if !self.xf.x.preview.file.is_empty() {
            let changed: std::time::SystemTime = super::libx::modified(&file);
            if self.xf.x.preview.texture.as_ref().is_none_or(|(at, _)| *at != changed) {
                if let Ok(picture) = crate::imgfmt::open(&file) {
                    let rgba = picture.to_rgba8();
                    let handle = crate::ui::texture::upload(
                        &ui.ctx(),
                        "shader_preview",
                        [rgba.width() as usize, rgba.height() as usize],
                        rgba.as_raw(),
                        egui::TextureOptions::LINEAR,
                    );
                    self.xf.x.preview.texture = Some((changed, handle));
                }
            }
        }
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        ui.painter().rect_filled(rect, 4.0, theme::BACKGROUND);
        match &self.xf.x.preview.texture {
            Some((_, handle)) => {
                ui.painter().image(handle.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            }
            None => {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Drawing…",
                    FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT_MUTED,
                );
            }
        }
        ui.ctx().request_repaint_after(Duration::from_millis(300));
    }

    pub(super) fn ask_preview(&mut self, code: &str, force: bool) {
        let hash: u64 = ide_ui::hash_of(code);
        let waited: bool = self.xf.x.preview.asked_at.is_none_or(|at| at.elapsed() > Duration::from_millis(450));
        if waited && (force || hash != self.xf.x.preview.asked_hash) {
            self.xf.x.preview.asked_hash = hash;
            self.xf.x.preview.asked_at = Some(Instant::now());
            self.call("shader_preview", json!([code]), Rk::ShaderPreview);
        }
    }

    pub(super) fn shader_side_panel(&mut self, ui: &mut egui::Ui, code: &str, height: f32) {
        egui::Frame::NONE.fill(theme::FIELD).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            ui.set_width(232.0);
            ui.set_height(height);
            ui.vertical(|ui| {
                theme::section(ui, "Preview");
                let stale: bool = self.xf.x.preview.asked_at.is_none_or(|at| at.elapsed() > Duration::from_secs(2));
                self.ask_preview(code, stale);
                self.shader_preview_picture(ui, 220.0);
                let errors: Vec<String> =
                    self.visible_log().into_iter().rev().filter(|line| line.contains("SHADER ERROR")).take(3).collect();
                for line in errors {
                    ui.add(egui::Label::new(RichText::new(line).size(crate::theme::text::SMALL).color(crate::theme::DANGER)).wrap());
                }
            });
        });
    }

    pub(super) fn visual_shader_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.vs.open {
            return;
        }
        let graph: Value = self.xf.x.vs.graph.clone();
        let title: String = format!("Visual shader: {}", graph["path"].as_str().unwrap_or("").trim_start_matches("res://"));
        let mut open: bool = true;
        let mut edits: Vec<(&'static str, Vec<Value>)> = vec![];
        egui::Window::new(title).id(egui::Id::unique("visual_shader_window")).open(&mut open).default_size(vec2(980.0, 620.0)).show(
            ctx,
            |ui| {
                theme::dialog_look(ui);
                let mode: usize = graph["mode"].as_u64().unwrap_or(0) as usize;
                ui.horizontal_wrapped(|ui| {
                    crate::theme::kit::ComboBox::from_id_salt("vs_mode").selected_text(MODE_NAMES.get(mode).copied().unwrap_or("Shader")).show_ui(
                        ui,
                        |ui| {
                            for (index, name) in MODE_NAMES.iter().enumerate() {
                                if crate::theme::kit::selectable_label(ui, mode == index, *name).clicked() && mode != index {
                                    edits.push(("mode", vec![json!(index)]));
                                }
                            }
                        },
                    );
                    ui.separator();
                    for kind in graph["types"].as_array().into_iter().flatten().filter_map(|v| v.as_i64()) {
                        if crate::theme::kit::selectable_label(ui, self.xf.x.vs.kind == kind, TYPE_NAMES.get(kind as usize).copied().unwrap_or("Part"))
                            .clicked()
                        {
                            self.xf.x.vs.kind = kind;
                            self.xf.x.vs.selected = None;
                            edits.push(("show", vec![]));
                        }
                    }
                    ui.separator();
                    if crate::theme::btn_if(ui, graph["can_undo"].as_bool() == Some(true), "Undo")
                        .on_disabled_hover_text("Nothing to undo yet")
                        .clicked()
                    {
                        edits.push(("undo", vec![]));
                    }
                    if crate::theme::btn(ui, "Save").clicked() {
                        edits.push(("save", vec![]));
                        notify(Level::Success, "Shader saved");
                    }
                    crate::theme::kit::checkbox(ui, &mut self.xf.x.vs.show_code, "Show the code");
                    ui.label(
                        RichText::new(
                            "Right-click the board to add a node. Drag from socket to socket. Right-click a wire's input to cut it. Shift+drag selects several, Ctrl+click adds one, double-click a wire adds a bend point.",
                        )
                        .size(crate::theme::text::SMALL)
                        .color(theme::TEXT_MUTED),
                    );
                });
                let height: f32 = (ui.available_height() - 4.0).max(260.0);
                ui.horizontal_top(|ui| {
                    let side: f32 = 250.0;
                    let board_width: f32 = (ui.available_width() - side - 8.0).max(200.0);
                    if self.xf.x.vs.show_code {
                        egui::ScrollArea::both()
                            .id_salt("vs_code")
                            .max_width(board_width)
                            .max_height(height)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(graph["code"].as_str().unwrap_or("")).monospace().size(crate::theme::text::BODY)).extend(),
                                );
                            });
                    } else {
                        self.shader_board(ui, &graph, vec2(board_width, height), &mut edits);
                    }
                    ui.vertical(|ui| {
                        ui.set_width(side);
                        ui.set_height(height);
                        self.shader_preview_picture(ui, 200.0);
                        egui::ScrollArea::vertical()
                            .id_salt("vs_side")
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.shader_node_form(ui, &graph, &mut edits));
                    });
                });
            },
        );
        if self.xf.x.vs.preview_wanted && self.xf.x.preview.asked_at.is_none_or(|at| at.elapsed() > Duration::from_millis(450)) {
            self.xf.x.vs.preview_wanted = false;
            self.xf.x.preview.asked_at = Some(Instant::now());
            self.call("shader_preview", json!([""]), Rk::ShaderPreview);
        }
        for (action, extra) in edits {
            self.graph_edit(action, extra);
        }
        if !open {
            self.xf.x.vs.open = false;
            self.graph_edit("save", vec![]);
        }
    }

    fn shader_board(&mut self, ui: &mut egui::Ui, graph: &Value, size: Vec2, edits: &mut Vec<(&'static str, Vec<Value>)>) {
        let (board, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter: egui::Painter = ui.painter().with_clip_rect(board);
        painter.rect_filled(board, 4.0, theme::BACKGROUND);
        let pan: Vec2 = self.xf.x.vs.pan;
        let nodes: Vec<Value> = graph["nodes"].as_array().cloned().unwrap_or_default();
        let find = |id: i64| nodes.iter().find(|node| node["id"].as_i64() == Some(id));
        let spot = |node: &Value| vec2(node["x"].as_f64().unwrap_or(0.0) as f32, node["y"].as_f64().unwrap_or(0.0) as f32);
        let picks = self.xf.x.vs.picks.clone();
        let place = |node: &Value, dragging: &Option<(i64, Vec2)>| -> Pos2 {
            let id: i64 = node["id"].as_i64().unwrap_or(0);
            let base: Vec2 = match dragging {
                Some((moving, at)) if *moving == id => *at,
                Some((moving, at)) if picks.contains(&id) && picks.contains(moving) => {
                    spot(node) + find(*moving).map_or(Vec2::ZERO, |m| *at - spot(m))
                }
                _ => spot(node),
            };
            board.min + pan + base
        };
        for frame in nodes.iter().filter(|n| n["frame"].is_object()) {
            let rect = Rect::from_min_size(place(frame, &self.xf.x.vs.dragging), node_size(frame));
            let tint = frame["frame"]["tint"]
                .as_str()
                .and_then(super::special_cards::parse_color)
                .map(|c| Color32::from_rgba_unmultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 50))
                .unwrap_or(crate::theme::a(crate::theme::TEXT, 14));
            painter.rect_filled(rect, 8.0, tint);
            painter.rect_stroke(rect, 8.0, Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 40)), egui::StrokeKind::Inside);
            painter.text(
                rect.min + vec2(10.0, 8.0),
                egui::Align2::LEFT_TOP,
                frame["frame"]["title"].as_str().unwrap_or("Group"),
                egui::FontId::proportional(crate::theme::text::BODY),
                theme::TEXT_SECONDARY,
            );
        }
        for link in graph["links"].as_array().into_iter().flatten() {
            let value = |key: &str| link[key].as_i64().unwrap_or(0);
            let (Some(from), Some(to)) = (find(value("from_node")), find(value("to_node"))) else { continue };
            let a: Pos2 = port_at(place(from, &self.xf.x.vs.dragging), from, true, value("from_port") as usize);
            let b: Pos2 = port_at(place(to, &self.xf.x.vs.dragging), to, false, value("to_port") as usize);
            let kind: i64 = from["outputs"][value("from_port") as usize]["type"].as_i64().unwrap_or(0);
            painter.add(egui::Shape::line(wire_points(a, b), Stroke::new(2.0, port_color(kind))));
        }
        let pointer: Option<Pos2> = ui.input(|i| i.pointer.latest_pos());
        let mut dropped_on: Option<(i64, i64, bool)> = None;
        let mut over_node: bool = false;
        for node in &nodes {
            let id: i64 = node["id"].as_i64().unwrap_or(0);
            let origin: Pos2 = place(node, &self.xf.x.vs.dragging);
            let rect: Rect = Rect::from_min_size(origin, node_size(node));
            if !board.intersects(rect) {
                continue;
            }
            let body = ui.interact(rect.intersect(board), response.id.with(("vs_node", id)), Sense::click_and_drag());
            over_node |= body.hovered();
            if body.clicked() || body.drag_started() {
                self.xf.x.vs.selected = Some(id);
                let picks = &mut self.xf.x.vs.picks;
                if ui.input(|i| i.modifiers.command) {
                    if !picks.remove(&id) {
                        picks.insert(id);
                    }
                } else if !picks.contains(&id) {
                    *picks = std::collections::BTreeSet::from([id]);
                }
            }
            if body.drag_started() {
                self.xf.x.vs.dragging = Some((id, origin - board.min - pan));
            }
            if body.dragged() {
                if let Some((moving, at)) = self.xf.x.vs.dragging.as_mut() {
                    if *moving == id {
                        *at += body.drag_delta();
                    }
                }
            }
            if body.drag_stopped() {
                if let Some((moving, at)) = self.xf.x.vs.dragging {
                    edits.push(("move", vec![json!(moving), json!(at.x), json!(at.y)]));
                    if self.xf.x.vs.picks.contains(&moving) {
                        let d = find(moving).map_or(Vec2::ZERO, |m| at - spot(m));
                        for other in self.xf.x.vs.picks.iter().filter(|o| **o != moving) {
                            if let Some(n) = find(*other) {
                                let to = spot(n) + d;
                                edits.push(("move", vec![json!(other), json!(to.x), json!(to.y)]));
                            }
                        }
                    }
                }
            }
            body.context_menu(|ui| {
                if id > 1
                    && crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete this node").color(crate::theme::DANGER)).clicked()
                {
                    edits.push(("remove", vec![json!(id)]));
                    ui.close();
                }
            });
            let chosen: bool = self.xf.x.vs.selected == Some(id) || self.xf.x.vs.picks.contains(&id);
            painter.rect_filled(rect, 5.0, theme::DOCK);
            painter.rect_stroke(
                rect,
                5.0,
                Stroke::new(if chosen { 1.8 } else { 1.0 }, if chosen { theme::ACCENT } else { theme::SEPARATOR }),
                StrokeKind::Inside,
            );
            painter.rect_filled(Rect::from_min_size(origin, vec2(NODE_WIDTH, HEAD)), 5.0, theme::CONTROL);
            theme::text_fit(
                &painter,
                origin + vec2(8.0, HEAD * 0.5),
                Align2::LEFT_CENTER,
                node["caption"].as_str().unwrap_or(""),
                FontId::proportional(crate::theme::text::BODY),
                theme::TEXT,
                NODE_WIDTH - 16.0,
                true,
            );
            for output in [true, false] {
                let list: Vec<Value> = node[if output { "outputs" } else { "inputs" }].as_array().cloned().unwrap_or_default();
                for (number, port) in list.iter().enumerate() {
                    let at: Pos2 = port_at(origin, node, output, number);
                    let name: String =
                        port["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(if output { "out" } else { "in" }).to_string();
                    let (anchor, shift): (Align2, f32) = if output { (Align2::RIGHT_CENTER, -9.0) } else { (Align2::LEFT_CENTER, 9.0) };
                    theme::text_fit(
                        &painter,
                        at + vec2(shift, 0.0),
                        anchor,
                        &name,
                        FontId::proportional(crate::theme::text::SMALL),
                        theme::TEXT_SECONDARY,
                        NODE_WIDTH - 22.0,
                        false,
                    );
                    painter.circle_filled(at, 4.5, port_color(port["type"].as_i64().unwrap_or(0)));
                    let spot = ui.interact(
                        Rect::from_center_size(at, vec2(14.0, 14.0)),
                        response.id.with(("vs_port", id, number, output)),
                        Sense::click_and_drag(),
                    );
                    over_node |= spot.hovered();
                    if spot.drag_started() {
                        self.xf.x.vs.wire = Some((id, number as i64, output as i64));
                    }
                    if spot.secondary_clicked() && !output {
                        for link in graph["links"].as_array().into_iter().flatten() {
                            if link["to_node"].as_i64() == Some(id) && link["to_port"].as_i64() == Some(number as i64) {
                                edits.push((
                                    "disconnect",
                                    vec![
                                        link["from_node"].clone(),
                                        link["from_port"].clone(),
                                        link["to_node"].clone(),
                                        link["to_port"].clone(),
                                    ],
                                ));
                            }
                        }
                    }
                    if pointer.is_some_and(|p| p.distance(at) < 9.0) {
                        dropped_on = Some((id, number as i64, output));
                    }
                }
            }
        }
        if let Some((node, port, output)) = self.xf.x.vs.wire {
            if let (Some(found), Some(to)) = (find(node), pointer) {
                let start: Pos2 = port_at(place(found, &None), found, output == 1, port as usize);
                let (a, b) = if output == 1 { (start, to) } else { (to, start) };
                painter.add(egui::Shape::line(wire_points(a, b), Stroke::new(1.5, theme::ACCENT)));
            }
            if ui.input(|i| i.pointer.any_released()) {
                if let Some((other, other_port, other_output)) = dropped_on {
                    if other_output != (output == 1) && other != node {
                        let (from, from_port, to, to_port) =
                            if output == 1 { (node, port, other, other_port) } else { (other, other_port, node, port) };
                        edits.push(("connect", vec![json!(from), json!(from_port), json!(to), json!(to_port)]));
                    }
                }
                self.xf.x.vs.wire = None;
            }
        }
        if ui.input(|i| i.pointer.any_released()) && self.xf.x.vs.dragging.is_some() && !ui.input(|i| i.pointer.any_down()) {
            let held: bool = edits.iter().any(|edit| edit.0 == "move");
            if held {
                self.xf.x.vs.dragging = None;
            }
        }
        let shift = ui.input(|i| i.modifiers.shift);
        if response.drag_started() && shift && !over_node {
            self.xf.x.vs.marquee = response.interact_pointer_pos();
        }
        if let (Some(from), Some(p)) = (self.xf.x.vs.marquee, pointer) {
            let r = Rect::from_two_pos(from, p);
            painter.rect(r, 2.0, crate::theme::a(crate::theme::ACCENT, 24), Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
            if !ui.input(|i| i.pointer.primary_down()) {
                if !ui.input(|i| i.modifiers.command) {
                    self.xf.x.vs.picks.clear();
                }
                for node in &nodes {
                    if r.intersects(Rect::from_min_size(place(node, &None), node_size(node))) {
                        self.xf.x.vs.picks.insert(node["id"].as_i64().unwrap_or(0));
                    }
                }
                self.xf.x.vs.marquee = None;
            }
        }
        if response.dragged() && !over_node && self.xf.x.vs.wire.is_none() && self.xf.x.vs.marquee.is_none() && !shift {
            self.xf.x.vs.pan += response.drag_delta();
        }
        if response.double_clicked()
            && !over_node
            && let Some(p) = response.interact_pointer_pos()
        {
            let mut best: Option<(f32, [i64; 4])> = None;
            for link in graph["links"].as_array().into_iter().flatten() {
                let value = |key: &str| link[key].as_i64().unwrap_or(0);
                let (Some(from), Some(to)) = (find(value("from_node")), find(value("to_node"))) else { continue };
                let a = port_at(place(from, &None), from, true, value("from_port") as usize);
                let b = port_at(place(to, &None), to, false, value("to_port") as usize);
                let pts = wire_points(a, b);
                let d = pts
                    .windows(2)
                    .map(|s| {
                        let ab = s[1] - s[0];
                        let t = if ab.length_sq() < 1e-6 { 0.0 } else { ((p - s[0]).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) };
                        p.distance(s[0] + ab * t)
                    })
                    .fold(f32::MAX, f32::min);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, [value("from_node"), value("from_port"), value("to_node"), value("to_port")]));
                }
            }
            if let Some((_, [f, fp, t, tp])) = best.filter(|b| b.0 < 10.0) {
                let w = p - board.min - pan;
                edits.push(("reroute", vec![json!(f), json!(fp), json!(t), json!(tp), json!(w.x - 20.0), json!(w.y - 10.0)]));
            }
        }
        if response.hovered() && !over_node {
            let scroll: Vec2 = ui.input(|i| i.smooth_scroll_delta);
            self.xf.x.vs.pan += scroll;
        }
        if response.secondary_clicked() {
            if let Some(at) = response.interact_pointer_pos() {
                self.xf.x.vs.add_at = pos2(at.x - board.min.x - pan.x, at.y - board.min.y - pan.y);
            }
        }
        if response.hovered() && ui.input(|i| i.key_pressed(egui::Key::Delete)) && ui.memory(|m| m.focused().is_none()) {
            let mut gone: std::collections::BTreeSet<i64> = std::mem::take(&mut self.xf.x.vs.picks);
            gone.extend(self.xf.x.vs.selected.take());
            for id in gone.into_iter().filter(|id| *id > 1) {
                edits.push(("remove", vec![json!(id)]));
            }
        }
        let at: Pos2 = self.xf.x.vs.add_at;
        response.context_menu(|ui| {
            ui.set_min_width(240.0);
            let search = ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.xf.x.vs.search)
                    .hint_text("Search nodes: add, texture, input…")
                    .desired_width(f32::INFINITY),
            );
            theme::autofocus(&search);
            if crate::theme::btn(ui, "Group (a titled box around nodes)").clicked() {
                edits.push(("frame_add", vec![json!("Group"), json!(at.x), json!(at.y), json!(320.0), json!(220.0)]));
                ui.close();
            }
            ui.separator();
            let wanted: String = self.xf.x.vs.search.to_lowercase();
            egui::ScrollArea::vertical().max_height(300.0).min_scrolled_height(240.0).show(ui, |ui| {
                for class in self.xf.x.vs.classes.iter().filter(|class| short_class(class).to_lowercase().contains(&wanted)) {
                    if crate::theme::btn_any(ui, short_class(class)).clicked() {
                        edits.push(("add", vec![json!(class), json!(at.x), json!(at.y)]));
                        ui.close();
                    }
                }
            });
        });
    }

    fn shader_node_form(&mut self, ui: &mut egui::Ui, graph: &Value, edits: &mut Vec<(&'static str, Vec<Value>)>) {
        let Some(chosen) = self.xf.x.vs.selected else {
            ui.label(RichText::new("Click a node to change its values.").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            return;
        };
        let Some(node) = graph["nodes"].as_array().into_iter().flatten().find(|node| node["id"].as_i64() == Some(chosen)) else { return };
        theme::section(ui, node["caption"].as_str().unwrap_or("Node"));
        if node["frame"].is_object() {
            let id = egui::Id::unique(("vs_frame_edit", chosen));
            let mut data: (String, f32, f32, String) = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| {
                (
                    node["frame"]["title"].as_str().unwrap_or("").to_string(),
                    node["frame"]["w"].as_f64().unwrap_or(300.0) as f32,
                    node["frame"]["h"].as_f64().unwrap_or(200.0) as f32,
                    node["frame"]["tint"].as_str().unwrap_or("").to_string(),
                )
            });
            ui.add(crate::theme::kit::TextEdit::singleline(&mut data.0).hint_text("group title"));
            ui.horizontal(|ui| {
                ui.add(crate::theme::kit::DragValue::new(&mut data.1).range(80.0..=4000.0).prefix("w "));
                ui.add(crate::theme::kit::DragValue::new(&mut data.2).range(60.0..=4000.0).prefix("h "));
            });
            ui.add(crate::theme::kit::TextEdit::singleline(&mut data.3).hint_text("tint, such as #3a5a8a"));
            if crate::theme::btn(ui, "Apply to the frame").clicked() {
                edits.push(("frame_set", vec![json!(chosen), json!(data.0), json!(data.1), json!(data.2), json!(data.3)]));
                ui.data_mut(|d| d.remove::<(String, f32, f32, String)>(id));
            } else {
                ui.data_mut(|d| d.insert_temp(id, data));
            }
            return;
        }
        let frames: Vec<(i64, String)> = graph["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["frame"].is_object())
            .map(|n| (n["id"].as_i64().unwrap_or(0), n["frame"]["title"].as_str().unwrap_or("Group").to_string()))
            .collect();
        if !frames.is_empty() {
            let current = node["in_frame"].as_i64().unwrap_or(-1);
            let shown = frames.iter().find(|f| f.0 == current).map(|f| f.1.clone()).unwrap_or_else(|| "no group".into());
            crate::theme::kit::ComboBox::from_id_salt(("vs_in_frame", chosen)).selected_text(format!("Group: {shown}")).show_ui(ui, |ui| {
                if crate::theme::kit::selectable_label(ui, current < 0, "No group").clicked() {
                    edits.push(("detach", vec![json!(chosen)]));
                }
                for (fid, title) in &frames {
                    if crate::theme::kit::selectable_label(ui, current == *fid, title).clicked() {
                        edits.push(("attach", vec![json!(chosen), json!(fid)]));
                    }
                }
            });
        }
        let field = |ui: &mut egui::Ui, key: String, label: String, current: &str| -> Option<String> {
            ui.label(RichText::new(label).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
            let id: egui::Id = egui::Id::unique(("vs_field", chosen, key));
            let mut buffer: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.to_string());
            let shown = ui.add(crate::theme::kit::TextEdit::singleline(&mut buffer).id(id).desired_width(f32::INFINITY));
            if !shown.has_focus() && !shown.lost_focus() {
                buffer = current.to_string();
            }
            ui.data_mut(|d| d.insert_temp(id, buffer.clone()));
            (shown.lost_focus() && buffer != current).then_some(buffer)
        };
        for prop in node["props"].as_array().into_iter().flatten() {
            let name: String = prop["n"].as_str().unwrap_or("").to_string();
            let current: String = prop["s"].as_str().unwrap_or("").to_string();
            let hint: String = prop["hs"].as_str().unwrap_or("").to_string();
            let label: String = name.replace('_', " ");
            if prop["t"].as_i64() == Some(2) && prop["h"].as_i64() == Some(2) && !hint.is_empty() {
                let options: Vec<&str> = hint.split(',').map(|part| part.split(':').next().unwrap_or(part)).collect();
                let now: usize = current.parse().unwrap_or(0);
                ui.label(RichText::new(label).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                crate::theme::kit::ComboBox::from_id_salt(("vs_enum", chosen, &name))
                    .selected_text(options.get(now).copied().unwrap_or("?"))
                    .show_ui(ui, |ui| {
                        for (index, option) in options.iter().enumerate() {
                            if crate::theme::kit::selectable_label(ui, index == now, *option).clicked() {
                                edits.push(("prop", vec![json!(chosen), json!(name), json!(index.to_string())]));
                            }
                        }
                    });
            } else if name == "input_name" {
                ui.label(RichText::new(label).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                crate::theme::kit::ComboBox::from_id_salt(("vs_input", chosen)).selected_text(current.clone()).show_ui(ui, |ui| {
                    for option in INPUT_NAMES {
                        if crate::theme::kit::selectable_label(ui, option == current, option).clicked() {
                            edits.push(("prop", vec![json!(chosen), json!(name), json!(option)]));
                        }
                    }
                });
            } else if let Some(changed) = field(ui, name.clone(), label, &current) {
                edits.push(("prop", vec![json!(chosen), json!(name), json!(changed)]));
            }
        }
        let wired: Vec<i64> = graph["links"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|link| link["to_node"].as_i64() == Some(chosen))
            .filter_map(|link| link["to_port"].as_i64())
            .collect();
        for (number, port) in node["inputs"].as_array().into_iter().flatten().enumerate() {
            let current: String = port["value"].as_str().unwrap_or("").to_string();
            if current.is_empty() || wired.contains(&(number as i64)) {
                continue;
            }
            let label: String = format!("{} (when nothing is wired in)", port["name"].as_str().unwrap_or("in"));
            if let Some(changed) = field(ui, format!("port{number}"), label, &current) {
                edits.push(("default", vec![json!(chosen), json!(number), json!(changed)]));
            }
        }
    }
}
