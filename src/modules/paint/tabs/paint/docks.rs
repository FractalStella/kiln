//! Paint's docks on the shared dock host (crate::ui::dock::host) and its saved workspaces (QA-0202). Every tab is
//! its own panel in the dock tree, so any of them can be dragged out, floated, split off or tabbed into another dock.
use super::*;
use crate::theme::{GROUP_1, GROUP_2, GROUP_4, GROUP_5, GROUP_6};
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::popout;
use crate::ui::dock::tree::{Axis, Float, Node, Side, Tree};
use crate::ui::dock::workspace::{Layout, Workspace};

pub(super) const MODULE: &str = "paint";
const PALETTES: &str = "palettes";

const fn tab(glyph: &'static str, name: &'static str, colour: egui::Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}

/// Every panel, in the colours of the Docks menu's groups. Fill layer, Layer effects and Timelapse were floating
/// windows; they are panels like the rest. Sliders are a section of Colour, Tool properties
/// and the Library tab are gone (owner 2026-12-16): the brush settings open from the tool bar's brush button and
/// the library is the Brushes dock. A saved layout or workspace that still names them loses them when it is read
/// (`Host::load`, through `Tree::forget_unknown`). Brush settings, Symmetry and Filter are in no family and no
/// template: pop-outs (`ui::dock::popout`) their tool bar button opens, and Filter, there while a filter or
/// adjustment is open. Gradients is a pop-out too while its tab beside Colour is away.
pub(super) const PANELS: [(&str, PanelTab<'static>); 18] = [
    ("colour", tab("paint", "Colour", GROUP_2)),
    (PALETTES, tab("chip", "Palettes", GROUP_2)),
    ("brushes", tab("brush", "Brushes", GROUP_1)),
    ("layers", tab("layers", "Layers", GROUP_6)),
    ("history", tab("history", "History", GROUP_6)),
    ("fill", tab("sliders", "Layer settings", GROUP_6)),
    ("effects", tab("sparkle", "Effects", GROUP_6)),
    ("preview", tab("play", "Game preview", GROUP_5)),
    ("navigator", tab("patterns", "Navigator", GROUP_5)),
    ("timelapse", tab("animate", "Timelapse", GROUP_5)),
    (super::quick_panel::PANEL, tab("bolt", "Quick access", GROUP_4)),
    (super::frames_ui::PANEL, tab("animate", "Frames", GROUP_5)),
    (super::drops::BRUSH, tab("brush", "Brush settings", GROUP_1)),
    (super::drops::GRADIENT, tab("blend", "Gradients", GROUP_2)),
    (super::drops::SYMMETRY, tab("mirror", "Symmetry", GROUP_5)),
    (super::adjust_panel::PANEL, tab("filter", "Filter", GROUP_6)),
    (super::letters::TEXT, tab("text", "Text settings", GROUP_1)),
    (super::letters::PANELS, tab("columns", "Panel settings", GROUP_1)),
];

/// The Docks menu's rows: each shows or hides a family of panels, its main panel first.
pub(super) const FAMILIES: [&[&str]; 6] = [
    &["colour", PALETTES, super::drops::GRADIENT],
    &["brushes"],
    &["layers", "history", "navigator", "fill", "effects"],
    &["preview", "timelapse"],
    &[super::quick_panel::PANEL],
    &[super::frames_ui::PANEL],
];

/// Families by their index in FAMILIES, for the height shares.
const BRUSHES: usize = 1;
/// Animation stays out of the way (owner, 2026-12-23): no template shows the Frames dock and Show all docks leaves it
/// out; its row in the Docks menu is the one way to open it.
pub(super) const FRAMES: usize = 5;
/// A column's height shares (the rest get 1). In a column too short for all of them the least share folds first
/// (`host::open_order`): Brushes, a click away while Colour and Layers stay open.
const BRUSHES_SHARE: f32 = 0.95;

const COLUMN_W: crate::theme::size::DockSize = crate::theme::size::DOCK_TOOLS;

fn family(k: usize) -> Node {
    Node::tabs(FAMILIES[k])
}

fn column(nodes: Vec<Node>, shares: &[f32]) -> Node {
    if nodes.len() == 1 {
        return nodes.into_iter().next().unwrap_or(Node::tabs(&[]));
    }
    let kids = nodes.into_iter().enumerate().map(|(i, n)| (shares.get(i).copied().unwrap_or(1.0), n)).collect();
    let mut node = Node::Split { axis: Axis::Column, kids };
    if let Node::Split { kids, .. } = &mut node {
        let sum: f32 = kids.iter().map(|k| k.0).sum();
        kids.iter_mut().for_each(|k| k.0 /= sum);
    }
    node
}

/// A tree from left and right columns of families (indices into FAMILIES), floats and the families hidden.
fn layout(left: &[usize], right: &[usize], floats: &[(usize, [f32; 2])], hidden: &[usize]) -> Tree {
    let mut t = Tree::default();
    let share = |k: usize| match k {
        BRUSHES => BRUSHES_SHARE,
        _ => 1.0,
    };
    let shares = |ks: &[usize]| -> Vec<f32> { ks.iter().map(|k| share(*k)).collect() };
    if !left.is_empty() {
        t.set_edge(Side::Left, column(left.iter().map(|k| family(*k)).collect(), &shares(left)), crate::theme::size::DOCK_TOOLS.default);
    }
    if !right.is_empty() {
        t.set_edge(Side::Right, column(right.iter().map(|k| family(*k)).collect(), &shares(right)), crate::theme::size::DOCK_SIDE.default);
    }
    for (k, at) in floats {
        t.floats.push(Float { node: family(*k), rect: [at[0], at[1], crate::theme::size::DOCK_TOOLS.default, crate::theme::size::CARD_H] });
    }
    t.hidden = hidden.iter().flat_map(|k| FAMILIES[*k].iter().map(|p| p.to_string())).collect();
    t
}

/// The tabs of the lower dock in the default layout, Layers in front.
const LOWER_TABS: [&str; 7] = ["layers", "brushes", "history", "navigator", "timelapse", "fill", "effects"];

/// One right column of two docks (owner, 2026-12-30: four packed it at 150 %): Colour, and under it everything else
/// as tabs. The Game preview, Quick access and Frames start hidden and come back from the Docks menu.
pub(super) fn default_tree() -> Tree {
    let mut t = Tree::default();
    let dock = column(vec![family(0), Node::tabs(&LOWER_TABS)], &[1.0, 1.0]);
    t.set_edge(Side::Right, dock, crate::theme::size::DOCK_SIDE.default);
    let hidden = ["preview", FAMILIES[4][0], FAMILIES[FRAMES][0]];
    t.hidden = hidden.iter().map(|p| p.to_string()).collect();
    t
}

fn preset(name: &str, layout: Layout) -> Workspace {
    Workspace { name: name.to_string(), layout }
}

/// The built-in templates. Each is a different way of working, not a variation: where the docks sit, which are
/// shown and which float over the canvas.
pub(super) fn presets() -> Vec<Workspace> {
    let (up, down) = ([80.0, 90.0], [1060.0, 90.0]);
    vec![
        preset("Painting", default_tree()),
        // Pixel art: colour on the left, layers on the right, no brush or preview docks.
        preset("Pixel art", layout(&[0], &[2], &[], &[1, 3, 4, FRAMES])),
        // Focus: no docks at the edges; Colour and Layers float over the canvas, the rest is hidden.
        preset("Focus", layout(&[], &[], &[(0, up), (2, down)], &[1, 3, 4, FRAMES])),
        // Inking: brushes on the left, layers on the right, colour floating over the canvas.
        preset("Inking", layout(&[1], &[2], &[(0, up)], &[3, 4, FRAMES])),
        // Review: only Layers and the preview, layers left and preview right.
        preset("Review", layout(&[2], &[3], &[], &[0, 1, 4, FRAMES])),
        // Canvas only: every dock hidden; the Docks menu brings them back.
        preset("Canvas only", layout(&[], &[], &[], &[0, 1, 2, 3, 4, FRAMES])),
    ]
}

pub(super) fn host(ctx: &egui::Context) -> Host<'static> {
    Host {
        module: MODULE,
        panels: &PANELS,
        column: COLUMN_W,
        row: crate::theme::size::DOCK_BOTTOM,
        // The tool rail at the window edge, one or two columns wide.
        fixed: crate::theme::rail_width(ctx, "paint_tools"),
    }
}

