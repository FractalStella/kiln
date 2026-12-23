use super::*;
use crate::theme::{self, size, text};
use crate::ui::dock::{self, PanelSpec, PanelTab, Parts};
use crate::ui::window::StillPanel as _;

pub(super) const TILE: egui::Vec2 = egui::vec2(56.0, 52.0);
const SIDE_W: f32 = 300.0;
const SIDE_MIN_W: f32 = 256.0;
const SIDE_MAX_W: f32 = 420.0;
const OUTLINER_SHARE: f32 = 0.3;
const ENV_SHARE: f32 = 0.34;
const GAME_USE_ROWS: f32 = 4.0;
const CHECK_ROWS: f32 = 3.0;
const COLLECTIONS_SHARE: f32 = 0.6;

const OUTLINER: &[PanelTab<'static>] = &[PanelTab { glyph: "layers", name: "Outliner", colour: theme::GROUP_6 }];
const ENV: &[PanelTab<'static>] = &[PanelTab { glyph: "light", name: "World", colour: theme::GROUP_2 }];
const GAME_USE: &[PanelTab<'static>] = &[PanelTab { glyph: "check", name: "Game use", colour: theme::GROUP_4 }];
const SHELF: &[PanelTab<'static>] = &[
    PanelTab { glyph: "box", name: "Shapes", colour: theme::GROUP_2 },
    PanelTab { glyph: "paint", name: "Textures", colour: theme::GROUP_8 },
];
pub(super) const SIDE_TABS: [SideTab; 4] = [SideTab::Edit, SideTab::Mods, SideTab::Look, SideTab::Scene];

pub(super) fn side_tabs(kind: Kind) -> [PanelTab<'static>; 4] {
    [
        PanelTab { glyph: "obj", name: "Object", colour: theme::GROUP_6 },
        PanelTab { glyph: "effect", name: "Modifiers", colour: theme::GROUP_7 },
        PanelTab { glyph: "paint", name: if kind == Kind::Level { "Texture" } else { "Material" }, colour: theme::GROUP_8 },
        PanelTab { glyph: "world", name: "Scene", colour: theme::GROUP_4 },
    ]
}

pub(super) fn tool_glyph(t: Tool) -> &'static str {
    match t {
        Tool::Select => "select",
        Tool::Block => "cube",
        Tool::Room => "room",
        Tool::Opening | Tool::Hole => "hole",
        Tool::Path | Tool::Extrude => "extrude",
        Tool::Inset => "inset",
        Tool::Bevel => "bevel",
        Tool::Curve => "path",
        Tool::Brush | Tool::Sculpt => "sculpt",
        Tool::LoopCut => "loopcut",
        Tool::Knife => "knife",
        Tool::Subdivide => "subdiv",
        Tool::Merge => "merge",
        Tool::Separate => "separate",
        Tool::Mirror => "mirror",
        Tool::Linked => "linked",
        Tool::Collider => "collider",
        Tool::Fog => "fog",
        Tool::Clip => "clip",
        Tool::Poly => "poly",
        Tool::Scatter => "scatter",
        Tool::Measure => "measure",
        Tool::Annotate | Tool::TexPaint => "brush",
        Tool::Bone | Tool::Weights => "bone",
        Tool::Pose => "pose",
        Tool::Light => "light",
        Tool::Camera => "camera",
        Tool::VPaint => "vcolor",
        Tool::ModelPaint => "paint3d",
    }
}

pub(super) fn grid_label(grid: f32) -> String {
    format!("Grid {} m", trim_number(grid))
}

fn trim_number(v: f32) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn bottom_dock(ctx: &egui::Context, id: &'static str, open_h: f32) -> egui::Panel {
    let panel = egui::Panel::bottom(id).frame(theme::flush_dock());
    if dock::folded(ctx, id) {
        panel.exact_size(dock::folded_height())
    } else {
        panel.resizable(true).default_size(open_h).size_range(dock::folded_height()..=f32::INFINITY)
    }
}

impl BuildTab {
    pub(super) fn tool_column(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let w = 2.0 * size::TOOL_BUTTON + size::GAP_S + 2.0 * size::INSET;
        egui::Panel::left("build_tools")
            .exact_size(w)
            .frame(theme::dock())
            .show(ui, |ui| theme::fixed_panel(ui, |ui| self.tool_panel(ui, scene)));
    }

    pub(super) fn side_column(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        egui::Panel::right("build_side").default_size(SIDE_W).size_range(SIDE_MIN_W..=SIDE_MAX_W).frame(egui::Frame::NONE).show_still(
            ui,
            |ui| {
                let h = ui.available_height();
                let ctx = ui.ctx().clone();
                egui::Panel::top("build_outliner")
                    .frame(theme::flush_dock())
                    .resizable(true)
                    .default_size(h * OUTLINER_SHARE)
                    .size_range(dock::folded_height()..=h)
                    .show_still(ui, |ui| self.outliner_dock(ui, scene, cx));
                if self.kind == Kind::Model {
                    let open = size::HEADER + size::ROW * GAME_USE_ROWS;
                    bottom_dock(&ctx, "build_game_use", open).show(ui, |ui| self.game_use_dock(ui, scene));
                }
                if self.kind == Kind::Level && self.lv.check.open {
                    let open = size::HEADER + size::CONTROL + size::ROW * CHECK_ROWS;
                    bottom_dock(&ctx, "build_check", open).show(ui, |ui| self.checker_dock(ui, scene, cx));
                }
                bottom_dock(&ctx, "build_env", h * ENV_SHARE).show(ui, |ui| self.env_dock(ui, scene, cx));
                egui::CentralPanel::default().frame(theme::flush_dock()).show(ui, |ui| self.props_dock(ui, scene, cx));
            },
        );
    }

    fn outliner_dock(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let spec = PanelSpec { id: "build_outliner", tabs: OUTLINER, active: 0, menu: false, fold: false, control_rows: 1, footer: true };
        let mut q = std::mem::take(&mut self.list_q);
        let needle = q.clone();
        let mut search = |ui: &mut egui::Ui| {
            ui.add_sized(vec2(ui.available_width(), size::CONTROL), crate::theme::kit::TextEdit::search(&mut q, "Find an object"));
        };
        let mut want: Option<&'static str> = None;
        let picked = !self.sel.objs.is_empty();
        let me = std::cell::RefCell::new((&mut *self, &mut *scene, &mut *cx));
        let mut footer = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            crate::ui::menu::icon(ui, "plus", "Add a shape, light or camera at the view centre", |ui| {
                let mut g = me.borrow_mut();
                let (this, scene, cx) = &mut *g;
                this.add_menu_bar(ui, scene, cx);
            });
            if theme::icon_btn_if(ui, picked, "folder", "Move the selection into a collection").clicked() {
                want = Some("collection");
            }
            if theme::icon_btn_if(ui, picked, "duplicate", "Duplicate the selection (Shift+D)").clicked() {
                want = Some("duplicate");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_btn_if(ui, picked, "delete", "Delete the selection (X)").clicked() {
                    want = Some("delete");
                }
            });
        };
        let parts = Parts { controls: Some(&mut search), footer: Some(&mut footer), ..Parts::default() };
        dock::show(ui, &spec, parts, |ui| {
            let mut g = me.borrow_mut();
            let (this, scene, cx) = &mut *g;
            this.list_q = needle;
            let share = if this.kind == Kind::Model && !scene.collections.is_empty() { COLLECTIONS_SHARE } else { 1.0 };
            let h = ui.available_height() * share;
            this.scene_list(ui, scene, h);
            this.collections_list(ui, scene, cx);
        });
        drop(me);
        self.list_q = q;
        match want {
            Some("collection") => self.ask_collection(&ui.ctx().clone()),
            Some("duplicate") => self.obj_op(scene, super::panels::ObjOp::Duplicate),
            Some("delete") => self.obj_op(scene, super::panels::ObjOp::Delete),
            _ => {}
        }
    }

    fn props_dock(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let tabs = side_tabs(self.kind);
        let active = SIDE_TABS.iter().position(|t| *t == self.side).unwrap_or(0);
        let spec = PanelSpec { id: "build_props", tabs: &tabs, active, menu: false, fold: false, control_rows: 0, footer: false };
        let out = dock::show(ui, &spec, Parts::default(), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                inset(ui, |ui| self.side_body(ui, scene, cx));
            });
        });
        if let Some(i) = out.picked {
            self.side = SIDE_TABS[i];
        }
    }

    fn env_dock(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let spec = PanelSpec { id: "build_env", tabs: ENV, active: 0, menu: false, fold: true, control_rows: 0, footer: false };
        dock::show(ui, &spec, Parts::default(), |ui| {
            egui::ScrollArea::vertical().id_salt("build_env_scroll").auto_shrink([false, false]).show(ui, |ui| {
                inset(ui, |ui| self.env_panel(ui, scene, cx));
            });
        });
    }

    fn game_use_dock(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let spec = PanelSpec { id: "build_game_use", tabs: GAME_USE, active: 0, menu: false, fold: true, control_rows: 0, footer: false };
        let tris = self.r.stats.tris;
        let textures: std::collections::HashSet<u32> = scene.materials.iter().filter_map(|m| m.tex).collect();
        dock::show(ui, &spec, Parts::default(), |ui| {
            egui::ScrollArea::vertical().id_salt("build_game_use_scroll").auto_shrink([false, false]).show(ui, |ui| {
                inset(ui, |ui| {
                    fact_row(ui, "Triangles", &tris.to_string());
                    fact_row(ui, "Textures", &textures.len().to_string());
                    ui.add_space(size::GAP_S);
                    self.journey_strip(ui, scene);
                });
            });
        });
    }

    pub(super) fn shelf_dock(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let open = size::HEADER + size::CONTROL + TILE.y + 2.0 * size::INSET + size::GAP_M;
        bottom_dock(&ui.ctx().clone(), "build_strip", open).show(ui, |ui| {
            self.mat_drag = None;
            let spec = PanelSpec {
                id: "build_strip",
                tabs: SHELF,
                active: self.shelf as usize,
                menu: false,
                fold: true,
                control_rows: 1,
                footer: false,
            };
            let mut q = std::mem::take(&mut self.shelf_q);
            let needle = q.clone();
            let hint = if self.shelf == 0 {
                "Click adds it at the view centre. Drag it into the view to place it"
            } else {
                "Click gives the selection this texture. Drag it onto a model (Shift: one face)"
            };
            let mut controls = |ui: &mut egui::Ui| {
                let w = size::CARD_W.min(ui.available_width() / 2.0);
                ui.add_sized(vec2(w, size::CONTROL), crate::theme::kit::TextEdit::search(&mut q, "Search"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(hint).size(text::SMALL).color(theme::TEXT_MUTED)).truncate());
                });
            };
            let parts = Parts { controls: Some(&mut controls), ..Parts::default() };
            let out = dock::show(ui, &spec, parts, |ui| {
                self.shelf_q = needle;
                egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(size::GAP_S);
                    ui.horizontal(|ui| {
                        ui.add_space(size::INSET);
                        if self.shelf == 0 {
                            self.shapes_shelf(ui, scene, cx);
                        } else {
                            self.texture_shelf(ui, scene, cx);
                        }
                    });
                });
            });
            self.shelf_q = q;
            if let Some(i) = out.picked {
                self.shelf = i as u8;
            }
        });
    }

    pub(super) fn shelf_shows(&self, name: &str) -> bool {
        let q = self.shelf_q.trim().to_lowercase();
        q.is_empty() || name.to_lowercase().contains(&q)
    }

    pub(super) fn tool_bar_row(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let badge = PanelTab { glyph: tool_glyph(self.tool), name: self.tool.name(), colour: theme::ACCENT };
        theme::tool_row(ui, "build_tool_options", |ui| {
            dock::tool_bar(ui, badge, false, |ui| self.tool_options(ui, scene), |_| {});
        });
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui, scene: &BuildScene) {
        let step = self.coach(scene);
        let picked = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| self.sel.objs.len() == 1 && o.is_mesh());
        theme::status_bar(
            ui,
            "build",
            |ui| {
                if let Some(o) = picked {
                    theme::fact(
                        ui,
                        "counts",
                        crate::util::text::pl(format!("{}: {} vertices, {} face(s)", o.name, o.mesh.verts.len(), o.mesh.faces.len())),
                    );
                } else {
                    theme::fact(ui, "counts", format!("{} things, {} selected", scene.objects.len(), self.sel.objs.len()));
                }
                if self.iso.is_some() {
                    theme::fact_ink(ui, "alone", "Selection shown alone (/ shows all)", theme::ACCENT);
                }
                if !step.is_empty() {
                    theme::hint(ui, step);
                }
            },
            |ui| {
                let tris = picked.map_or(self.r.stats.tris, |o| o.mesh.tri_count() as u64);
                theme::fact(ui, "tris", format!("{tris} triangles"));
                theme::fact(ui, "snap", if self.snap { "Snap on" } else { "Snap off" });
                theme::fact(ui, "grid", grid_label(scene.grid));
            },
        );
    }
}

fn fact_row(ui: &mut egui::Ui, name: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(size::CONTROL);
        ui.label(egui::RichText::new(name).color(theme::TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).color(theme::TEXT));
        });
    });
}

pub(super) fn inset<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let m = egui::Margin::same(size::INSET as i8);
    egui::Frame::NONE.inner_margin(m).show(ui, add).inner
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/docks/tests.rs"]
mod tests;
