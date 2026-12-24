use super::model_keys::Cmd;
use super::*;
use crate::theme::{self, size};
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Node, Side, Tree};
use crate::ui::dock::{self, PanelTab};

pub(super) const TILE: egui::Vec2 = egui::vec2(56.0, 52.0);
/// Wider, for a texture's name under its picture.
pub(super) const TEXTURE_TILE: egui::Vec2 = egui::vec2(80.0, TILE.y);

const OUTLINER: &str = "outliner";
pub(super) const OBJECT: &str = "object";
pub(super) const MODIFIERS: &str = "modifiers";
/// Material in Model, Texture in Level.
pub(super) const LOOK: &str = "look";
const SCENE: &str = "scene";
const ENV: &str = "env";
const GAME_USE: &str = "game_use";
pub(super) const CHECK: &str = "check";
const SHAPES: &str = "shapes";
pub(super) const GENERATE: &str = "generate";
const TEXTURES: &str = "textures";
pub(super) const UV: &str = "uv";
pub(super) const NODES: &str = "nodes";
pub(super) const HISTORY: &str = "history";
/// Only while animating.
pub(super) const TIMELINE: &str = "timeline";
/// The tabs of the properties dock.
const PROPERTIES: [&str; 4] = [OBJECT, MODIFIERS, LOOK, SCENE];

type Panel = (&'static str, PanelTab<'static>);
const fn panel(id: &'static str, glyph: &'static str, name: &'static str, colour: Color32) -> Panel {
    (id, PanelTab { glyph, name, colour })
}
const OUTLINER_PANEL: Panel = panel(OUTLINER, "layers", "Outliner", theme::GROUP_6);
const OBJECT_PANEL: Panel = panel(OBJECT, "obj", "Properties", theme::GROUP_6);
const MODIFIERS_PANEL: Panel = panel(MODIFIERS, "effect", "Modifiers", theme::GROUP_7);
const SCENE_PANEL: Panel = panel(SCENE, "world", "Scene", theme::GROUP_4);
const ENV_PANEL: Panel = panel(ENV, "light", "World", theme::GROUP_2);
const SHAPES_PANEL: Panel = panel(SHAPES, "box", "Shapes", theme::GROUP_2);
const TEXTURES_PANEL: Panel = panel(TEXTURES, "paint", "Textures", theme::GROUP_8);
const UV_PANEL: Panel = panel(UV, "uv", "UV", theme::GROUP_8);
const NODES_PANEL: Panel = panel(NODES, "nodes", "Nodes", theme::GROUP_7);
const HISTORY_PANEL: Panel = panel(HISTORY, "history", "History", theme::GROUP_6);
/// The timeline is the last: Shape does not have it (`host`).
static MODEL_PANELS: [Panel; 13] = [
    OUTLINER_PANEL,
    OBJECT_PANEL,
    MODIFIERS_PANEL,
    panel(LOOK, "paint", "Material", theme::GROUP_8),
    SCENE_PANEL,
    ENV_PANEL,
    panel(GAME_USE, "check", "Game use", theme::GROUP_4),
    SHAPES_PANEL,
    TEXTURES_PANEL,
    UV_PANEL,
    NODES_PANEL,
    HISTORY_PANEL,
    panel(TIMELINE, "key", "Animation", theme::GROUP_3),
];
static LEVEL_PANELS: [Panel; 13] = [
    OUTLINER_PANEL,
    OBJECT_PANEL,
    MODIFIERS_PANEL,
    panel(LOOK, "paint", "Texture", theme::GROUP_8),
    SCENE_PANEL,
    ENV_PANEL,
    SHAPES_PANEL,
    TEXTURES_PANEL,
    panel(GENERATE, "sparkle", "Generate", theme::GROUP_2),
    panel(CHECK, "check", "Checker", theme::GROUP_4),
    UV_PANEL,
    NODES_PANEL,
    HISTORY_PANEL,
];
/// The tabs of the shelf. Model has the first two.
const SHELF: [&str; 4] = [SHAPES, TEXTURES, GENERATE, CHECK];
/// The drawings, tabs of the shelf too. While one is in front the row is as tall as it goes: in a shelf's height there
/// is nothing to see of them.
const DRAWINGS: [&str; 2] = [UV, NODES];

