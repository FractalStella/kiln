//! Paint's docks on the shared dock host (crate::ui::dock::host) and its saved workspaces (QA-0202). Every tab is
//! its own panel in the dock tree, so any of them can be dragged out, floated, split off or tabbed into another dock.
use super::*;
use crate::theme::{GROUP_1, GROUP_2, GROUP_3, GROUP_5, GROUP_6};
use crate::ui::dock::PanelTab;
use crate::ui::dock::host::{self, Content, Host};
use crate::ui::dock::tree::{Axis, Drop, Float, Node, Side, Tree};
use crate::ui::dock::workspace::{Layout, Workspace};

pub(super) const MODULE: &str = "paint";

const fn tab(glyph: &'static str, name: &'static str, colour: egui::Color32) -> PanelTab<'static> {
    PanelTab { glyph, name, colour }
}

/// Every panel, in the colours of the Docks menu's groups. Fill layer, Layer effects, Timelapse and Pen pressure were
/// floating windows; they are panels like the rest.
pub(super) const PANELS: [(&str, PanelTab<'static>); 13] = [
    ("colour", tab("paint", "Colour", GROUP_2)),
    ("swatches", tab("grid", "Swatches", GROUP_2)),
    ("sliders", tab("rows", "Sliders", GROUP_2)),
    ("brushes", tab("brush", "Brushes", GROUP_1)),
    ("library", tab("library", "Library", GROUP_1)),
    ("layers", tab("layers", "Layers", GROUP_6)),
    ("history", tab("undo", "History", GROUP_6)),
    ("fill", tab("grid", "Fill layer", GROUP_6)),
    ("effects", tab("sparkle", "Layer effects", GROUP_6)),
    ("preview", tab("play", "Game preview", GROUP_5)),
    ("navigator", tab("patterns", "Navigator", GROUP_5)),
    ("timelapse", tab("animate", "Timelapse", GROUP_5)),
    ("props", tab("gear", "Tool properties", GROUP_3)),
];

/// The Docks menu's rows: each shows or hides a family of panels, its main panel first.
pub(super) const FAMILIES: [&[&str]; 5] = [
    &["props"],
    &["colour", "swatches", "sliders"],
    &["brushes", "library"],
    &["layers", "history", "fill", "effects"],
    &["preview", "navigator", "timelapse"],
];

/// Laptop's right column: Colour, Brushes and Tool properties above, Layers and the Game preview below (mockup Laptop.png).
const LAPTOP_UPPER: [&str; 6] = ["colour", "swatches", "sliders", "brushes", "library", "props"];

const COLUMN_W: crate::theme::size::DockSize = crate::theme::size::DockSize { default: DOCK_W, min: DOCK_MIN_W, max: DOCK_MAX_W };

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
    let shares = |ks: &[usize]| -> Vec<f32> { ks.iter().map(|k| if *k == 3 { 1.6 } else { 1.0 }).collect() };
    if !left.is_empty() {
        t.set_edge(Side::Left, column(left.iter().map(|k| family(*k)).collect(), &shares(left)), DOCK_W);
    }
    if !right.is_empty() {
        t.set_edge(Side::Right, column(right.iter().map(|k| family(*k)).collect(), &shares(right)), DOCK_W);
    }
    for (k, at) in floats {
        t.floats.push(Float { node: family(*k), rect: [at[0], at[1], DOCK_W, crate::theme::size::CARD_H] });
    }
    t.hidden = hidden.iter().flat_map(|k| FAMILIES[*k].iter().map(|p| p.to_string())).collect();
    t
}

/// The mockup's layout (docs/design/paint-ui/redesign/Main.png): Brushes over Tool properties on the left, Colour,
/// Layers and the Game preview on the right.
pub(super) fn default_tree() -> Tree {
    layout(&[2, 0], &[1, 3, 4], &[], &[])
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
        // Pixel art: colour on the left, layers and settings on the right, no brush or preview docks.
        preset("Pixel art", layout(&[1], &[3, 0], &[], &[2, 4])),
        // Focus: no docks at the edges; Colour and Layers float over the canvas, the rest is hidden.
        preset("Focus", layout(&[], &[], &[(1, up), (3, down)], &[0, 2, 4])),
        // Inking: brushes on the left, layers and settings on the right, colour floating over the canvas.
        preset("Inking", layout(&[2], &[3, 0], &[(1, up)], &[4])),
        // Review: only Layers and the preview, layers left and preview right.
        preset("Review", layout(&[3], &[4], &[], &[0, 1, 2])),
        // Canvas only: every dock hidden; the Docks menu brings them back.
        preset("Canvas only", layout(&[], &[], &[], &[0, 1, 2, 3, 4])),
    ]
}

