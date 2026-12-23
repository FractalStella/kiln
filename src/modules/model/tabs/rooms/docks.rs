//! Rooms' tool column and panels, the same for the floor plan and the background shot: the tools at the left, the
//! scene list over the properties at the right and the shelf along the bottom, on the shared dock host
//! (crate::ui::dock::host).
use super::plan::{PURPOSES, Pick, Tool, l_shape, rect_points};
use super::*;
use crate::theme::size;
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};

const RAIL: &str = "rooms_rail";
const SCENE: &str = "scene";
const PROPS: &str = "props";
const ROOM: &str = "room";
const SHELF: &str = "shelf";

const fn tab(glyph: &'static str, name: &'static str, colour: Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}
const SHOT: [(&str, PanelTab<'static>); 4] = [
    (SCENE, tab("layers", "Scene", theme::GROUP_2)),
    (PROPS, tab("sliders", "Properties", theme::GROUP_5)),
    (ROOM, tab("room", "Room", theme::GROUP_6)),
    (SHELF, tab("library", "Furniture", theme::GROUP_3)),
];
const PLAN: [(&str, PanelTab<'static>); 4] = [
    (SCENE, tab("layers", "Rooms", theme::GROUP_2)),
    (PROPS, tab("sliders", "Properties", theme::GROUP_5)),
    (ROOM, tab("room", "Room", theme::GROUP_6)),
    (SHELF, tab("library", "Ready-made shapes", theme::GROUP_3)),
];
const ROW: size::DockSize = size::DockSize { default: 190.0, min: 120.0, max: 420.0 };
/// The scene list's share of the right column.
const SCENE_SHARE: f32 = 0.42;
/// A furniture tile in the shelf.
const TILE: egui::Vec2 = vec2(96.0, 92.0);

fn default_tree() -> Tree {
    let mut t = Tree::default();
    let kids = vec![(SCENE_SHARE, Node::tabs(&[SCENE])), (1.0 - SCENE_SHARE, Node::tabs(&[PROPS, ROOM]))];
    t.set_edge(Side::Right, Node::Split { axis: Axis::Column, kids }, size::DOCK_SIDE.default);
    t.set_edge(Side::Bottom, Node::tabs(&[SHELF]), ROW.default);
    t
}

fn home(_: &Tree, panel: &str) -> Drop {
    Drop::Edge(if panel == SHELF { Side::Bottom } else { Side::Right })
}

fn host(mode: u8, fixed: f32) -> Host<'static> {
    let panels = if mode == 0 { &PLAN } else { &SHOT };
    Host { module: "rooms", panels, column: size::DOCK_MEDIUM, row: ROW, fixed }
}

/// The panels of the Show menu.
pub(super) fn panel_rows(ui: &mut egui::Ui, mode: u8) {
    let host = host(mode, 0.0);
    host.show_rows(ui, default_tree, home, |_| "");
    ui.separator();
    host.reset_row(ui, default_tree);
}

struct Panels<'a, 'b> {
    rooms: &'a mut Rooms,
    cx: &'a mut TabCtx<'b>,
}
impl Content for Panels<'_, '_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        egui::ScrollArea::vertical().id_salt(("rooms_panel", panel.to_string())).auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
                let plan = self.rooms.doc.mode == 0;
                match panel {
                    SCENE if plan => self.rooms.room_list(ui),
                    SCENE => self.rooms.scene_list(ui),
                    PROPS if plan => self.rooms.plan_inspector(ui),
                    PROPS => self.rooms.inspector(ui),
                    ROOM => self.rooms.room_settings(ui),
                    _ if plan => self.rooms.shapes(ui),
                    _ => self.rooms.catalogue(ui, self.cx),
                }
            });
        });
    }
    fn shows(&self, panel: &str) -> bool {
        panel != ROOM || self.rooms.doc.mode != 0
    }
}

