//! The scene's nodes as a tree: name, what each one is, and the eye. Marks stand before the type only where a node has
//! something to say: a warning, a script, links, the scene it comes from.
use super::add_part::picture;
use super::kinds::{self, Glyph};
use super::*;
use crate::theme::size;
use crate::ui::egui_util::dropped;
use crate::ui::tree_list::{Part, Row};
use eframe::egui::{Align2, FontId, Rect, vec2};

/// The least width of the panel for a Type column; narrower, the picture's tooltip says what a node is.
const TYPE_FROM: f32 = 280.0;
const TYPE_W: f32 = 104.0;
/// The room of the eye (`theme::eye_toggle`), kept for a node that has none.
const EYE: egui::Vec2 = vec2(20.0, 18.0);
const MARK_W: f32 = 18.0;

/// A small mark in a row that can be clicked. `name` says what the click does.
fn mark(ui: &mut egui::Ui, name: &str, tip: &str, draw: impl FnOnce(&egui::Painter, egui::Pos2, Color32)) -> bool {
    let (rect, resp) = theme::kit::hand_drawn(ui, vec2(MARK_W, size::CONTROL), egui::Sense::click(), name);
    draw(ui.painter(), rect.center(), if resp.hovered() { theme::TEXT } else { theme::TEXT_SECONDARY });
    resp.on_hover_text(tip).clicked()
}

/// A node that only holds others.
fn holds_others(node: &Value) -> bool {
    matches!(node["c"].as_str(), Some("Node" | "Node2D" | "Node3D"))
        && node["s"].as_bool() != Some(true)
        && node["k"].as_array().is_some_and(|kids| !kids.is_empty())
}

/// The word in the Type column: a plain name, or how many nodes a group holds.
fn type_text(node: &Value) -> String {
    let class = node["c"].as_str().unwrap_or("");
    if node["p"].as_str().unwrap_or(".") == "." {
        scene_kind(class)
    } else if holds_others(node) {
        crate::util::text::pl(format!("{} node(s)", super::scene_ops::descendants(node)))
    } else {
        kinds::label(class)
    }
}

pub(super) fn glyph(node: &Value) -> Glyph {
    let class = node["c"].as_str().unwrap_or("");
    if node["p"].as_str().unwrap_or(".") == "." {
        Glyph::Scene
    } else if holds_others(node) {
        Glyph::Folder
    } else {
        kinds::glyph_of(class)
    }
}

/// The paths of the nodes above `path`, the root (".") first. None for the root itself.
fn ancestors(path: &str) -> Vec<String> {
    if path == "." {
        return Vec::new();
    }
    let above = path.match_indices('/').map(|(end, _)| path[..end].to_string());
    std::iter::once(".".to_string()).chain(above).collect()
}

fn subtree_matches(n: &Value, q: &str) -> bool {
    n["n"].as_str().is_some_and(|x| x.to_lowercase().contains(q))
        || n["c"].as_str().is_some_and(|x| x.to_lowercase().contains(q) || kinds::label(x).to_lowercase().contains(q))
        || n["k"].as_array().is_some_and(|a| a.iter().any(|k| subtree_matches(k, q)))
}

fn scene_kind(class: &str) -> String {
    match class {
        "Node2D" => "2D scene".into(),
        "Node3D" => "3D scene".into(),
        "Control" => "Screen".into(),
        "Node" | "" => "Scene".into(),
        other => format!("{} scene", kinds::label(other)),
    }
}

/// Puts what is dragged out of Assets, `p`, in the scene under the node `path`. None: it is nothing to place.
fn place_under(path: &str, p: &str) -> Option<Act> {
    if let Some(id) = p.strip_prefix("part:") {
        return Some(Act::Part(super::parts_ui::PartCmd::Add(id.to_string(), Some(path.to_string()))));
    }
    super::stage_drop::place_method(p).map(|method| Act::Call(method, json!([path, p]), Rk::Mut))
}