pub(super) fn tree(ctx: &egui::Context) -> Tree {
    host(ctx).load(ctx, default_tree)
}

fn edit(ctx: &egui::Context, f: impl FnOnce(&mut Tree)) {
    let mut t = tree(ctx);
    f(&mut t);
    host::write(ctx, MODULE, &t);
}

/// Puts `panel` back where its family is (as a tab of the family's first shown panel), or on the right when none is.
fn bring_back(t: &mut Tree, panel: &str) {
    let family = FAMILIES.iter().find(|f| f.contains(&panel)).copied().unwrap_or(&[]);
    // The frames are a strip: they go along the bottom.
    let (home, size) = if panel == super::frames_ui::PANEL {
        (Side::Bottom, crate::theme::size::DOCK_BOTTOM.default)
    } else {
        (Side::Right, crate::theme::size::DOCK_SIDE.default)
    };
    t.bring_back(panel, family, home, size);
}

/// A layout kept by an older Kiln has never heard of Palettes: it, Gradients and the Navigator then get their tabs,
/// once. True when the tree changed.
fn settle_new_panels(t: &mut Tree) -> bool {
    if t.knows(PALETTES) {
        return false;
    }
    // The Navigator used to sit hidden with the Game preview; one the user has open stays where they put it.
    if t.hidden.iter().any(|p| p == "navigator") {
        t.hidden.retain(|p| p != "navigator");
        join(t, "navigator", if t.docked("history") { "history" } else { "layers" });
    }
    join(t, PALETTES, "colour");
    if !t.knows(super::drops::GRADIENT) {
        join(t, super::drops::GRADIENT, PALETTES);
    }
    true
}