/// The shelf's body: its search row and one row of tiles.
const SHELF_BODY: f32 = 2.0 * size::INSET + size::CONTROL + size::GAP_S + TILE.y;
/// With its header, and its half of the gap to the view.
const SHELF_ROW: f32 = size::HEADER + SHELF_BODY + size::SPLIT / 2.0;
/// The shelf opens at one row of tiles; the scroll bar says when there are more.
const ROW: size::DockSize = size::DockSize { default: SHELF_ROW, min: SHELF_ROW, max: 420.0 };
/// The row's height while the timeline is in front in it: its bar, the ruler and seven rows of keys.
const TIMELINE_ROW: f32 = size::HEADER + size::BAR + 8.0 * size::ROW + size::GAP_M;
/// The bar, the ruler and three rows of keys.
const LEAST_TIMELINE: f32 = size::BAR + 4.0 * size::ROW;
/// The search row, six things and the footer.
const LEAST_OUTLINER: f32 = size::CONTROL + 2.0 * size::GAP_S + size::ROW * 6.0 + size::FOOTER;
/// The heading, the name, position, rotation and scale: what a selected object shows without scrolling. The "nothing
/// selected" cards fit in it too.
const LEAST_PROPERTIES: f32 = 2.0 * size::INSET + theme::kit::SECTION_ROW + 4.0 * (size::CONTROL + size::GAP_M);
/// How the open docks of the right column share it.
const OUTLINER_SHARE: f32 = 0.5;
const PROPERTIES_SHARE: f32 = 0.5;
const ENV_SHARE: f32 = 0.4;
const GAME_USE_SHARE: f32 = 0.25;
const COLLECTIONS_SHARE: f32 = 0.6;

/// Whose panels: Model's and Level's, and Model's with the timeline while it animates.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Layout {
    kind: Kind,
    animating: bool,
}
impl From<Kind> for Layout {
    fn from(kind: Kind) -> Layout {
        Layout { kind, animating: false }
    }
}
const ANIMATE: Layout = Layout { kind: Kind::Model, animating: true };

/// Model and Level each keep their own layout. Animate has Model's: only the timeline comes and goes.
fn host(layout: impl Into<Layout>) -> Host<'static> {
    let Layout { kind, animating } = layout.into();
    let (module, panels): (_, &'static [Panel]) = match kind {
        Kind::Level => ("level", &LEVEL_PANELS),
        Kind::Model if animating => ("model", &MODEL_PANELS),
        Kind::Model => ("model", &MODEL_PANELS[..MODEL_PANELS.len() - 1]),
    };
    Host { module, panels, column: size::DOCK_MEDIUM, row: ROW, fixed: 0.0 }
}

/// The outliner and the properties at the right with the rarer panels folded under them, the shelf below the view.
fn default_tree(layout: impl Into<Layout>) -> Tree {
    let Layout { kind, animating } = layout.into();
    let shut = |name: &str| Node::Tabs { tabs: vec![name.to_string()], active: 0, folded: true };
    let mut kids =
        vec![(OUTLINER_SHARE, Node::tabs(&[OUTLINER, HISTORY])), (PROPERTIES_SHARE, Node::tabs(&PROPERTIES)), (ENV_SHARE, shut(ENV))];
    let mut t = Tree::default();
    if kind == Kind::Model {
        kids.push((GAME_USE_SHARE, shut(GAME_USE)));
    }
    t.set_edge(Side::Right, Node::Split { axis: Axis::Column, kids }, size::DOCK_SIDE.default);
    // A level starts from its textures.
    let mut active = usize::from(kind == Kind::Level);
    // Its shelf has two tabs more, so the drawings join it when they are opened.
    let mut shelf = if kind == Kind::Level { SHELF.to_vec() } else { [&SHELF[..2], &DRAWINGS].concat() };
    if animating {
        active = shelf.len();
        shelf.push(TIMELINE);
    }
    if kind == Kind::Level {
        t.hidden = DRAWINGS.map(String::from).to_vec();
    }
    let tabs = shelf.iter().map(|p| p.to_string()).collect();
    t.set_edge(Side::Bottom, Node::Tabs { tabs, active, folded: false }, ROW.default);
    t
}

