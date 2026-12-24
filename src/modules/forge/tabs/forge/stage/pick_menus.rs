//! What the menus of the tools for the selected node hold (pick_tools.rs has the tools).
use super::kinds::is_a;
use super::pick_tools::Tool;
use super::*;
use crate::theme::kit;
use crate::ui::menu;
use eframe::egui::{Rect, RichText, Stroke, StrokeKind, pos2, vec2};

/// The nine places in a parent, then the seven that stretch, by the engine's number for them.
const ANCHOR_SPOTS: [[(i64, &str); 3]; 3] = [
    [(0, "Top left"), (5, "Top centre"), (1, "Top right")],
    [(4, "Middle left"), (8, "Centre"), (6, "Middle right")],
    [(2, "Bottom left"), (7, "Bottom centre"), (3, "Bottom right")],
];
const ANCHOR_WIDE: [(i64, &str); 7] = [
    (9, "Stretch down the left"),
    (10, "Stretch along the top"),
    (11, "Stretch down the right"),
    (12, "Stretch along the bottom"),
    (13, "Stretch across the middle"),
    (14, "Stretch down the middle"),
    (15, "Fill the whole parent"),
];
const WIDE_IN_ROW: usize = 4;
const SPOT: egui::Vec2 = vec2(36.0, 20.0);
const SPOT_DOT: f32 = 3.0;

/// Icon, name, the shape the engine makes, what it is good for.
type ShapeRow = (&'static str, &'static str, &'static str, &'static str);
const MESH_SHAPES: [ShapeRow; 4] = [
    ("col_exact", "Exact", "exact", "Every face of the mesh, for walls and floors that never move"),
    ("col_convex", "Convex", "convex", "Wrapped tight around the mesh, for things that move"),
    ("col_simple", "Simple convex", "simple", "Wrapped with far fewer points"),
    ("col_several", "Several convex", "several", "In pieces, for hollow things that move"),
];
const SOLID_SHAPES: [ShapeRow; 4] = [
    ("col_box", "Box", "box", "The fastest that fits most things"),
    ("col_sphere", "Sphere", "sphere", "Rolls, and never catches on an edge"),
    ("col_capsule", "Capsule", "capsule", "For characters"),
    ("col_cylinder", "Cylinder", "cylinder", "For barrels and pillars"),
];
const FLAT_SHAPES: [ShapeRow; 3] = [
    ("col_rect", "Rectangle", "box", "The fastest that fits most things"),
    ("col_circle", "Circle", "sphere", "Rolls, and never catches on an edge"),
    ("col_pill", "Capsule", "capsule", "For characters"),
];
const FLAT_POLYGON: ShapeRow = ("col_poly", "Polygon", "polygon", "An outline to draw point by point");

/// Icon, name, class, what it does with what is in it.
const WRAPPERS: [(&str, &str, &str, &str); 8] = [
    ("wrap_margin", "Margin", "MarginContainer", "Room around it"),
    ("wrap_center", "Centre", "CenterContainer", "In the middle"),
    ("wrap_ratio", "Aspect ratio", "AspectRatioContainer", "Always the same shape"),
    ("wrap_scroll", "Scroll", "ScrollContainer", "Scrolls when it is too big"),
    ("wrap_column", "Vertical box", "VBoxContainer", "Under each other"),
    ("wrap_row", "Horizontal box", "HBoxContainer", "Beside each other"),
    ("wrap_grid", "Grid", "GridContainer", "In rows and columns"),
    ("wrap_panel", "Panel", "PanelContainer", "On a panel"),
];