/// The tool column and the panels; the caller draws the work area in what is left.
pub(super) fn show(rooms: &mut Rooms, ui: &mut egui::Ui, cx: &mut TabCtx) {
    let w = theme::rail_width(ui.ctx(), RAIL);
    let fixed = size::DockSize { default: w, min: w, max: w };
    let rail = crate::ui::dock::side_panel(RAIL, crate::ui::dock::Edge::Left, fixed).resizable(false);
    rail.frame(theme::flush_dock()).show(ui, |ui| rooms.tool_rail(ui));
    host(rooms.doc.mode, w).show(ui, default_tree, false, &mut Panels { rooms, cx });
}

impl Rooms {
    fn tool_rail(&mut self, ui: &mut egui::Ui) {
        if self.doc.mode == 0 {
            let flat = !self.pu.three_d;
            let tools = |ui: &mut egui::Ui, _: usize| {
                for (tool, glyph, name, key, tip) in [
                    (Tool::Select, "select", "Select and move", "V", "Drag rooms, corners, walls, doors and blocks"),
                    (Tool::Rect, "rect", "Square room", "R", "Drag out a rectangular room"),
                    (Tool::Shape, "poly", "Any shape", "P", "Click corner by corner; click the first corner or press Enter to finish"),
                    (Tool::Door, "portrait", "Door", "D", "Click on a wall. A door on a shared wall joins the two rooms"),
                    (Tool::Window, "grid", "Window", "W", "Click on a wall"),
                    (Tool::Block, "box", "Blockout box", "B", "Drag out a labelled box: furniture, cover, platforms"),
                    (Tool::Link, "link", "Connect rooms", "L", "Drag from one room to another: stairs, teleports, story order"),
                ] {
                    let on = self.pu.tool == tool;
                    let button = |ui: &mut egui::Ui| theme::tool_button(ui, glyph, on, name, key, tip);
                    if ui.add_enabled(flat, button).on_disabled_hover_text("Switch to Plan to draw").clicked() {
                        self.pu.tool = tool;
                        self.pu.draft.clear();
                    }
                }
            };
            theme::rail(ui, RAIL, 0.0, tools, |_| {});
            return;
        }
        let picked = self.sel.and_then(|k| self.doc.items.get(k));
        let (any, turns) = (picked.is_some(), picked.is_some_and(|it| !is_wall(it)));
        let tools = |ui: &mut egui::Ui, _: usize| {
            theme::tool_button(ui, "select", true, "Select and move", "", "Click a piece to pick it, drag it to move it");
            ui.add_space(size::GAP_M);
            for (enabled, what, glyph, name, key, tip) in [
                (turns, "turnback", "rotate_left", "Turn left", "Shift+E", "Turn the picked piece 90° left"),
                (turns, "turn", "rotate", "Turn right", "E", "Turn the picked piece 90° right"),
                (any, "dup", "duplicate", "Duplicate", "Ctrl+D", "Another one in free space"),
                (any, "delete", "delete", "Delete", "Del", "Take the picked piece out of the room"),
            ] {
                let button = |ui: &mut egui::Ui| theme::tool_button(ui, glyph, false, name, key, tip);
                if ui.add_enabled(enabled, button).on_disabled_hover_text("Pick a piece that can do this").clicked() {
                    self.todo.push(what);
                }
            }
        };
        theme::rail(ui, RAIL, 0.0, tools, |_| {});
    }

    fn scene_list(&mut self, ui: &mut egui::Ui) {
        if self.doc.items.is_empty() {
            theme::empty_note(ui, "library", "Nothing in the room", "Add a piece from Furniture.");
        }
        for i in 0..self.doc.items.len() {
            let name = self.label(&self.doc.items[i]);
            let row = theme::kit::Button::selectable(self.sel == Some(i), name).truncate().wide(ui.available_width());
            if ui.add(row).clicked() {
                self.sel = Some(i);
            }
        }
    }