fn host() -> Host<'static> {
    Host {
        module: MODULE,
        panels: &PANELS,
        column: COLUMN_W,
        row: crate::theme::size::DOCK_BOTTOM,
        laptop_upper: &LAPTOP_UPPER,
        fixed: TOOL_COLUMN_W,
    }
}

pub(super) fn tree(ctx: &egui::Context) -> Tree {
    host::read(ctx, MODULE, default_tree)
}

fn edit(ctx: &egui::Context, f: impl FnOnce(&mut Tree)) {
    let mut t = tree(ctx);
    f(&mut t);
    host::write(ctx, MODULE, &t);
}

/// Puts `panel` back where its family is (as a tab of the family's first shown panel), or on the right when none is.
fn bring_back(t: &mut Tree, panel: &str) {
    if t.shown(panel) {
        return;
    }
    let fam = FAMILIES.iter().find(|f| f.contains(&panel)).copied().unwrap_or(&[]);
    let to = match fam.iter().find(|p| **p != panel && t.shown(p)) {
        Some(p) => Drop::Into(p.to_string()),
        None => match t.edge(Side::Right).and_then(|n| n.names().last().cloned()) {
            Some(last) => Drop::Beside(last, Side::Bottom),
            None => Drop::Edge(Side::Right),
        },
    };
    t.take(panel);
    t.put(panel, to, DOCK_W);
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

/// What Paint's docks draw: each panel's body.
struct Bodies<'p, 'c, 'g> {
    paint: &'p mut Paint,
    cx: &'c TabCtx<'g>,
    doc: &'p mut Option<Doc>,
}

impl Content for Bodies<'_, '_, '_> {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        let paint = &mut *self.paint;
        if panel == "props" {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| paint.tool_panel(ui, self.doc.as_mut()));
            return;
        }
        let Some(d) = self.doc.as_mut() else { return };
        match panel {
            "colour" => {
                paint.colour_panel(ui);
                ui.add_space(crate::theme::size::GAP_M);
                paint.palette_row(ui, Some(d), false);
            }
            "swatches" => paint.palette_row(ui, Some(d), true),
            "sliders" => paint.sliders_page(ui),
            "brushes" => paint.brush_panel(ui),
            "library" => paint.library_page(ui),
            "layers" => paint.layer_panel(ui, d),
            "history" => paint.history_panel(ui, d),
            "fill" => paint.fill_page(ui, d),
            "effects" => paint.effects_page(ui, d),
            "preview" => paint.game_preview(ui, self.cx, d),
            "navigator" => paint.navigator_tab(ui, self.cx, d),
            "timelapse" => paint.timelapse_page(ui),
            _ => {}
        }
    }
}

impl Paint {
    pub(super) fn layout_now(&self, ctx: &egui::Context) -> Layout {
        tree(ctx)
    }

    pub(super) fn apply_layout(&mut self, ctx: &egui::Context, layout: &Layout) {
        host::write(ctx, MODULE, layout);
    }

    /// Shows `panel` and brings it to the front at the next frame: back in its dock if hidden, its tab in front and
    /// its dock unfolded. The menu entries and buttons that used to open a floating window call this.
    pub(super) fn show_panel(&mut self, panel: &'static str) {
        self.want_panel = Some(panel);
    }

    fn front(ctx: &egui::Context, panel: &str) {
        edit(ctx, |t| {
            bring_back(t, panel);
            if let Some(Node::Tabs { tabs, active, folded }) = t.group_mut(panel) {
                *active = tabs.iter().position(|p| p == panel).unwrap_or(0);
                *folded = false;
            }
        });
        // In Laptop's derived column the front tab is kept per group.
        let view = tree(ctx).laptop_view(&LAPTOP_UPPER);
        if let Some(Node::Split { kids, .. }) = view.edge(Side::Right) {
            for (_, k) in kids {
                if let Node::Tabs { tabs, .. } = k
                    && let Some(i) = tabs.iter().position(|p| p == panel)
                {
                    crate::ui::dock::set_active(ctx, &format!("{MODULE}:{}", tabs[0]), i);
                }
            }
        }
    }

    /// Paint's docks around the canvas; the canvas goes in what is left.
    pub(super) fn docks_ui(&mut self, ui: &mut egui::Ui, cx: &TabCtx, doc: &mut Option<Doc>, hidden: bool) {
        let ctx = ui.ctx().clone();
        if let Some(p) = self.want_panel.take() {
            Self::front(&ctx, p);
        }
        let mut bodies = Bodies { paint: self, cx, doc };
        host().show(ui, default_tree, hidden, &mut bodies);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/docks/tests.rs"]
mod tests;