/// What dropping `p` on the row of a node does: a script becomes the node's own, anything else is placed under it.
fn drop_on_node(path: &str, p: &str) -> Option<Act> {
    match super::stage_drop::extension_of(p).as_str() {
        "gd" | "ember" | "cs" => Some(Act::Call("set", json!([path, [], "script", p]), Rk::Mut)),
        _ => place_under(path, p),
    }
}

/// Whether something that a node takes is dragged over `rect`.
fn takes_drag(ui: &egui::Ui, rect: Rect, path: &str) -> bool {
    use super::types::NodeDrop;
    ui.rect_contains_pointer(rect)
        && (egui::DragAndDrop::payload::<String>(ui.ctx()).is_some_and(|dragged| drop_on_node(path, &dragged).is_some())
            || egui::DragAndDrop::payload::<NodeDrop>(ui.ctx()).is_some_and(|dragged| dragged.from != path))
}

/// One node of the tree, with its place among its siblings.
#[derive(Clone, Copy)]
struct Spot {
    depth: usize,
    idx: usize,
    count: usize,
}

impl Engine {
    pub(super) fn parts_body(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        self.scene_bar(ui, acts);
        ui.add_space(2.0);
        let Some(scene) = self.scene.as_ref().filter(|scene| !scene.tree.is_null()) else {
            // A scene without its nodes is one that the engine is still opening.
            let (what, next) = if self.scene.is_some() { ("Opening the scene", "") } else { ("No scene open", "Open one from Assets.") };
            crate::theme::empty_note(ui, "nodes", what, next);
            return;
        };
        // A newly chosen node is brought into view once; its branch can be closed again afterwards.
        let chosen = (scene.path.clone(), self.sel.clone());
        let seen = egui::Id::unique("forge_tree_revealed");
        if ui.data(|d| d.get_temp::<(String, String)>(seen)).as_ref() != Some(&chosen) && find(&scene.tree, &chosen.1).is_some() {
            self.expanded.extend(ancestors(&chosen.1));
            ui.data_mut(|d| d.insert_temp(seen, chosen));
        }
        let types = ui.available_width() >= TYPE_FROM;
        if types {
            head(ui);
        }
        egui::ScrollArea::vertical().id_salt("eng_tree").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.tree_row(ui, &scene.tree, Spot { depth: 0, idx: 0, count: 1 }, types, acts);
            let (rect, spot) = ui.allocate_exact_size(ui.available_size().max(vec2(40.0, 60.0)), egui::Sense::hover());
            if spot.dnd_hover_payload::<String>().is_some_and(|p| place_under(".", &p).is_some()) {
                theme::look::row(ui.painter(), rect, theme::look::State::Pressed);
                let font = FontId::proportional(crate::theme::text::BODY);
                let at = rect.center_top() + vec2(0.0, 18.0);
                ui.painter().text(at, Align2::CENTER_CENTER, "Drop here to place it in the scene", font, theme::TEXT);
            }
            if let Some(p) = dropped::<String>(&spot) {
                acts.extend(place_under(".", &p));
            }
        });
    }

    /// Search, and what is added to the scene.
    fn scene_bar(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let parent: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
        let folder: PathBuf = self.scenes_dir();
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::ui::menu::icon(ui, "dots", "New scene, open or close every branch", |ui| {
                    crate::ui::menu::sub(ui, "plus", "Add scene", |ui| super::library::new_scene_menu(ui, &folder, acts))
                        .response
                        .on_hover_text("Make a new scene  Ctrl+N");
                    if crate::ui::menu::item(ui, "expand", "Open every branch").clicked() {
                        if let Some(s) = &self.scene {
                            self.expanded.extend(tree_paths(&s.tree));
                        }
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "collapse", "Close every branch").clicked() {
                        self.expanded.retain(|p| p == ".");
                        ui.close();
                    }
                });
                if theme::icon_btn(ui, "instance", "Place a scene under the selected node").clicked() {
                    acts.push(Act::Ops(super::scene_ops::Cmd::Ask(super::scene_ops::Ask::Pick {
                        title: "Place a scene".into(),
                        items: self.placeable(super::scene_ops::project_files(&folder, &["tscn", "scn", "glb", "gltf"])),
                        q: String::new(),
                        kind: super::scene_ops::Pk::Instance(parent.clone()),
                    })));
                }
                if theme::icon_btn(ui, "plus", &keymap::KEYS.tip("Add a node under the selected one", "add_node")).clicked() {
                    acts.push(Act::Dlg(Dlg::AddNode { parent, q: String::new(), name: String::new() }));
                }
                ui.add(crate::theme::kit::TextEdit::search(&mut self.xf.filter, "Find a node").desired_width(f32::INFINITY));
            });
        });
    }

    /// The nodes that have a row now, from top to bottom.
    pub(super) fn shown_nodes(&self) -> Vec<String> {
        fn add(engine: &Engine, node: &Value, filter: &str, shown: &mut Vec<String>) {
            if !filter.is_empty() && !subtree_matches(node, filter) {
                return;
            }
            let path = node["p"].as_str().unwrap_or(".");
            shown.push(path.to_string());
            if engine.expanded.contains(path) || !filter.is_empty() {
                node["k"].as_array().into_iter().flatten().for_each(|kid| add(engine, kid, filter, shown));
            }
        }
        let mut shown = vec![];
        if let Some(scene) = &self.scene {
            add(self, &scene.tree, &self.xf.filter.trim().to_lowercase(), &mut shown);
        }
        shown
    }

    fn tree_row(&self, ui: &mut egui::Ui, n: &Value, at: Spot, types: bool, acts: &mut Vec<Act>) {
        let filter = self.xf.filter.trim().to_lowercase();
        if !filter.is_empty() && !subtree_matches(n, &filter) {
            return;
        }
        let path = n["p"].as_str().unwrap_or(".");
        let kids: &[Value] = n["k"].as_array().map(Vec::as_slice).unwrap_or_default();
        let open = self.expanded.contains(path) || !filter.is_empty();
        let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), size::CONTROL));
        let renaming = self.rename.as_deref() == Some(path);
        if ui.is_rect_visible(rect) || renaming {
            self.shown_row(ui, n, at, rect, (!kids.is_empty()).then_some(open), types, acts);
        } else {
            // Only its place, but known to egui: a node dragged out of view stays the one that is dragged.
            ui.allocate_exact_size(rect.size(), egui::Sense::hover());
            ui.interact(rect, row_id(path), egui::Sense::click_and_drag());
        }
        if open {
            for (idx, kid) in kids.iter().enumerate() {
                self.tree_row(ui, kid, Spot { depth: at.depth + 1, idx, count: kids.len() }, types, acts);
            }
        }
    }

    fn shown_row(&self, ui: &mut egui::Ui, n: &Value, at: Spot, rect: Rect, open: Option<bool>, types: bool, acts: &mut Vec<Act>) {
        let path = n["p"].as_str().unwrap_or(".");
        let root = path == ".";
        let name = n["n"].as_str().unwrap_or("");
        let class = n["c"].as_str().unwrap_or("");
        let unique = n["u"].as_bool() == Some(true) && !root;
        // A node with a unique name is reached by it from anywhere in the scene.
        let shown_path = if unique { format!("%{name}") } else { path.to_string() };
        let title = match name.trim() {
            "" if root => "Scene".to_string(),
            _ if unique => shown_path.clone(),
            _ => name.to_string(),
        };
        let hidden = n["v"].as_bool() == Some(false);
        let kind = type_text(n);
        let said = format!("{title}, {kind}");
        let mut row = Row::new(row_id(path), &title)
            .said(&said)
            .depth(at.depth)
            .eye_right()
            .fold(open, "Show or hide what is under it")
            .selected(self.sel == path)
            .marked(self.xf.multi.iter().any(|p| p == path) || takes_drag(ui, rect, path))
            .ink(if hidden { theme::TEXT_MUTED } else { theme::TEXT })
            .renaming(self.rename.as_deref() == Some(path));
        if types {
            row = row.column(&kind, TYPE_W, class);
        }
        let locked = n["l"].as_bool() == Some(true);
        if !root {
            row = row.lock(locked);
        }
        let shown = row.show(ui, |ui, part| match part {
            Part::Eye => self.node_eye(ui, n, path, acts),
            Part::Picture => {
                let glyph = glyph(n);
                let ink =
                    if matches!(glyph, Glyph::Scene | Glyph::Folder) { theme::TEXT_SECONDARY } else { kinds::thing_of(class).colour() };
                let spot = picture(ui, glyph, if hidden { ink.gamma_multiply(0.45) } else { ink });
                if root && self.scene_is_hot() {
                    ui.painter().circle_filled(spot.rect.right_top(), 2.6, theme::ACCENT);
                }
                spot.on_hover_text(if kind == class { kind.clone() } else { format!("{kind} ({class})") });
            }
            Part::Name => self.rename_field(ui, path, name, acts),
            Part::Marks => self.node_marks(ui, n, path, acts),
        });
        if shown.lock_clicked {
            acts.push(Act::Call("lock", json!([path, !locked]), Rk::Mut));
        }
        if shown.fold_clicked {
            acts.push(Act::Toggle(path.to_string()));
        }
        let resp = shown.row;
        if resp.drag_started() {
            resp.dnd_set_drag_payload(super::types::NodeDrop {
                path: shown_path.clone(),
                name: name.to_string(),
                class: class.to_string(),
                from: path.to_string(),
            });
        }
        if resp.clicked() {
            let (add, range) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
            let path = path.to_string();
            acts.push(if add || range { Act::Multi { path, range } } else { Act::Select(path) });
        }
        if resp.double_clicked() {
            acts.push(Act::StartRename(path.to_string()));
        }
        if let Some(d) = dropped::<super::types::NodeDrop>(&resp) {
            if d.from != "." && d.from != path && !path.starts_with(&format!("{}/", d.from)) {
                acts.push(Act::Reparent(d.from.clone(), path.to_string()));
            }
        }
        if let Some(p) = dropped::<String>(&resp) {
            acts.extend(drop_on_node(path, &p));
        }
        let row = super::scene_ops::NodeRow { node: n, path, shown_path: &shown_path, name, class, idx: at.idx, count: at.count };
        crate::ui::menu::right_click(&resp, |ui| self.node_menu(ui, acts, &row));
    }

    /// Whether the game spent time in this scene in the last run (`playheat`).
    fn scene_is_hot(&self) -> bool {
        self.scene.as_ref().is_some_and(|scene| self.xf.heat.hot.iter().any(|h| h.0 == scene.path.trim_start_matches("res://")))
    }

    /// The eye. Held down and dragged over other eyes, it sets them all the same.
    fn node_eye(&self, ui: &mut egui::Ui, n: &Value, path: &str, acts: &mut Vec<Act>) {
        let Some(visible) = n["v"].as_bool() else {
            ui.allocate_exact_size(EYE, egui::Sense::hover());
            return;
        };
        let eye = theme::eye_toggle(ui, visible, "Show / hide");
        let target = egui::Id::unique("eye_drag_target");
        let (pressed, down, released, mouse_click) = ui
            .input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.pointer.primary_clicked()));
        if released {
            ui.data_mut(|d| d.remove::<bool>(target));
        }
        let mut want = None;
        if eye.clicked() && !mouse_click {
            // From the keyboard or a screen reader.
            want = Some(!visible);
        } else if eye.contains_pointer() {
            if pressed {
                ui.data_mut(|d| d.insert_temp(target, !visible));
                want = Some(!visible);
            } else if down {
                want = ui.data(|d| d.get_temp::<bool>(target));
            }
        }
        if let Some(want) = want.filter(|want| *want != visible) {
            acts.push(Act::Call("set", json!([path, [], "visible", want.to_string()]), Rk::Mut));
        }
    }

    /// From the right: what is wrong, the script, links and groups, the scene it comes from, kept together.
    fn node_marks(&self, ui: &mut egui::Ui, n: &Value, path: &str, acts: &mut Vec<Act>) {
        if let Some(warnings) = n["w"].as_array().filter(|w| !w.is_empty()) {
            let why = warnings.iter().filter_map(|w| w.as_str()).collect::<Vec<_>>().join("\n");
            let (rect, resp) = ui.allocate_exact_size(vec2(MARK_W, size::CONTROL), egui::Sense::hover());
            theme::glyph_sized(ui.painter(), "warning", rect.center(), theme::WARNING, size::BADGE);
            resp.on_hover_text(why);
        }
        if n["s"].as_bool() == Some(true)
            && mark(ui, "Open script", "Has a script. Click to open it", |p, c, ink| theme::glyph_sized(p, "script", c, ink, size::BADGE))
        {
            acts.push(Act::Select(path.to_string()));
            if let (Some(script), Some(root)) = (n["sp"].as_str().filter(|r| r.starts_with("res://") && !r.contains("::")), self.project())
            {
                acts.push(Act::OpenFile(root.join(script.trim_start_matches("res://"))));
            }
        }
        let links: Vec<String> = [("sg", "Signals connected: "), ("gr", "In groups: ")]
            .into_iter()
            .filter_map(|(key, lead)| n[key].as_str().map(|list| format!("{lead}{list}")))
            .collect();
        if !links.is_empty() && mark(ui, "Show links", &links.join("\n"), |p, c, ink| theme::glyph_sized(p, "linked", c, ink, size::BADGE))
        {
            acts.push(Act::Select(path.to_string()));
            acts.push(Act::ShowWiring);
        }
        if n["i"].as_bool() == Some(true) {
            let held = n["ph"].as_bool() == Some(true);
            let tip = if held {
                "Loaded as a placeholder. Click to open the scene it comes from"
            } else {
                "Click to open the scene it comes from"
            };
            let clicked = mark(ui, "Open source scene", tip, |p, c, ink| {
                let ink = if held { theme::TEXT_MUTED } else { ink };
                theme::glyph_sized(p, if held { "dashed" } else { "instance" }, c, ink, size::BADGE)
            });
            if let Some(from) = n["f"].as_str().filter(|_| clicked) {
                acts.push(Act::OpenScene(from.to_string()));
            }
        }
        if n["g"].as_bool() == Some(true) {
            let (rect, resp) = ui.allocate_exact_size(vec2(MARK_W, size::CONTROL), egui::Sense::hover());
            theme::glyph_sized(ui.painter(), "group", rect.center(), theme::TEXT_SECONDARY, size::BADGE);
            resp.on_hover_text("Kept together: a click in the view picks the whole of it");
        }
    }

    fn rename_field(&self, ui: &mut egui::Ui, path: &str, name: &str, acts: &mut Vec<Act>) {
        let id = egui::Id::unique(("rename", path));
        let mut typed = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| name.to_string());
        let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut typed).id(id).desired_width(f32::INFINITY));
        ui.data_mut(|d| d.insert_temp(id, typed.clone()));
        if !r.has_focus() && !r.lost_focus() {
            r.request_focus();
        }
        if r.lost_focus() {
            if theme::enter_ctx(ui.ctx()) && typed != name && !typed.trim().is_empty() {
                acts.push(Act::Call("rename", json!([path, typed.trim()]), Rk::Mut));
            }
            ui.data_mut(|d| d.remove::<String>(id));
            acts.push(Act::EndRename);
        }
    }
}

fn row_id(path: &str) -> egui::Id {
    egui::Id::unique(("scene_node", path))
}

/// The names of the columns, over the rows' own.
fn head(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL), egui::Sense::hover());
    let font = FontId::proportional(crate::theme::text::SMALL);
    let right = rect.right() - 2.0 * size::GAP_S - EYE.x - TYPE_W;
    for (x, name) in [(rect.left() + 2.0 * size::GAP_S + size::ICON, "Name"), (right, "Type")] {
        ui.painter().text(egui::pos2(x, rect.center().y), Align2::LEFT_CENTER, name, font.clone(), theme::TEXT_MUTED);
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/scene_tree/tests.rs"]
mod tests;