/// Adds `panel` as the tab after `after`, leaving the tab in front where it is; hidden when `after` is.
fn join(t: &mut Tree, panel: &str, after: &str) {
    if let Some(Node::Tabs { tabs, active, .. }) = t.group_mut(after) {
        let at = tabs.iter().position(|p| p == after).map_or(tabs.len(), |i| i + 1);
        tabs.insert(at, panel.to_string());
        if *active >= at {
            *active += 1;
        }
    } else if t.shown(after) {
        // In a window of its own: nothing can go beside it there.
        bring_back(t, panel);
    } else {
        t.hidden.push(panel.to_string());
    }
}

/// Whether any panel of family `k` shows.
pub(super) fn family_open(ctx: &egui::Context, k: usize) -> bool {
    let t = tree(ctx);
    FAMILIES[k].iter().any(|p| t.shown(p))
}

/// Shows or hides every panel of family `k`.
pub(super) fn set_family(ctx: &egui::Context, k: usize, on: bool) {
    edit(ctx, |t| {
        for p in FAMILIES[k] {
            if on {
                bring_back(t, p);
            } else if t.shown(p) {
                t.hide(p);
            }
        }
        if on && let Some(Node::Tabs { tabs, active, .. }) = t.group_mut(FAMILIES[k][0]) {
            *active = tabs.iter().position(|p| p == FAMILIES[k][0]).unwrap_or(0);
        }
    });
    if on {
        host::opened(ctx, MODULE, &tree(ctx), FAMILIES[k][0]);
    }
}

/// A tab's form: the controls inset like the other docks' bodies.
pub(super) fn dock_form(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE.inner_margin(egui::Margin::same(crate::theme::size::INSET as i8)).show(ui, add);
}

/// A tab with nothing to show: one muted line saying what to do.
pub(super) fn dock_hint(ui: &mut egui::Ui, text: &str) {
    dock_form(ui, |ui| {
        ui.label(egui::RichText::new(text).size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED));
    });
}

