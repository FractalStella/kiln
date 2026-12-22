use super::kinds::{self, Group, Kind};
use super::*;
use crate::ui::window;
use eframe::egui::{Align2, Color32, FontId, Rect, RichText, Stroke, pos2, vec2};
use std::collections::HashMap;

pub(super) fn create(parent: &str, kind: &Kind) -> Act {
    Act::Call("add_kind", json!([parent, kind.class, kinds::node_name(kind), kinds::preset_json(kind)]), Rk::Mut)
}

fn group_order(scene3: bool) -> [Group; 5] {
    if scene3 {
        [Group::World, Group::Shapes, Group::Screen, Group::Logic, Group::Flat]
    } else {
        [Group::Flat, Group::Screen, Group::Logic, Group::World, Group::Shapes]
    }
}

pub(super) fn menu(ui: &mut egui::Ui, parent: &str, scene3: bool, acts: &mut Vec<Act>) -> bool {
    let mut want_all: bool = false;
    for group in group_order(scene3) {
        let (title, tip): (&str, &str) =
            kinds::GROUPS.iter().find(|entry| entry.0 == group).map(|entry| (entry.1, entry.2)).unwrap_or(("", ""));
        crate::theme::kit::menu_button(ui, title, |ui| {
            ui.label(RichText::new(tip).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
            for known in kinds::KINDS.iter().filter(|candidate| candidate.group == group) {
                if crate::theme::btn_any(ui, known.name).on_hover_text(known.blurb).clicked() {
                    acts.push(create(parent, known));
                    ui.close();
                }
            }
        });
    }
    ui.separator();
    if crate::theme::btn(ui, "Search every kind...").clicked() {
        want_all = true;
        ui.close();
    }
    want_all
}

const FAVOURITES: [&str; 12] = [
    "Node",
    "Node2D",
    "Sprite2D",
    "Camera2D",
    "CollisionShape2D",
    "Control",
    "Label",
    "Button",
    "Node3D",
    "MeshInstance3D",
    "Camera3D",
    "DirectionalLight3D",
];

fn chain(tree: &[(String, String, bool)], class: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut cur: String = class.to_string();
    while let Some(entry) = tree.iter().find(|e| e.0 == cur) {
        out.push(entry.0.clone());
        if entry.1.is_empty() {
            break;
        }
        cur = entry.1.clone();
    }
    out.reverse();
    out
}

pub(super) fn first_open(tree: &[(String, String, bool)]) -> std::collections::HashSet<String> {
    std::iter::once("Node".to_string()).chain(tree.iter().filter(|e| e.1 == "Node" && !e.2).map(|e| e.0.clone())).collect()
}

pub(super) fn not_for_games(class: &str) -> bool {
    class.starts_with("Editor")
        || class.starts_with("ScriptEditor")
        || class.starts_with("GridMapEditor")
        || matches!(
            class,
            "MissingNode"
                | "InstancePlaceholder"
                | "FileSystemDock"
                | "ScriptCreateDialog"
                | "OpenXRBindingModifierEditor"
                | "OpenXRInteractionProfileEditorBase"
        )
}

fn create_class(parent: &str, class: &str) -> Act {
    match kinds::KINDS.iter().find(|k| k.class == class && !k.preset.is_empty()) {
        Some(k) => create(parent, k),
        None => Act::Call("add", json!([parent, class, class]), Rk::Mut),
    }
}

fn class_row(
    ui: &mut egui::Ui,
    class: &str,
    instantiable: bool,
    depth: usize,
    has_kids: bool,
    open: bool,
    selected: bool,
) -> (egui::Response, bool) {
    let (rect, response): (Rect, egui::Response) =
        crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 22.0), egui::Sense::click(), "Part");
    let painter: egui::Painter = ui.painter().clone();
    if selected {
        painter.rect_filled(rect, 4.0, theme::ACCENT_FILL);
    } else if response.hovered() {
        painter.rect_filled(rect, 4.0, theme::DOCK);
    }
    let x: f32 = rect.left() + 6.0 + depth as f32 * 16.0;
    let mut arrow_hit: bool = false;
    if has_kids {
        let arrow: Rect = Rect::from_center_size(pos2(x + 6.0, rect.center().y), vec2(16.0, 16.0));
        super::icons::paint(ui.ctx(), &painter, arrow, if open { "GuiTreeArrowDown" } else { "GuiTreeArrowRight" }, theme::TEXT_SECONDARY);
        arrow_hit = response.clicked() && response.interact_pointer_pos().is_some_and(|p| p.x < x + 16.0);
    }
    super::kind_glyphs::paint(
        &painter,
        pos2(x + 28.0, rect.center().y),
        kinds::glyph_of(class),
        if instantiable { kinds::family_color(kinds::family(class)) } else { theme::TEXT_MUTED },
    );
    let colour: Color32 = if selected {
        crate::theme::TEXT
    } else if instantiable {
        theme::TEXT
    } else {
        theme::TEXT_MUTED
    };
    theme::text_fit(
        &painter,
        pos2(x + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        class,
        FontId::proportional(crate::theme::text::BODY),
        colour,
        rect.right() - x - 52.0,
        false,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, class));
    (response, arrow_hit)
}