    /// The floor plan's rooms in the order a player reaches them, and what is wrong with the level.
    fn room_list(&mut self, ui: &mut egui::Ui) {
        let (order, problems) = self.doc.plan.walk();
        if self.doc.plan.areas.is_empty() {
            ui.label(egui::RichText::new("None yet").color(theme::TEXT_MUTED));
            return;
        }
        let listed: Vec<u32> =
            order.iter().copied().chain(self.doc.plan.areas.iter().map(|a| a.id).filter(|id| !order.contains(id))).collect();
        for id in listed {
            if let Some(a) = self.doc.plan.area(id) {
                let step = order.iter().position(|x| *x == id).map_or("–".to_string(), |k| (k + 1).to_string());
                let text = format!("{step}.  {}  ·  {}", a.name, PURPOSES[a.purpose as usize % PURPOSES.len()].0);
                let row = theme::kit::Button::selectable(self.pu.pick == Some(Pick::Area(id)), text).truncate();
                if ui.add(row).on_hover_text("The number is the order a player can reach it").clicked() {
                    self.pu.pick = Some(Pick::Area(id));
                }
            }
        }
        theme::section(ui, "Level check");
        if problems.is_empty() {
            ui.label(egui::RichText::new("Every room can be reached").color(theme::SUCCESS));
        }
        for p in problems {
            ui.add(egui::Label::new(egui::RichText::new(p).color(theme::DANGER)).wrap());
        }
    }