/// Where a hidden panel comes back when the place it had is gone.
fn home(t: &Tree, panel: &str) -> Drop {
    let beside = |family: &[&str]| family.iter().find(|p| **p != panel && t.docked(p)).map(|p| p.to_string());
    if SHELF.contains(&panel) || DRAWINGS.contains(&panel) || panel == TIMELINE {
        return beside(&SHELF).map_or(Drop::Edge(Side::Bottom), Drop::Into);
    }
    if panel == HISTORY && t.docked(OUTLINER) {
        return Drop::Into(OUTLINER.to_string());
    }
    match beside(&PROPERTIES) {
        Some(p) if PROPERTIES.contains(&panel) => Drop::Into(p),
        Some(p) => Drop::beside(&p, if panel == OUTLINER { Side::Top } else { Side::Bottom }),
        None => Drop::Edge(Side::Right),
    }
}

/// A level layout saved before Generate and the Checker were tabs of the shelf gets them once: their buttons in the
/// module bar are gone. Whether it changed.
fn add_shelf_tabs(t: &mut Tree) -> bool {
    if t.shown(GENERATE) || t.hidden.iter().any(|h| h == GENERATE) {
        return false;
    }
    t.hidden.retain(|h| h != CHECK);
    // The tab in front stays there, and a folded shelf stays folded.
    let was = SHELF.iter().find_map(|p| front_beside(t, p));
    for p in [GENERATE, CHECK] {
        t.bring_back(p, &SHELF, Side::Bottom, ROW.default);
    }
    if let Some(was) = was {
        put_in_front(t, was);
    }
    true
}

/// The tab in front of the dock that holds `panel`, and whether that dock is folded.
fn front_beside(t: &mut Tree, panel: &str) -> Option<(String, bool)> {
    match t.group_mut(panel)? {
        Node::Tabs { tabs, active, folded } => tabs.get(*active).map(|front| (front.clone(), *folded)),
        _ => None,
    }
}

fn put_in_front(t: &mut Tree, (front, shut): (String, bool)) {
    if let Some(Node::Tabs { tabs, active, folded }) = t.group_mut(&front) {
        *active = tabs.iter().position(|p| *p == front).unwrap_or(0);
        *folded = shut;
    }
}

/// The height the row below the view gets while a drawing or the timeline is in front there.
fn row_wanted(t: &Tree) -> Option<f32> {
    let below = t.edge(Side::Bottom).map(|n| n.names()).unwrap_or_default();
    let fronts = t.fronts();
    let front = |panels: &[&str]| fronts.iter().any(|p| panels.contains(&p.as_str()) && below.contains(p));
    if front(&DRAWINGS) { Some(ROW.max) } else { front(&[TIMELINE]).then_some(TIMELINE_ROW) }
}

/// Gives the row below the view that height, and its own back after. Whether that changed the layout.
fn make_room(t: &mut Tree) -> bool {
    let wanted = row_wanted(t);
    t.lend(Side::Bottom, wanted)
}

/// `make_room` for a row that may be lent already: from a drawing to the timeline it is given anew, since each has its
/// own height. `lent_for` is the height it was lent; None at the start, when a saved row keeps what the user dragged.
fn lend_row(t: &mut Tree, lent_for: &mut Option<f32>) -> bool {
    let wanted = row_wanted(t);
    let was = std::mem::replace(lent_for, wanted);
    let other = was.is_some() && wanted.is_some() && was != wanted && t.lend(Side::Bottom, None);
    make_room(t) || other
}

/// Where the tab the timeline covered is kept. Beside the layout, so that it outlives a restart as the layout does.
fn covered_id() -> egui::Id {
    egui::Id::unique("model_timeline_covers")
}

/// Shows the timeline in front, and remembers what it covers.
fn bring_timeline(ctx: &egui::Context) {
    let mut tree = host(ANIMATE).load(ctx, || default_tree(Kind::Model));
    if !tree.shown(TIMELINE)
        && let Some(was) = SHELF.iter().chain(&DRAWINGS).find_map(|p| front_beside(&mut tree, p))
    {
        ctx.data_mut(|d| d.insert_persisted(covered_id(), was));
    }
    host(ANIMATE).bring(ctx, || default_tree(ANIMATE), TIMELINE, |t| home(t, TIMELINE));
}