/// How many rows of its list a list dock keeps in view at its least (the squashed Layers and History lists of
/// beta.19 came from docks with no least at all).
const LEAST_LIST_ROWS: f32 = 3.0;
/// Brushes keeps more: fewer than six of some hundreds of brushes is no list to choose from (PA-16).
const LEAST_BRUSH_ROWS: f32 = 6.0;
/// In a column too short for every dock, few brushes in view beat a folded list.
const TIGHT_BRUSH_ROWS: f32 = 3.0;
/// The fixed rows above the Layers list: blend and opacity, then the switches.
const LAYER_CONTROL_ROWS: f32 = 2.0;
/// The lines of the Timelapse dock that stay in view at its least.
const TIMELAPSE_ROWS: f32 = 3.0;
/// The History hint above its list, in rows.
const HISTORY_HINT_ROWS: f32 = 1.0;

/// The body the Layers dock needs to show `rows` whole layers, and the Brushes dock to show `rows` whole brushes.
fn layers_body(rows: f32) -> f32 {
    use crate::theme::size;
    (size::ROW + size::GAP_S) * LAYER_CONTROL_ROWS + size::ROW_TALL * rows + size::FOOTER
}
fn brushes_body(rows: f32) -> f32 {
    use crate::theme::size;
    size::HEADER + size::GAP_S + size::ROW_TALL * rows
}

/// What Paint's docks draw: each panel's body.
struct Bodies<'p, 'c, 'g> {
    paint: &'p mut Paint,
    cx: &'c TabCtx<'g>,
    doc: &'p mut Option<Doc>,
}