    fn shapes(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (name, w, d) in [
                ("Small 3×3", 3.0, 3.0),
                ("Medium 5×4", 5.0, 4.0),
                ("Hall 12×8", 12.0, 8.0),
                ("Corridor 8×2", 8.0, 2.0),
                ("L-shape", 0.0, 0.0),
            ] {
                if theme::btn_any(ui, name).on_hover_text("Adds it next to what you have; drag it into place").clicked() {
                    let right = self.doc.plan.areas.iter().flat_map(|a| a.points.iter().map(|p| p[0])).fold(0.0f32, f32::max);
                    let at = Vec2::new(if self.doc.plan.areas.is_empty() { 0.0 } else { right }, 0.0);
                    let points = if w > 0.0 { rect_points(at, at + Vec2::new(w, d)) } else { l_shape(at) };
                    if let Some(id) = self.doc.plan.add_area(points) {
                        self.pu.pick = Some(Pick::Area(id));
                        self.pu.tool = Tool::Select;
                    }
                }
            }
        });
    }

    /// The furniture shelf: its groups, the tiles of the group shown, and your own meshes.
    fn catalogue(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        const MESHES: &str = "Your meshes";
        ui.horizontal_wrapped(|ui| {
            theme::kit::selectable_value(ui, &mut self.shelf, "", "All");
            let mut last = "";
            for (_, group, ..) in KINDS {
                if group != last {
                    last = group;
                    theme::kit::selectable_value(ui, &mut self.shelf, group, group);
                }
            }
            theme::kit::selectable_value(ui, &mut self.shelf, MESHES, MESHES);
            ui.separator();
            if theme::btn(ui, "Import…").on_hover_text("A .glb, .gltf or .obj file").clicked() {
                crate::ui::files::pick("rooms_mesh", || {
                    crate::ui::files::Dialog::new()
                        .for_module(Some("rooms"))
                        .set_title("A mesh for the room")
                        .add_filter("Meshes", &["glb", "gltf", "obj"])
                });
            }
            if theme::kit::selectable_label(ui, self.from_model, "From Model").on_hover_text("Bring in what's in the Model tab").clicked() {
                self.from_model = !self.from_model;
            }
        });
        if self.from_model {
            self.from_model_list(ui, cx);
        }
        ui.horizontal_wrapped(|ui| {
            for (k, &(name, group, wall, ..)) in KINDS.iter().enumerate() {
                if !self.shelf.is_empty() && self.shelf != group {
                    continue;
                }
                let (r, resp) = ui.allocate_exact_size(TILE, egui::Sense::click_and_drag());
                let hot = resp.hovered() || self.carry == Some(k as u8);
                let p = ui.painter();
                p.rect_filled(r, 6.0, if hot { theme::CONTROL } else { theme::BAR });
                let pic = Rect::from_min_size(r.min + vec2(3.0, 3.0), vec2(TILE.x - 6.0, TILE.y - 24.0));
                if let Some(t) = self.thumbs.get(k) {
                    p.image(t.id(), pic, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
                }
                if hot {
                    p.rect_stroke(r, 6.0, egui::Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                }
                p.text(
                    pos2(r.center().x, r.bottom() - 10.0),
                    egui::Align2::CENTER_CENTER,
                    name,
                    egui::FontId::proportional(theme::text::BODY),
                    if hot { theme::TEXT } else { theme::TEXT_SECONDARY },
                );
                if resp.drag_started() {
                    self.carry = Some(k as u8);
                }
                if resp.clicked() {
                    let (x, z) = (self.doc.w * 0.5, self.doc.d * 0.55);
                    self.add_at(k as u8, x, z);
                    self.move_to_free();
                }
                resp.on_hover_text(if wall { "Goes on the nearest wall" } else { "Stands on the floor" })
                    .on_hover_cursor(egui::CursorIcon::Grab);
            }
        });
        if !self.shelf.is_empty() && self.shelf != MESHES {
            return;
        }
        if self.meshes.is_empty() && self.shelf == MESHES {
            theme::note(ui, theme::Tone::Teal, "Your own furniture appears here");
        }
        for i in 0..self.meshes.len() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size::ROW), egui::Sense::click_and_drag());
            if resp.hovered() || self.carry_mesh == Some(i) {
                ui.painter().rect_filled(r, 5.0, theme::CONTROL);
            }
            let c = self.meshes[i].cols.first().copied().unwrap_or([200, 200, 200]);
            ui.painter().rect_filled(
                Rect::from_center_size(pos2(r.left() + 12.0, r.center().y), vec2(12.0, 12.0)),
                3.0,
                Color32::from_rgb(c[0], c[1], c[2]),
            );
            ui.painter().text(
                pos2(r.left() + 26.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                &self.meshes[i].name,
                egui::FontId::proportional(theme::text::BODY),
                theme::TEXT,
            );
            if resp.drag_started() {
                self.carry_mesh = Some(i);
            }
            if resp.clicked() {
                let (x, z) = (self.doc.w * 0.5, self.doc.d * 0.55);
                self.add_mesh_at(i, x, z);
                self.move_to_free();
            }
            resp.on_hover_text(format!("{} triangles", self.meshes[i].tris.len())).on_hover_cursor(egui::CursorIcon::Grab);
        }
    }

    fn from_model_list(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let sc = crate::gfx::scene3d::scene_handle();
        let Ok(sc) = sc.read() else { return };
        let roots: Vec<(u32, String)> = sc
            .objects
            .iter()
            .filter(|o| o.parent.is_none() && (o.is_mesh() || sc.objects.iter().any(|c| c.parent == Some(o.id))))
            .map(|o| (o.id, o.name.clone()))
            .collect();
        if roots.is_empty() {
            ui.label(egui::RichText::new("The Model tab is empty").small().color(theme::TEXT_MUTED));
            return;
        }
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            if theme::small(ui, "Everything as one").clicked() {
                pick = Some(None);
            }
            for (id, n) in &roots {
                if theme::small(ui, n).clicked() {
                    pick = Some(Some((*id, n.clone())));
                }
            }
        });
        if let Some(pk) = pick {
            let m = match &pk {
                None => mesh_from_scene(&sc, &cx.shared, None, "Model scene"),
                Some((id, n)) => mesh_from_scene(&sc, &cx.shared, Some(&[*id]), n),
            };
            drop(sc);
            self.add_mesh(m);
            self.move_to_free();
            self.from_model = false;
        }
    }
}