/// Takes the timeline away: Shape does not have it. The tab it covered is in front again, unless the user has picked
/// another meanwhile.
fn put_timeline_away(ctx: &egui::Context) {
    let module = host(ANIMATE).module;
    let mut tree = host::read(ctx, module, || default_tree(Kind::Model));
    if !tree.shown(TIMELINE) {
        return;
    }
    let was = ctx.data_mut(|d| d.get_persisted::<(String, bool)>(covered_id()));
    let beside = tree.group_mut(TIMELINE).map(|g| g.names()).unwrap_or_default();
    let front = front_beside(&mut tree, TIMELINE).and_then(|now| if now.0 == TIMELINE { was } else { Some(now) });
    let front = front.filter(|f| beside.contains(&f.0));
    host(ANIMATE).put_away(ctx, || default_tree(ANIMATE), TIMELINE);
    if let Some(front) = front {
        let mut tree = host(ANIMATE).load(ctx, || default_tree(ANIMATE));
        put_in_front(&mut tree, front);
        host::write(ctx, module, &tree);
    }
}

fn least_body(panel: &str) -> f32 {
    match panel {
        OUTLINER => LEAST_OUTLINER,
        SHAPES | TEXTURES | GENERATE | CHECK | UV | NODES => SHELF_BODY,
        TIMELINE => LEAST_TIMELINE,
        p if PROPERTIES.contains(&p) => LEAST_PROPERTIES,
        _ => host::LEAST_BODY,
    }
}

fn tip(panel: &str) -> &'static str {
    match panel {
        OUTLINER => "Everything in the scene",
        OBJECT => "The settings of what is selected",
        MODIFIERS => "Changes that keep the original shape",
        LOOK => "The settings of the picked material",
        SCENE => "What belongs to the whole scene",
        ENV => "The sky, sun and fog",
        GAME_USE => "Whether the model is ready for a game",
        CHECK => "Finds problems in the level (F7)",
        GENERATE => "Builds dungeons, caves, mazes and arenas from a seed",
        SHAPES => "Shapes and lights to add",
        TEXTURES => "Materials and textures to put on a model",
        UV => "Lays the faces out on the texture by hand (Shift+U)",
        NODES => "The nodes of a material or of a modifier",
        HISTORY => "Every step you can go back to",
        TIMELINE => "The clips, their keys and curves, and playing them",
        _ => "",
    }
}

pub(super) fn tool_glyph(t: Tool) -> &'static str {
    match t {
        Tool::Select => "select",
        Tool::Block => "cube",
        Tool::Room => "room",
        Tool::Opening => "door",
        Tool::Hole => "hole",
        Tool::Path => "corridor",
        Tool::Extrude => "extrude",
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
        Tool::Annotate => "pen",
        Tool::TexPaint => "brush",
        Tool::Bone => "bone",
        Tool::Weights => "weights",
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

/// The panels' bodies, with what they work on.
struct Panels<'a, 'c> {
    tab: &'a mut BuildTab,
    scene: &'a mut BuildScene,
    cx: &'a mut TabCtx<'c>,
}

impl Content for Panels<'_, '_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        let Panels { tab, scene, cx } = self;
        match panel {
            OUTLINER => tab.outliner_panel(ui, scene, cx),
            SHAPES | TEXTURES => inset(ui, |ui| tab.shelf_panel(ui, scene, cx, panel)),
            GENERATE => inset(ui, |ui| tab.generator_panel(ui, scene)),
            CHECK => inset(ui, |ui| tab.checker_panel(ui, scene, cx)),
            UV => tab.uv_panel_body(ui, scene, cx),
            NODES => tab.nodes_panel(ui, scene, cx.shared),
            HISTORY => {
                if tab.history_panel(ui, scene) && tab.animating {
                    tab.animate_went_back(scene);
                }
            }
            TIMELINE => tab.timeline_panel(ui, scene),
            _ => {
                egui::ScrollArea::vertical().id_salt(("build_panel", panel)).auto_shrink([false, false]).show(ui, |ui| {
                    inset(ui, |ui| match panel {
                        MODIFIERS => tab.modifiers_panel(ui, scene),
                        LOOK => tab.look_body(ui, scene, cx),
                        SCENE => tab.scene_body(ui, scene, cx),
                        ENV => tab.env_panel(ui, scene, cx),
                        GAME_USE => tab.game_use_panel(ui, scene),
                        _ => tab.object_body(ui, scene, cx),
                    });
                });
            }
        }
    }
    fn least_body(&self, panel: &str) -> f32 {
        least_body(panel)
    }
    fn hides(&self, side: Side) -> bool {
        // N hides the columns; the shelf stays.
        self.tab.hide_side && side.upright()
    }
}