/// The engine's bits for how a node takes the room of its container.
const SIZE_EXPAND: i64 = 2;
const SIZES: [(i64, &str); 4] = [(1, "Fill"), (0, "Start"), (4, "Centre"), (8, "End")];
const RATIOS: [(f64, &str); 3] = [(16.0 / 9.0, "16:9"), (4.0 / 3.0, "4:3"), (1.0, "1:1")];
const RATIO_NEAR: f64 = 0.001;
const FITS: [(i64, &str, &str); 4] = [
    (2, "Inside", "All of it shows, with room left over"),
    (3, "Cover", "No room left over, and the edges may be cut"),
    (0, "By width", "As wide as the container"),
    (1, "By height", "As high as the container"),
];
const LIMITS: [(&str, &str); 4] = [("Left", "limit_left"), ("Top", "limit_top"), ("Right", "limit_right"), ("Bottom", "limit_bottom")];
/// The engine's own number for a camera without a limit.
const NO_LIMIT: i64 = 10_000_000;
const LIGHT_BAKES: [(i64, &str, &str); 3] = [
    (0, "Not baked", "It only shines while the game runs"),
    (1, "All of it", "For a light that never moves or changes: costs nothing in the game"),
    (2, "Only what bounces", "Its own light and shadows stay live"),
];
/// The engine's numbers for what a block shape does.
const JOINS: [(&str, &str, i64, &str); 3] = [
    ("csg_add", "Add", 0, "Both shapes together"),
    ("csg_cut", "Take away", 2, "A hole where this shape is"),
    ("csg_overlap", "Overlap", 1, "Only where both shapes are"),
];
const BODY_LAYERS: usize = 32;
const LIST_H: f32 = 240.0;
const EMIT_POINTS: i64 = 2048;
const UV_SIDE: f32 = 220.0;
const REGION_SIDE: f32 = 240.0;
const SCATTER_MOST: i64 = 100_000;

/// Every anchor preset: the engine's number and its name.
pub(super) fn anchor_presets() -> impl Iterator<Item = (i64, &'static str)> {
    ANCHOR_SPOTS.into_iter().flatten().chain(ANCHOR_WIDE)
}

/// The numbers in `Rect2(x, y, w, h)`.
fn rect_of(text: &str) -> Option<Rect> {
    let inner = text.trim().strip_prefix("Rect2(")?.strip_suffix(')')?;
    let parts: Vec<f32> = inner.split(',').filter_map(|part| part.trim().parse().ok()).collect();
    match parts[..] {
        [x, y, w, h] => Some(Rect::from_min_size(pos2(x, y), vec2(w, h))),
        _ => None,
    }
}

/// A number that is only set when the hand lets go, so that one drag is one step to undo.
fn settled(ui: &mut egui::Ui, name: &str, now: f64, field: impl Fn(kit::DragValue) -> kit::DragValue) -> Option<f64> {
    let id = ui.scope_id().with(("settled", name));
    let mut value: f64 = ui.data(|d| d.get_temp(id)).unwrap_or(now);
    let resp = theme::named(ui.add(field(kit::DragValue::new(&mut value))), name);
    if resp.dragged() || resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, value));
        return None;
    }
    let held: Option<f64> = ui.data_mut(|d| d.remove_temp(id));
    (held.is_some() || resp.changed()).then_some(value).filter(|value| *value != now)
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(theme::text::SMALL).color(theme::TEXT_MUTED));
}

/// A row for each shape; the picked one's name for the engine.
fn shape_rows(ui: &mut egui::Ui, shapes: &[ShapeRow]) -> Option<&'static str> {
    let mut picked = None;
    for (icon, name, shape, tip) in shapes {
        if menu::item(ui, icon, name).on_hover_text(*tip).clicked() {
            picked = Some(*shape);
            ui.close();
        }
    }
    picked
}

impl Engine {
    /// A property of the selected node as Properties shows it now.
    fn picked_value(&self, name: &str) -> Option<&str> {
        // Inside a resource the list holds the resource's properties.
        self.props.iter().filter(|_| self.sub.is_empty()).find(|item| item.n == name).map(|item| item.s.trim())
    }

    fn picked_number(&self, name: &str) -> Option<f64> {
        self.picked_value(name)?.parse().ok()
    }

    fn set_picked(&self, name: &str, value: impl Into<Value>, acts: &mut Vec<Act>) {
        self.for_picked("set_plain", json!([{ name: value.into() }]), acts);
    }

