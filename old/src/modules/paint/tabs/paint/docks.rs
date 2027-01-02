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

/// Every panel, in the colours of the Docks menu's groups. Fill layer and Layer effects were floating
/// windows; they are panels like the rest. Sliders are a section of Colour, Tool properties
/// and the Library tab are gone (owner 2026-12-16): the brush settings open from the tool bar's brush button and
/// the library is the Brushes dock. A saved layout or workspace that still names them loses them when it is read
/// (`Host::load`, through `Tree::forget_unknown`). Brush settings, Symmetry and Filter are in no family and no
/// template: pop-outs (`ui::dock::popout`) their tool bar button opens, and Filter, there while a filter or
/// adjustment is open. Gradients is a pop-out too while its tab beside Colour is away.
pub(super) const PANELS: [(&str, PanelTab<'static>); 17] = [
    ("colour", tab("paint", "Colour", GROUP_2)),
    (PALETTES, tab("chip", "Palettes", GROUP_2)),
    ("brushes", tab("brush", "Brushes", GROUP_1)),
    ("layers", tab("layers", "Layers", GROUP_6)),
    ("history", tab("history", "History", GROUP_6)),
    ("fill", tab("sliders", "Layer settings", GROUP_6)),
    ("effects", tab("sparkle", "Effects", GROUP_6)),
    ("preview", tab("play", "Game preview", GROUP_5)),
    ("navigator", tab("patterns", "Navigator", GROUP_5)),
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
    &["preview"],
    &[super::quick_panel::PANEL],
    &[super::frames_ui::PANEL],
];

/// Animation stays out of the way (owner, 2026-12-23): no template shows the Frames dock and Show all docks leaves it
/// out; its row in the Docks menu is the one way to open it.
pub(super) const FRAMES: usize = 5;

const COLUMN_W: crate::theme::size::DockSize = crate::theme::size::DOCK_TOOLS;

fn column(nodes: Vec<Node>) -> Node {
    if nodes.len() == 1 {
        return nodes.into_iter().next().unwrap_or(Node::tabs(&[]));
    }
    Node::split(Axis::Column, nodes)
}

/// A tree from left and right columns of families (indices into FAMILIES), floats and the families hidden.
fn layout(left: &[usize], right: &[usize], floats: &[(usize, [f32; 2])], hidden: &[usize]) -> Tree {
    let mut t = Tree::default();
    if !left.is_empty() {
        t.set_edge(Side::Left, column(left.iter().map(|k| family(*k)).collect()), crate::theme::size::DOCK_TOOLS.default);
    }
    if !right.is_empty() {
        t.set_edge(Side::Right, column(right.iter().map(|k| family(*k)).collect()), crate::theme::size::DOCK_SIDE.default);
    }
    for (k, at) in floats {
        t.floats.push(Float { node: family(*k), rect: [at[0], at[1], crate::theme::size::DOCK_TOOLS.default, crate::theme::size::CARD_H] });
    }
    t.hidden = hidden.iter().flat_map(|k| FAMILIES[*k].iter().map(|p| p.to_string())).collect();
    t
}

/// The tabs of the lower dock in the default layout, Layers in front.
const LOWER_TABS: [&str; 6] = ["layers", "brushes", "history", "navigator", "fill", "effects"];

/// One right column of two docks (owner, 2026-12-30: four packed it at 150 %): Colour, and under it everything else
/// as tabs. The Game preview, Quick access and Frames start hidden and come back from the Docks menu.
pub(super) fn default_tree() -> Tree {
    let mut t = Tree::default();
    let dock = column(vec![family(0), Node::tabs(&LOWER_TABS)]);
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

/// How many rows of its list a list dock keeps in view at its least (the squashed Layers and History lists of
/// beta.19 came from docks with no least at all).
const LEAST_LIST_ROWS: f32 = 3.0;
/// Brushes keeps more: fewer than six of some hundreds of brushes is no list to choose from (PA-16).
const LEAST_BRUSH_ROWS: f32 = 6.0;
/// In a column too short for every dock, few brushes in view beat a folded list.
const TIGHT_BRUSH_ROWS: f32 = 3.0;
/// The fixed rows above the Layers list: blend and opacity, then the switches. The actions row is `size::FOOTER`.
const LAYER_CONTROL_ROWS: f32 = 2.0;
/// The History hint above its list, in rows.
const HISTORY_HINT_ROWS: f32 = 1.0;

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
            "preview" => paint.game_preview(ui, self.cx, d),
            "navigator" => paint.navigator_tab(ui, self.cx, d),
            super::frames_ui::PANEL => paint.frames_panel(ui, d),
            _ => {}
        }
    }
    /// The Layer settings tab only for a layer made from settings (fill, correction), Effects only for a layer with an effect on or whose Layer effects
    /// the user opened (owner 2026-12-16): the Layers group keeps room for its tabs' names.
    fn shows(&self, panel: &str) -> bool {
        let layer = self.doc.as_ref().and_then(|d| d.stack.list.get(d.stack.active));
        match panel {
            "fill" => layer.is_some_and(|l| l.fill.is_some() || l.correction.is_some()),
            "effects" => layer.is_some_and(|l| {
                l.rulers.is_none()
                    && l.correction.is_none()
                    && (l.effects.any() || l.effects.wiggle.on || self.paint.docks.effects_for == Some(l.uid))
            }),
            _ => true,
        }
    }
}
