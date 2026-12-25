//! Pose's panels on the shared dock host: the scene and its settings at the right, the library shelf below.
use super::*;
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{Content, Host};
use crate::ui::dock::tree::{Axis, Node, Side, Tree};
use theme::size;

const OUTLINE: &str = "pose_outline";
pub(super) const PROPERTIES: &str = "pose_properties";
const SHAPE: &str = "pose_shape";
pub(super) const SHOT: &str = "pose_shot";
const POSES: &str = "pose_poses";
const FIGURES: &str = "pose_figures";
const THINGS: &str = "pose_things";
const SETS_TAB: &str = "pose_sets";
const ANIMATION: &str = "pose_animation";

const fn tab(glyph: &'static str, name: &'static str, colour: Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}

const TABS: [(&str, PanelTab<'static>); 9] = [
    (OUTLINE, tab("layers", "Scene", theme::GROUP_2)),
    (PROPERTIES, tab("sliders", "Properties", theme::GROUP_6)),
    (SHAPE, tab("pose", "Shape", theme::GROUP_6)),
    (SHOT, tab("camera", "Shot", theme::GROUP_6)),
    (POSES, tab("pose", "Poses", theme::GROUP_7)),
    (FIGURES, tab("pose", "Figures", theme::GROUP_7)),
    (THINGS, tab("obj", "Props", theme::GROUP_7)),
    (SETS_TAB, tab("box", "Sets", theme::GROUP_7)),
    (ANIMATION, tab("key", "Animation", theme::GROUP_5)),
];
/// The shelf: a header, the row of buttons and one row of picture tiles with their names whole.
const SHELF_H: f32 = size::HEADER + 2.0 * size::INSET + size::CONTROL + 2.0 * size::GAP_M + crate::ui::list_view::PICTURE_TILE.y;
const ROW: size::DockSize = size::DockSize { default: SHELF_H, min: SHELF_H, max: 420.0 };
/// The scene list's share of the right column.
const OUTLINE_SHARE: f32 = 0.35;

fn host(fixed: f32) -> Host<'static> {
    Host { module: "pose", panels: &TABS, column: size::DOCK_MEDIUM, row: ROW, fixed }
}

fn default_tree() -> Tree {
    let mut t = Tree::default();
    let right = vec![(OUTLINE_SHARE, Node::tabs(&[OUTLINE])), (1.0 - OUTLINE_SHARE, Node::tabs(&[PROPERTIES, SHAPE, SHOT]))];
    t.set_edge(Side::Right, Node::Split { axis: Axis::Column, kids: right }, size::DOCK_SIDE.default);
    t.set_edge(Side::Bottom, Node::tabs(&[POSES, FIGURES, THINGS, SETS_TAB, ANIMATION]), ROW.default);
    t
}

const RAIL: &str = "pose_rail";

impl Pose {
    /// The tool column: what a drag on the gizmo does, and two things to do with the picked thing.
    /// Draws it, and returns the width it took.
    pub(super) fn tool_rail(&mut self, ui: &mut egui::Ui) -> f32 {
        let end = self.figure_picked().and(self.joint).filter(|j| ENDS.contains(j));
        let picked = self.picked();
        let mut gizmo = self.gizmo;
        let (mut pin_it, mut floor) = (false, false);
        let width = theme::tool_column(ui, RAIL, |ui, _| {
            for (mode, glyph, title, key, tip) in [
                (2u8, "select", "Select", "", "Hide the arrows and rings"),
                (0, "move", "Move", "W", "Arrows to slide along an axis"),
                (1, "rotate", "Turn", "E", "Rings to turn round an axis; with a joint picked they turn the joint"),
                (3, "scale", "Size", "R", "Squares to stretch along an axis, the middle one for all of it"),
            ] {
                if theme::tool_button(ui, glyph, gizmo == mode, title, key, tip).clicked() {
                    gizmo = mode;
                }
            }
            ui.add_space(theme::size::GAP_M);
            let tip = "This hand or foot stays on this spot while you move the rest of the body";
            pin_it = ui
                .add_enabled(end.is_some(), |ui: &mut egui::Ui| theme::tool_button(ui, "pin", false, "Keep in place", "", tip))
                .on_disabled_hover_text("Pick a hand or a foot first")
                .clicked();
            floor = ui
                .add_enabled(picked.is_some(), |ui: &mut egui::Ui| {
                    theme::tool_button(ui, "align_bottom", false, "To floor", "", "Stand it on the floor")
                })
                .on_disabled_hover_text("Pick something first")
                .clicked();
        });
        self.gizmo = gizmo;
        if pin_it && let (Some(k), Some(j)) = (picked, end) {
            pin(&mut self.sc_mut().props[k], j);
        }
        if floor {
            self.todo.push("floor");
        }
        width
    }
}

struct Panels<'a> {
    pose: &'a mut Pose,
    shared: &'a crate::modules::Shared,
}

impl Content for Panels<'_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        egui::ScrollArea::vertical().id_salt(panel).auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| match panel {
                OUTLINE => self.pose.outline_panel(ui),
                SHAPE => self.pose.shape_panel(ui),
                SHOT => self.pose.shot_panel(ui),
                POSES => self.pose.poses_shelf(ui),
                FIGURES => self.pose.figures_shelf(ui),
                THINGS => self.pose.props_shelf(ui, self.shared),
                SETS_TAB => self.pose.sets_shelf(ui),
                ANIMATION => self.pose.animation_panel(ui),
                _ => self.pose.properties_panel(ui),
            });
        });
    }
}

impl Pose {
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx, rail_w: f32) {
        let host = host(rail_w);
        if let Some(panel) = self.front.take() {
            host.front(ui.ctx(), default_tree, panel);
        }
        host.show(ui, default_tree, false, &mut Panels { pose: self, shared: cx.shared });
    }

    /// The Show menu's panels.
    pub(super) fn panel_rows(&self, ui: &mut egui::Ui) {
        crate::ui::menu::sub(ui, "docks", "Panels", |ui| {
            let home = |t: &Tree, panel: &str| {
                let beside = if [OUTLINE, PROPERTIES, SHAPE, SHOT].contains(&panel) { PROPERTIES } else { POSES };
                let side = if beside == PROPERTIES { Side::Right } else { Side::Bottom };
                if panel != beside && t.docked(beside) {
                    crate::ui::dock::tree::Drop::Into(beside.to_string())
                } else {
                    crate::ui::dock::tree::Drop::Edge(side)
                }
            };
            host(0.0).show_rows(ui, default_tree, home, |_| "");
            ui.separator();
            host(0.0).reset_row(ui, default_tree);
        });
    }
}