    pub(super) fn tool_menu(&mut self, ui: &mut egui::Ui, tool: Tool, class: &str, acts: &mut Vec<Act>) {
        let flat = class.ends_with("2D");
        match tool {
            Tool::MeshCollider => self.mesh_collider_rows(ui, acts),
            Tool::BodyCollider => {
                let mut picked = shape_rows(ui, if flat { &FLAT_SHAPES } else { &SOLID_SHAPES });
                if flat {
                    picked = picked.or(shape_rows(ui, &[FLAT_POLYGON]));
                }
                if let Some(shape) = picked {
                    self.for_picked("body_collider", json!([shape]), acts);
                }
            }
            Tool::ShapeKind => {
                if let Some(shape) = shape_rows(ui, if flat { &FLAT_SHAPES } else { &SOLID_SHAPES }) {
                    self.for_picked("shape_kind", json!([shape]), acts);
                }
            }
            Tool::Uv => self.uv_rows(ui, acts),
            Tool::Anchors => self.anchor_rows(ui, acts),
            Tool::SizeIn => self.size_rows(ui, acts),
            Tool::Wrap => {
                for (icon, name, container, tip) in WRAPPERS {
                    if menu::item(ui, icon, name).on_hover_text(tip).clicked() {
                        acts.push(Act::Call("wrap", json!([self.selected_paths(), container]), Rk::Mut));
                        ui.close();
                    }
                }
            }
            Tool::Ratio => {
                let now = self.picked_number("ratio").unwrap_or(1.0);
                for (ratio, name) in RATIOS {
                    if menu::choice(ui, (now - ratio).abs() < RATIO_NEAR, name).clicked() {
                        self.set_picked("ratio", ratio, acts);
                    }
                }
                kit::prop_row(ui, "Own ratio", "Width divided by height", |ui| {
                    if let Some(own) = settled(ui, "Own ratio", now, |field| field.range(0.05..=20.0).speed(0.01).max_decimals(3)) {
                        self.set_picked("ratio", own, acts);
                    }
                });
            }
            Tool::FitChildren => {
                let now = self.picked_number("stretch_mode").map(|mode| mode as i64);
                self.choice_rows(ui, &FITS, now, "stretch_mode", acts);
            }
            Tool::TurnInto => {
                for (icon, name, into, tip) in [
                    ("mesh", "Mesh", "mesh", "Triangles that a shader can bend"),
                    ("poly", "Polygon", "polygon", "An outline to edit, or to bend with bones"),
                ] {
                    if menu::item(ui, icon, name).on_hover_text(tip).clicked() {
                        self.for_picked("sprite_into", json!([into]), acts);
                        ui.close();
                    }
                }
            }
            Tool::Region => self.region_rows(ui, acts),
            Tool::MirrorHandles => {
                let pick = &mut self.xf.x.pick;
                menu::check(ui, &mut pick.mirror_angle, "Mirror the direction").on_hover_text("The path stays smooth at the point");
                menu::check(ui, &mut pick.mirror_length, "Mirror the length").on_hover_text("Both handles are as long");
            }
            Tool::PolyUv => {
                for (icon, name, how, tip) in [
                    ("fit", "Fit the picture to the shape", "fit", "The whole picture, stretched over the shape"),
                    ("poly", "Same as the points", "points", "One pixel of the picture on one of the scene"),
                    ("clear", "Clear the UV", "clear", "The picture lies as if there were no UV"),
                ] {
                    if menu::item(ui, icon, name).on_hover_text(tip).clicked() {
                        self.for_picked("poly_uv", json!([how]), acts);
                        ui.close();
                    }
                }
            }
            Tool::PolyBones => {
                for (icon, name, how, tip) in [
                    ("bone", "Tie to the skeleton", "take", "Each point follows the bones nearest to it"),
                    ("clear", "Clear the bones", "clear", "No bone moves the shape"),
                ] {
                    if menu::item(ui, icon, name).on_hover_text(tip).clicked() {
                        self.for_picked("poly_bones", json!([how]), acts);
                        ui.close();
                    }
                }
            }
            Tool::Layers => self.layer_rows(ui, flat, acts),
            Tool::Pose => {
                let keep = if flat { ("save", "Save as the rest pose") } else { ("apply", "Apply to the rest pose") };
                let rows = [("reset", "Reset to the rest pose", "reset"), (keep.0, keep.1, "rest")];
                for (icon, name, how) in rows {
                    if menu::item(ui, icon, name).clicked() {
                        self.for_picked("bone_pose", json!([how]), acts);
                        ui.close();
                    }
                }
            }
            Tool::InsertKey => self.bone_key_rows(ui, acts),
            Tool::Floor => {
                let mut state = gm_paint::get();
                kit::prop_row(ui, "Floor", "", |ui| {
                    theme::named(ui.add(kit::DragValue::new(&mut state.floor).speed(0.2)), "Floor");
                    if theme::icon_btn(ui, "up", "One floor up").clicked() {
                        state.floor += 1;
                    }
                    if theme::icon_btn(ui, "down", "One floor down").clicked() {
                        state.floor -= 1;
                    }
                });
                gm_paint::set(state);
            }
            Tool::Turn => {
                let mut state = gm_paint::get();
                for (turns, name) in [(0, "0°"), (1, "90°"), (2, "180°"), (3, "270°")] {
                    menu::value(ui, &mut state.turns, turns, name);
                }
                gm_paint::set(state);
            }
            Tool::EmitFrom => self.emit_rows(ui, flat, acts),
            Tool::Limits => {
                for (name, property) in LIMITS {
                    let now = self.picked_number(property).unwrap_or(0.0);
                    kit::prop_row(ui, name, "", |ui| {
                        if let Some(limit) = settled(ui, name, now, |field| field.speed(1.0).max_decimals(0).suffix(" px")) {
                            self.set_picked(property, limit as i64, acts);
                        }
                    });
                }
                if menu::item(ui, "clear", "Clear the limits").clicked() {
                    let far = json!({ LIMITS[0].1: -NO_LIMIT, LIMITS[1].1: -NO_LIMIT, LIMITS[2].1: NO_LIMIT, LIMITS[3].1: NO_LIMIT });
                    self.for_picked("set_plain", json!([far]), acts);
                    ui.close();
                }
            }
            Tool::LightBake => {
                let now = self.picked_number("light_bake_mode").map(|mode| mode as i64);
                self.choice_rows(ui, &LIGHT_BAKES, now, "light_bake_mode", acts);
            }
            Tool::Scatter => self.scatter_rows(ui, acts),
            Tool::Join => {
                for (icon, name, how, tip) in JOINS {
                    if menu::item(ui, icon, name).on_hover_text(tip).clicked() {
                        self.set_picked("operation", how, acts);
                        ui.close();
                    }
                }
            }
            _ => {}
        }
    }