impl BuildTab {
    fn layout(&self) -> Layout {
        Layout { kind: self.kind, animating: self.animating }
    }

    /// The panels around the view, which goes in what is left. Playing hides them all.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let (ctx, kind, layout) = (ui.ctx().clone(), self.kind, self.layout());
        let playing = self.lv.play.is_some();
        if !playing {
            self.mat_drag = None;
        }
        if kind == Kind::Level {
            let mut tree = host(layout).load(&ctx, || default_tree(layout));
            if add_shelf_tabs(&mut tree) {
                host::write(&ctx, host(layout).module, &tree);
            }
        }
        if kind == Kind::Model && !self.animating {
            put_timeline_away(&ctx);
        }
        let columns = self.in_columns(&ctx);
        if let Some(p) = self.want_panel.take() {
            if p == TIMELINE {
                bring_timeline(&ctx);
            } else {
                host(layout).bring(&ctx, || default_tree(layout), p, |t| home(t, p));
            }
        }
        if std::mem::take(&mut self.leave_uv) && host(layout).load(&ctx, || default_tree(layout)).fronts().iter().any(|p| p == UV) {
            host(layout).put_away(&ctx, || default_tree(layout), UV);
        }
        if let Some(p) = self.flip_panel.take() {
            let shown = host(layout).flip(&ctx, || default_tree(layout), p, |t| home(t, p));
            // Its key brings it into sight, also when it stands in a column that N hides.
            let t = host(layout).load(&ctx, || default_tree(layout));
            if shown && [Side::Left, Side::Right].iter().filter_map(|s| t.edge(*s)).any(|n| n.names().iter().any(|n| n == p)) {
                self.hide_side = false;
            }
        }
        let mut tree = host(layout).load(&ctx, || default_tree(layout));
        if lend_row(&mut tree, &mut self.row_for) {
            host::write(&ctx, host(layout).module, &tree);
        }
        (self.uv.shown, self.uv.canvas) = (false, Rect::NOTHING);
        host(layout).show(ui, || default_tree(layout), playing, &mut Panels { tab: self, scene, cx });
        if !self.uv.shown {
            self.uv_let_go(scene);
        }
        self.material_nodes_settle(&ctx, scene, cx.shared);
        self.geometry_nodes_settle(&ctx, scene);
        if self.in_columns(&ctx) > columns {
            self.hide_side = false;
        }
        // The leak's line stays in the view only while the Checker does.
        if !self.checker_in_front(&ctx) {
            self.lv.check.leak.clear();
            self.lv.check.fresh = false;
        }
    }

    /// How many panels stand in the columns: one more while they are hidden (N) must bring them back into sight.
    fn in_columns(&self, ctx: &egui::Context) -> usize {
        let t = host(self.layout()).load(ctx, || default_tree(self.layout()));
        [Side::Left, Side::Right].iter().filter_map(|s| t.edge(*s)).map(|n| n.names().len()).sum()
    }

    /// Whether the Checker is the tab in front wherever it is.
    fn checker_in_front(&self, ctx: &egui::Context) -> bool {
        host(self.layout()).load(ctx, || default_tree(self.layout())).fronts().iter().any(|p| p == CHECK)
    }

    /// The ☰ menu's list of panels.
    pub(super) fn panel_rows(&mut self, ui: &mut egui::Ui) {
        let layout = self.layout();
        let ctx = ui.ctx().clone();
        let columns = self.in_columns(&ctx);
        crate::ui::menu::sub(ui, "docks", "Panels", |ui| {
            host(layout).show_rows(ui, || default_tree(layout), home, tip);
            ui.separator();
            host(layout).reset_row(ui, || default_tree(layout));
        });
        if self.in_columns(&ctx) > columns {
            self.hide_side = false;
        }
    }

    fn outliner_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let picked = !self.sel.objs.is_empty();
        theme::edge_bar(ui, "build_outliner_foot", false, |ui| {
            theme::inset_row().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = size::GAP_S;
                    let add = theme::icon_btn(ui, "plus", "Add a shape, light or camera");
                    crate::ui::menu::card(ui, &add, |ui| self.add_rows(ui, scene, cx));
                    if self.kind == Kind::Model
                        && theme::icon_btn_if(ui, picked, "folder", "Move the selection into a collection (M)").clicked()
                    {
                        self.ask_collection(scene);
                    }
                    if theme::icon_btn_if(ui, picked, "duplicate", "Duplicate the selection (Shift+D)").clicked() {
                        self.exec_outside(Cmd::Duplicate, scene, cx, &ui.ctx().clone());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::icon_btn_if(ui, picked, "delete", "Delete the selection (X)").clicked() {
                            self.exec(Cmd::DeleteNow, scene, cx, &ui.ctx().clone());
                        }
                    });
                });
            });
        });
        theme::inset_row().show(ui, |ui| {
            ui.add_sized(vec2(ui.available_width(), size::CONTROL), theme::kit::TextEdit::search(&mut self.list_q, "Find an object"));
        });
        let share = if self.kind == Kind::Model && !scene.collections.is_empty() { COLLECTIONS_SHARE } else { 1.0 };
        let h = ui.available_height() * share;
        self.scene_list(ui, scene, cx, h);
        self.collections_list(ui, scene, cx);
    }

    fn game_use_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let textures: std::collections::HashSet<u32> = scene.materials.iter().filter_map(|m| m.tex).collect();
        fact_row(ui, "Triangles", &self.r.stats.tris.to_string());
        fact_row(ui, "Textures", &textures.len().to_string());
        ui.add_space(size::GAP_S);
        self.journey_strip(ui, scene);
    }

    /// The tiles of `panel` in rows that wrap, so none is cut at the side and the wheel scrolls them.
    fn shelf_panel(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx, panel: &str) {
        ui.horizontal_wrapped(|ui| {
            let w = size::CARD_W.min(ui.available_width() / 2.0);
            ui.add_sized(vec2(w, size::CONTROL), theme::kit::TextEdit::search(&mut self.shelf_q, "Search"));
            if panel == TEXTURES && self.kind == Kind::Level {
                self.shelf_filter_ui(ui, scene);
            }
        });
        egui::ScrollArea::vertical().id_salt(("build_shelf", panel)).auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                // Rows far enough apart that the next one does not show as a sliver.
                ui.spacing_mut().item_spacing = vec2(size::GAP_S, 2.0 * size::INSET);
                if panel == SHAPES {
                    self.shapes_shelf(ui, scene, cx);
                } else {
                    self.texture_shelf(ui, scene, cx);
                }
            });
        });
    }

    pub(super) fn shelf_shows(&self, name: &str) -> bool {
        let q = self.shelf_q.trim().to_lowercase();
        q.is_empty() || name.to_lowercase().contains(&q)
    }

    pub(super) fn tool_badge(&self) -> PanelTab<'static> {
        // The one the tool column lights: with the gizmo shown that is Move, Rotate or Scale, not Select.
        let gizmo = (self.tool == Tool::Select && (!self.select_only || self.animating))
            .then(|| super::model_bar::GIZMOS.iter().find(|g| g.0 == self.gizmo_mode))
            .flatten();
        let (glyph, name) = gizmo.map_or((tool_glyph(self.tool), self.tool.name()), |g| (g.1, g.2));
        PanelTab { glyph, name, colour: theme::ACCENT }
    }

    pub(super) fn tool_bar_row(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let badge = self.tool_badge();
        theme::tool_row(ui, "build_tool_options", |ui| {
            dock::tool_bar(ui, badge, false, |ui| self.tool_options(ui, scene), |_| {});
        });
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui, scene: &BuildScene) {
        let step = self.uv_hint(ui.ctx()).unwrap_or_else(|| self.coach(scene).to_string());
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
                let problems = self.lv.check.items.iter().filter(|p| p.level > 0).count();
                if problems > 0 {
                    theme::fact_ink(ui, "problems", format!("{problems} to check (F7)"), theme::WARNING);
                }
                if self.iso.is_some() {
                    theme::fact_ink(ui, "alone", "Selection shown alone (/ shows all)", theme::ACCENT);
                }
                if !step.is_empty() {
                    theme::hint(ui, &step);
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