impl Content for Bodies<'_, '_, '_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        let paint = &mut *self.paint;
        // The colour and the brushes need no canvas; the rest say how to get one.
        match panel {
            "colour" => return paint.colour_dock(ui, self.doc.as_mut()),
            "brushes" => return paint.brush_panel(ui),
            PALETTES => return popout::scrolled(ui, |ui| paint.palettes_panel(ui, self.doc.as_mut())),
            super::quick_panel::PANEL => return paint.quick_panel(ui),
            super::drops::BRUSH => return paint.brush_drop(ui),
            super::adjust_panel::PANEL => return paint.adjust_panel(ui),
            super::drops::GRADIENT => return popout::scrolled(ui, |ui| paint.gradient_drop(ui)),
            super::drops::SYMMETRY => return popout::scrolled(ui, |ui| paint.symmetry_rows(ui)),
            super::letters::TEXT => return popout::scrolled(ui, |ui| paint.text_drop(ui)),
            super::letters::PANELS => return popout::scrolled(ui, |ui| paint.panel_drop(ui)),
            _ => {}
        }
        let Some(d) = self.doc.as_mut() else {
            crate::theme::empty_note(ui, "layers", "No canvas open", "Open a picture or start a new one.");
            return;
        };
        // An open adjustment holds the current layer: switching, adding or undoing under it would lose its preview.
        if paint.live.is_some() && matches!(panel, "layers" | "history" | "fill" | "effects" | super::frames_ui::PANEL) {
            crate::theme::enabled_group(ui, false, "Apply or cancel the open adjustment first", |ui| match panel {
                "layers" => paint.layer_panel(ui, d),
                "history" => paint.history_panel(ui, d),
                "fill" => paint.layer_settings_page(ui, d),
                super::frames_ui::PANEL => paint.frames_panel(ui, d),
                _ => paint.effects_page(ui, d),
            });
            return;
        }
        match panel {
            "layers" => paint.layer_panel(ui, d),
            "history" => paint.history_panel(ui, d),
            "fill" => paint.layer_settings_page(ui, d),
            "effects" => paint.effects_page(ui, d),
            "timelapse" => paint.timelapse_page(ui, d, self.cx),
            "preview" => paint.game_preview(ui, self.cx, d),
            "navigator" => paint.navigator_tab(ui, self.cx, d),
            super::frames_ui::PANEL => paint.frames_panel(ui, d),
            _ => {}
        }
    }
    /// The fixed rows of each list dock plus `LEAST_LIST_ROWS` of its list and its footer: the dock layout never
    /// draws it shorter (`Node::least`), so the lists need no minimum height of their own.
    fn least_body(&self, panel: &str) -> f32 {
        use crate::theme::size;
        match panel {
            "colour" => super::colour_panel::least_body(),
            "layers" => layers_body(LEAST_LIST_ROWS),
            "history" => size::ROW * (HISTORY_HINT_ROWS + LEAST_LIST_ROWS) + size::FOOTER,
            "brushes" => brushes_body(LEAST_BRUSH_ROWS),
            // The canvas name, the record buttons and the frame count, which a header's height cut off.
            "timelapse" => size::ROW * TIMELAPSE_ROWS,
            // The set picker and two rows of buttons.
            super::quick_panel::PANEL => size::HEADER + (size::TOOL_BUTTON + size::GAP_S) * 2.0 + size::INSET * 2.0,
            "navigator" => super::navigator::least_body(),
            super::frames_ui::PANEL => super::frames_ui::least_body(),
            super::drops::BRUSH => super::drops::least_brush_body(),
            super::adjust_panel::PANEL => super::adjust_panel::least_body(),
            _ => host::LEAST_BODY,
        }
    }
    /// The wheel and the brush list give way before a dock folds.
    fn tight_body(&self, panel: &str) -> f32 {
        match panel {
            "colour" => super::colour_panel::tight_body(),
            "brushes" => brushes_body(TIGHT_BRUSH_ROWS),
            _ => self.least_body(panel),
        }
    }
    /// The Layer settings tab only for a layer made from settings (fill, correction), Effects only for a layer with an effect on or whose Layer effects
    /// the user opened (owner 2026-12-16): the Layers group keeps room for its tabs' names.
    fn shows(&self, panel: &str) -> bool {
        let layer = self.doc.as_ref().and_then(|d| d.stack.list.get(d.stack.active));
        match panel {
            "fill" => layer.is_some_and(|l| l.fill.is_some() || l.correction.is_some()),
            "effects" => layer.is_some_and(|l| {
                l.rulers.is_none() && l.correction.is_none() && (l.effects.any() || self.paint.docks.effects_for == Some(l.uid))
            }),
            _ => true,
        }
    }
}

impl Paint {
    pub(super) fn layout_now(&self, ctx: &egui::Context) -> Layout {
        tree(ctx)
    }

    pub(super) fn apply_layout(&mut self, ctx: &egui::Context, layout: &Layout) {
        // A workspace saved before a panel went still names it: the next `Host::load` forgets it.
        host::write(ctx, MODULE, layout);
        if let Some(live) = &mut self.live {
            live.placed = false;
        }
    }

    /// Shows `panel` and brings it to the front at the next frame: back in its dock if hidden, its tab in front and
    /// its dock unfolded. The menu entries and buttons that used to open a floating window call this.
    pub(super) fn show_panel(&mut self, panel: &'static str) {
        self.docks.want_panel = Some(panel);
    }

    fn front(ctx: &egui::Context, panel: &str) {
        edit(ctx, |t| bring_back(t, panel));
        host(ctx).front(ctx, default_tree, panel);
    }

    /// Paint's docks around the canvas; the canvas goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: &mut Option<Doc>, hidden: bool) {
        let ctx = ui.ctx().clone();
        let mut saved = tree(&ctx);
        if settle_new_panels(&mut saved) {
            host::write(&ctx, MODULE, &saved);
        }
        if let Some(p) = self.docks.want_panel.take() {
            Self::front(&ctx, p);
        }
        self.adjust_place(&ctx, doc);
        let mut bodies = Bodies { paint: self, cx, doc };
        let plan = host(&ctx).show(ui, default_tree, hidden, &mut bodies);
        self.adjust_card(&ctx, &plan);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/docks/tests.rs"]
mod tests;