    /// One of several values of a property, with what each means.
    fn choice_rows(&self, ui: &mut egui::Ui, rows: &[(i64, &str, &str)], now: Option<i64>, property: &str, acts: &mut Vec<Act>) {
        for (value, name, tip) in rows {
            if menu::choice(ui, now == Some(*value), name).on_hover_text(*tip).clicked() {
                self.set_picked(property, *value, acts);
                ui.close();
            }
        }
    }

    fn mesh_collider_rows(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let sel = self.sel.clone();
        // Beside the mesh when that is in a body already: a body looks for its shapes right under itself.
        let own = !is_a(self.parent_class(&sel), "CollisionObject3D");
        let chosen = self.xf.x.pick.in_body;
        let mut in_body = sel == "." || chosen.unwrap_or(own);
        let shape = shape_rows(ui, &MESH_SHAPES).or_else(|| {
            ui.separator();
            shape_rows(ui, &SOLID_SHAPES)
        });
        if let Some(shape) = shape {
            self.for_picked("mesh_collision", json!([shape, if sel == "." { Some(true) } else { chosen }]), acts);
        }
        ui.separator();
        theme::enabled_group(ui, sel != ".", "Nothing can stand beside the scene's root", |ui| {
            let before = in_body;
            menu::value(ui, &mut in_body, false, "Beside the mesh");
            menu::value(ui, &mut in_body, true, "In a new static body");
            if in_body != before {
                self.xf.x.pick.in_body = Some(in_body);
            }
        });
    }