pub(super) fn window(
    ctx: &egui::Context,
    parent: &str,
    query: &mut String,
    selected: &mut String,
    tree: &[(String, String, bool)],
    recent: &[String],
    customs: &[super::addons::CustomType],
    acts: &mut Vec<Act>,
) -> (bool, Option<String>) {
    let mut close: bool = false;
    let mut created: Option<String> = None;
    let open_id: egui::Id = egui::Id::unique("create_node_open");
    let seeded_id: egui::Id = egui::Id::unique("create_node_open_seeded");
    let mut open: std::collections::HashSet<String> = ctx
        .data_mut(|d| d.get_temp::<std::collections::HashSet<String>>(open_id))
        .unwrap_or_else(|| ["Node".to_string()].into_iter().collect());
    if !tree.is_empty() && !ctx.data_mut(|d| d.get_temp::<bool>(seeded_id).unwrap_or(false)) {
        open.extend(first_open(tree));
        ctx.data_mut(|d| d.insert_temp(seeded_id, true));
    }
    let mut children: HashMap<&str, Vec<&(String, String, bool)>> = HashMap::new();
    let tree: Vec<(String, String, bool)> = tree.iter().filter(|e| !not_for_games(&e.0)).cloned().collect();
    let tree: &[(String, String, bool)] = &tree;
    for entry in tree {
        if !entry.1.is_empty() {
            children.entry(entry.1.as_str()).or_default().push(entry);
        }
    }
    for list in children.values_mut() {
        list.sort_by(|a, b| a.0.cmp(&b.0));
    }
    let info = |class: &str| tree.iter().find(|e| e.0 == class).map(|e| e.2).unwrap_or(true);
    window::Window::new("Create new node").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        theme::dialog_look(ui);
        let screen = ctx.content_rect().size();
        ui.set_width((screen.x - 60.0).min(760.0));
        ui.label(
            RichText::new(format!("Adds a node under {}", if parent == "." { "the root".to_string() } else { parent.to_string() }))
                .color(theme::TEXT_MUTED)
                .size(crate::theme::text::BODY),
        );
        ui.add_space(4.0);
        let height: f32 = (screen.y - 300.0).min(410.0).max(180.0);
        ui.horizontal_top(|ui| {
            ui.set_height(height);
            ui.allocate_ui_with_layout(vec2(190.0, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(190.0);
                theme::section(ui, "Recent");
                if recent.is_empty() {
                    ui.label(RichText::new("Nothing yet").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                }
                for class in recent.iter().take(8) {
                    let (resp, _) = class_row(ui, class, true, 0, false, false, selected == class);
                    if resp.clicked() {
                        *selected = class.clone();
                    }
                    if resp.double_clicked() {
                        created = Some(class.clone());
                    }
                }
                ui.add_space(8.0);
                if !customs.is_empty() {
                    theme::section(ui, "From add-ons");
                    for custom in customs {
                        if crate::theme::btn_any(ui, &custom.name)
                            .on_hover_text(format!("{} with {}", custom.base, custom.script))
                            .clicked()
                        {
                            acts.push(Act::Call("add_custom", json!([parent, custom.base, custom.script, custom.name]), Rk::Mut));
                            close = true;
                        }
                    }
                    ui.add_space(8.0);
                }
                theme::section(ui, "Favorites");
                for class in FAVOURITES {
                    if !tree.iter().any(|e| e.0 == class) {
                        continue;
                    }
                    let (resp, _) = class_row(ui, class, true, 0, false, false, selected == class);
                    if resp.clicked() {
                        *selected = class.to_string();
                    }
                    if resp.double_clicked() {
                        created = Some(class.to_string());
                    }
                }
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                let qr = ui.add(
                    crate::theme::kit::TextEdit::singleline(query)
                        .hint_text("Search nodes: sprite, light, button, timer...")
                        .desired_width(f32::INFINITY),
                );
                theme::autofocus(&qr);
                ui.add_space(4.0);
                egui::ScrollArea::vertical().id_salt("create_node_tree").max_height(height - 30.0).auto_shrink([false, false]).show(
                    ui,
                    |ui| {
                        let needle: String = query.trim().to_lowercase();
                        if needle.is_empty() {
                            fn walk(
                                ui: &mut egui::Ui,
                                class: &str,
                                depth: usize,
                                children: &HashMap<&str, Vec<&(String, String, bool)>>,
                                open: &mut std::collections::HashSet<String>,
                                selected: &mut String,
                                created: &mut Option<String>,
                                info: &dyn Fn(&str) -> bool,
                            ) {
                                let kids = children.get(class);
                                let has: bool = kids.is_some_and(|k| !k.is_empty());
                                let is_open: bool = open.contains(class);
                                let (resp, arrow) = class_row(ui, class, info(class), depth, has, is_open, selected == class);
                                if arrow {
                                    if is_open {
                                        open.remove(class);
                                    } else {
                                        open.insert(class.to_string());
                                    }
                                } else if resp.clicked() {
                                    *selected = class.to_string();
                                }
                                if resp.double_clicked() {
                                    if info(class) {
                                        *created = Some(class.to_string());
                                    } else if has {
                                        if is_open {
                                            open.remove(class);
                                        } else {
                                            open.insert(class.to_string());
                                        }
                                    }
                                }
                                if has && is_open {
                                    for kid in kids.into_iter().flatten() {
                                        walk(ui, &kid.0, depth + 1, children, open, selected, created, info);
                                    }
                                }
                            }
                            walk(ui, "Node", 0, &children, &mut open, selected, &mut created, &info);
                        } else {
                            let mut found: Vec<&(String, String, bool)> =
                                tree.iter().filter(|e| e.2 && e.0.to_lowercase().contains(&needle)).collect();
                            found.sort_by_key(|e| (!e.0.to_lowercase().starts_with(&needle), e.0.len(), e.0.clone()));
                            if found.is_empty() {
                                crate::forge_ui::empty(ui, "plus", "No matching nodes", "Try another word.");
                            }
                            for entry in found.into_iter().take(80) {
                                let (resp, _) = class_row(ui, &entry.0, true, 0, false, false, *selected == entry.0);
                                if resp.clicked() {
                                    *selected = entry.0.clone();
                                }
                                if resp.double_clicked() {
                                    created = Some(entry.0.clone());
                                }
                            }
                        }
                    },
                );
            });
        });
        ui.add_space(6.0);
        egui::Frame::NONE
            .fill(theme::FIELD)
            .stroke(Stroke::new(1.0, theme::CONTROL))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(70.0);
                if selected.is_empty() {
                    ui.label(
                        RichText::new("Pick a node on the left or search. Double click to create it.")
                            .color(theme::TEXT_MUTED)
                            .size(crate::theme::text::BODY),
                    );
                } else {
                    ui.label(RichText::new(selected.as_str()).size(crate::theme::text::HEADING).strong().color(theme::TEXT));
                    ui.label(
                        RichText::new(format!("Inherits: {}", chain(tree, selected).join(" → ")))
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_MUTED),
                    );
                    if let Some(kind) = kinds::KINDS.iter().find(|k| k.class == selected.as_str()) {
                        ui.label(RichText::new(kind.blurb).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                    }
                    if !info(selected) {
                        ui.label(
                            RichText::new("This is an abstract class. Pick one of the nodes under it.")
                                .size(crate::theme::text::BODY)
                                .color(theme::ACCENT),
                        );
                    }
                }
            });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let can: bool = !selected.is_empty() && info(selected);
            if ui
                .add_enabled(
                    can,
                    crate::theme::kit::Button::new(RichText::new("Create").color(crate::theme::TEXT))
                        .fill(theme::ACCENT_FILL)
                        .min_size(vec2(96.0, 30.0)),
                )
                .on_disabled_hover_text("Pick a kind of node first")
                .clicked()
                || (can && theme::enter_ctx(ctx))
            {
                created = Some(selected.clone());
            }
            if ui
                .add_sized(
                    [96.0, 30.0],
                    crate::theme::kit::Button::new("Cancel").wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(96.0, 30.0)),
                )
                .clicked()
                || theme::esc_pressed(ctx)
            {
                close = true;
            }
        });
    });
    if let Some(class) = &created {
        acts.push(create_class(parent, class));
        close = true;
    }
    ctx.data_mut(|d| d.insert_temp(open_id, open));
    (close, created)
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/assets/add_part/tests.rs"]
mod tests;