    fn uv_rows(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        for (set, name) in [(1, "Show UV1"), (2, "Show UV2")] {
            if menu::item(ui, "eye", name).clicked() {
                acts.push(Act::Call("uv", json!([self.sel, set]), Rk::Uv));
            }
        }
        if menu::item(ui, "unwrap", "Unwrap for baked light")
            .on_hover_text("Makes UV2, where nothing overlaps. The node gets a mesh of its own")
            .clicked()
        {
            acts.push(Act::Call("uv_unwrap", json!([self.sel]), Rk::Toast));
            self.xf.x.pick.uv = Value::Null;
        }
        let shown = &self.xf.x.pick.uv;
        let Some(points) = shown["uv"].as_array().filter(|_| shown["path"].as_str() == Some(&self.sel)) else { return };
        ui.separator();
        if points.is_empty() {
            note(ui, &format!("This mesh has no UV{}", shown["set"]));
            return;
        }
        let side = theme::fit_width(ui.ctx(), UV_SIDE);
        let (area, _) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, theme::FIELD);
        let number = |at: usize| points[at].as_f64().unwrap_or(0.0) as f32;
        let corner = |at: usize| area.min + vec2(number(at), number(at + 1)) * side;
        let line = Stroke::new(0.5, theme::TEXT_SECONDARY);
        for at in (0..points.len() - points.len() % 6).step_by(6) {
            painter.add(egui::Shape::closed_line(vec![corner(at), corner(at + 2), corner(at + 4)], line));
        }
        let more = if shown["more"].as_bool() == Some(true) { ", the first triangles only" } else { "" };
        note(ui, &format!("UV{}{more}", shown["set"]));
    }

    /// The sixteen anchor presets as pictures, with the name of the one it has now.
    fn anchor_rows(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let now = self.picked_number("anchors_preset").map(|preset| preset as i64);
        let mut chosen = None;
        for row in ANCHOR_SPOTS {
            theme::row(ui, |ui| {
                for (preset, name) in row {
                    let picked = Some(preset) == now;
                    let (rect, resp) = kit::hand_drawn_selected(ui, SPOT, egui::Sense::click(), name, picked);
                    let state = theme::look::State::of(&resp, picked);
                    theme::look::control(ui.painter(), rect, state);
                    // The dot stands where the node will.
                    let (column, line) = (row.iter().position(|spot| spot.0 == preset), ANCHOR_SPOTS.iter().position(|r| *r == row));
                    let step = |place: Option<usize>| place.unwrap_or(1) as f32 - 1.0;
                    let inner = rect.shrink2(vec2(SPOT_DOT * 2.0, SPOT_DOT * 2.0));
                    let at = rect.center() + vec2(step(column) * inner.width() / 2.0, step(line) * inner.height() / 2.0);
                    ui.painter().circle_filled(at, SPOT_DOT, state.ink());
                    if resp.on_hover_text(name).clicked() {
                        chosen = Some(preset);
                    }
                }
            });
        }
        for row in ANCHOR_WIDE.chunks(WIDE_IN_ROW) {
            theme::row(ui, |ui| {
                for (preset, name) in row {
                    if theme::stretch_button(ui, SPOT, *preset, Some(*preset) == now, name).clicked() {
                        chosen = Some(*preset);
                    }
                }
            });
        }
        let known = anchor_presets().find(|spot| Some(spot.0) == now);
        note(ui, known.map_or("Own anchors", |spot| spot.1));
        ui.separator();
        let pick = &mut self.xf.x.pick;
        kit::prop_row(ui, "From the edge", "How far from the edge a preset puts it", |ui| {
            theme::named(ui.add(kit::DragValue::new(&mut pick.margin).range(0..=1000).suffix(" px")), "From the edge");
        });
        menu::check(ui, &mut pick.keep_size, "Keep its size").on_hover_text("A preset does not make it as small as it can be");
        if let Some(preset) = chosen {
            let (margin, keep) = (pick.margin, pick.keep_size);
            self.for_picked("anchors", json!([preset, keep, margin]), acts);
        }
        if menu::item(ui, "scale", "Scale with the screen").on_hover_text("Every edge keeps its share of the parent").clicked() {
            self.for_picked("anchor_ratio", json!([]), acts);
            ui.close();
        }
    }

    fn size_rows(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        for (axis, property) in [("Across", "size_flags_horizontal"), ("Down", "size_flags_vertical")] {
            theme::section(ui, axis);
            let now = self.picked_number(property).map_or(SIZES[0].0, |flags| flags as i64);
            let grows = now & SIZE_EXPAND;
            for (flag, name) in SIZES {
                if menu::choice(ui, now & !SIZE_EXPAND == flag, name).clicked() {
                    self.set_picked(property, flag | grows, acts);
                }
            }
            let mut expand = grows != 0;
            if menu::check(ui, &mut expand, "Expand").on_hover_text("Take the room that is left").clicked() {
                self.set_picked(property, now ^ SIZE_EXPAND, acts);
            }
        }
        ui.separator();
        let share = self.picked_number("size_flags_stretch_ratio").unwrap_or(1.0);
        kit::prop_row(ui, "Share", "How much of the room left it takes, next to the others that expand", |ui| {
            if let Some(share) = settled(ui, "Share", share, |field| field.range(0.0..=20.0).speed(0.02).max_decimals(2)) {
                self.set_picked("size_flags_stretch_ratio", share, acts);
            }
        });
    }

    /// The part of its picture a sprite shows: drag it on the picture.
    fn region_rows(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let on = self.picked_value("region_enabled") == Some("true");
        if menu::choice(ui, !on, "Whole picture").clicked() {
            self.set_picked("region_enabled", false, acts);
        }
        if menu::choice(ui, on, "A part of it").clicked() {
            self.set_picked("region_enabled", true, acts);
        }
        let file = self.props.iter().find(|item| item.n == "texture").map(|item| item.rp.clone()).filter(|file| file.starts_with("res://"));
        let shown = file
            .zip(self.project())
            .and_then(|(file, project)| super::sprite_card::picture(ui.ctx(), &project.join(file.trim_start_matches("res://"))));
        let Some((texture, pixels)) = shown else {
            note(ui, "The picture is not a file of the project, so it cannot be shown here");
            return;
        };
        let scale = theme::fit_width(ui.ctx(), REGION_SIDE) / pixels.max_elem().max(1.0);
        let (area, resp) = kit::hand_drawn(ui, pixels * scale, egui::Sense::drag(), "Region of the picture");
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, theme::FIELD);
        painter.image(texture.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
        let id = resp.id.with("from");
        let to_pixel = |at: egui::Pos2| ((area.clamp(at) - area.min) / scale).round().to_pos2();
        if let Some(at) = resp.interact_pointer_pos().filter(|_| resp.drag_started()) {
            ui.data_mut(|d| d.insert_temp(id, to_pixel(at)));
        }
        let from: Option<egui::Pos2> = ui.data(|d| d.get_temp(id));
        let dragged = from.zip(resp.interact_pointer_pos()).map(|(from, at)| Rect::from_two_pos(from, to_pixel(at)));
        let part = dragged.or_else(|| self.picked_value("region_rect").filter(|_| on).and_then(rect_of));
        if let Some(part) = part {
            let place = Rect::from_min_size(area.min + part.min.to_vec2() * scale, part.size() * scale);
            painter.rect_stroke(place, 0.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
            note(ui, &format!("{} × {} px at {}, {}", part.width(), part.height(), part.left(), part.top()));
        } else {
            note(ui, "Drag over the part to show");
        }
        if resp.drag_stopped() {
            ui.data_mut(|d| d.remove::<egui::Pos2>(id));
            if let Some(part) = dragged.filter(|part| part.width() >= 1.0 && part.height() >= 1.0) {
                let rect = [part.left(), part.top(), part.width(), part.height()];
                self.for_picked("set_plain", json!([{ "region_enabled": true, "region_rect": rect }]), acts);
            }
        }
    }

    /// The physics layers by the names the project gives them.
    fn layer_rows(&mut self, ui: &mut egui::Ui, flat: bool, acts: &mut Vec<Act>) {
        for (icon, title, property, tip) in [
            ("hit_layers", "Is on", "collision_layer", "What this body is: others find it there"),
            ("search", "Looks for", "collision_mask", "What this body runs into"),
        ] {
            menu::sub(ui, icon, title, |ui| {
                let text = self.project().and_then(|dir| std::fs::read_to_string(dir.join(crate::project::godot::GAME_FILE)).ok());
                let names = super::projset::read_layers(&text.unwrap_or_default(), if flat { "2d_physics" } else { "3d_physics" });
                let now = self.picked_number(property).unwrap_or(1.0) as i64;
                egui::ScrollArea::vertical().max_height(LIST_H).show(ui, |ui| {
                    for (at, name) in names.iter().enumerate().take(BODY_LAYERS) {
                        let mut on = now >> at & 1 == 1;
                        let label = if name.is_empty() { format!("Layer {}", at + 1) } else { name.clone() };
                        if menu::check(ui, &mut on, &label).clicked() {
                            self.set_picked(property, now ^ 1 << at, acts);
                        }
                    }
                });
            })
            .response
            .on_hover_text(tip);
        }
    }

    fn bone_key_rows(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(clip) = self.anim_clip() else { return };
        note(ui, &format!("In {}, at the playhead", clip.name));
        let rows: [(&str, &str, &[&str]); 4] = [
            ("key", "Whole pose", &["position", "rotation", "scale"]),
            ("move", "Positions", &["position"]),
            ("rotate", "Rotations", &["rotation"]),
            ("scale", "Scales", &["scale"]),
        ];
        for (icon, name, parts) in rows {
            if menu::item(ui, icon, name).clicked() {
                acts.push(Act::Call("bone_keys", json!([self.anim_for, clip.name, self.sel, self.anim_time, parts]), Rk::Toast));
                self.anim_reload(acts);
                ui.close();
            }
        }
    }

    /// The meshes of the scene, for a tool that works on the surface of one.
    fn scene_meshes(&self) -> Vec<String> {
        let mesh = |node: &&Value| node["c"].as_str().is_some_and(|class| is_a(class, "MeshInstance3D"));
        let Some(scene) = &self.scene else { return vec![] };
        tree_nodes(&scene.tree).into_iter().filter(mesh).filter_map(|node| node["p"].as_str().map(String::from)).collect()
    }

    fn emit_rows(&mut self, ui: &mut egui::Ui, flat: bool, acts: &mut Vec<Act>) {
        let (sources, how, icon) =
            if flat { (self.project_pictures(), "from_picture", "image") } else { (self.scene_meshes(), "from_mesh", "mesh") };
        if sources.is_empty() {
            note(ui, if flat { "Add a picture to the project first" } else { "Add a mesh to the scene first" });
            return;
        }
        if let Some(menu::Found::Row(at)) = menu::find(ui, "Find", "", &sources, |ui, at| menu::item(ui, icon, &sources[at])) {
            self.for_picked("particles", json!([how, sources[at], EMIT_POINTS]), acts);
            ui.close();
        }
    }

    fn scatter_rows(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let pick = &mut self.xf.x.pick;
        kit::prop_row(ui, "Copies", "", |ui| {
            theme::named(ui.add(kit::DragValue::new(&mut pick.scatter).range(1..=SCATTER_MOST)), "Copies");
        });
        theme::slider_row(ui, "Size varies", "", false, kit::Slider::new(&mut pick.scatter_vary, 0.0..=100.0).max_decimals(0).suffix("%"));
        menu::check(ui, &mut pick.scatter_turn, "Turn each one");
        let (count, turn, vary) = (pick.scatter, pick.scatter_turn, pick.scatter_vary / 100.0);
        theme::section(ui, "Scatter over");
        let meshes = self.scene_meshes();
        if meshes.is_empty() {
            note(ui, "Add a mesh to the scene first");
            return;
        }
        if let Some(menu::Found::Row(at)) = menu::find(ui, "Find", "", &meshes, |ui, at| menu::item(ui, "mesh", &meshes[at])) {
            acts.push(Act::Call("scatter", json!([self.sel, meshes[at], count, turn, vary]), Rk::Mut));
            ui.close();
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/pick_menus/tests.rs"]
mod tests;
