//! Paint's docks on the shared adaptive host (crate::ui::dock::adaptive) and its saved workspaces (QA-0202).
use super::*;
use crate::ui::dock::adaptive::{self, Need, Plan, Side};
use crate::ui::dock::workspace::{Layout, Place, Workspace};

pub(super) const MODULE: &str = "paint";
/// The docks that share the column: Colour, Brushes, Layers and Game preview. Tool properties (`PROPS`) is its own.
pub(super) const COLUMN: usize = 4;
pub(super) const PROPS: usize = 4;
/// Tabs that were floating windows: Fill layer and Layer effects in the Layers dock, Timelapse in the Game preview
/// dock, Pen pressure in Tool properties.
pub(super) const PREVIEW: usize = 3;
pub(super) const FILL_TAB: usize = 2;
pub(super) const EFFECTS_TAB: usize = 3;
pub(super) const TIMELAPSE_TAB: usize = 2;
pub(super) const PEN_TAB: usize = 1;
const PANELS: [&str; 5] = ["colour", "brushes", "layers", "preview", "props"];
pub(super) const FOLD_IDS: [&str; 5] =
    ["paint_colour_dock", "paint_brushes_dock", "paint_layers_dock", "paint_preview_dock", "paint_tool_props"];
/// The floating card of each tab when the docks close to icon strips: one per dock and tab.
const CARD_IDS: [[&str; 4]; 5] = [
    ["paint_colour_dock", "paint_swatches_card", "paint_sliders_card", ""],
    ["paint_brushes_dock", "paint_library_card", "", ""],
    ["paint_layers_dock", "paint_history_card", "paint_fill_card", "paint_effects_card"],
    ["paint_preview_dock", "paint_navigator_card_dock", "paint_timelapse_card", ""],
    ["paint_tool_props", "paint_pen_card", "", ""],
];

pub(super) fn float_id() -> egui::Id {
    egui::Id::unique("paint_dock_float")
}

/// Where each tab floats (top-left) as its own dock, or None while it sits in its dock: one slot per (dock, tab).
pub(super) type Floats = [Option<[f32; 2]>; FLOAT_SLOTS];

/// The most tabs a dock has (Layers: four).
const MAX_TABS: usize = 4;

pub(super) const FLOAT_SLOTS: usize = (PROPS + 1) * MAX_TABS;

pub(super) fn fkey(k: usize, t: usize) -> usize {
    k * MAX_TABS + t
}

const FLOAT_IDS: [[&str; MAX_TABS]; PROPS + 1] = [
    ["paint_float_0_0", "paint_float_0_1", "paint_float_0_2", "paint_float_0_3"],
    ["paint_float_1_0", "paint_float_1_1", "paint_float_1_2", "paint_float_1_3"],
    ["paint_float_2_0", "paint_float_2_1", "paint_float_2_2", "paint_float_2_3"],
    ["paint_float_3_0", "paint_float_3_1", "paint_float_3_2", "paint_float_3_3"],
    ["paint_float_4_0", "paint_float_4_1", "paint_float_4_2", "paint_float_4_3"],
];

pub(super) fn read_floats(ctx: &egui::Context) -> Floats {
    ctx.data_mut(|m| *m.get_persisted_mut_or(float_id(), [None; FLOAT_SLOTS]))
}

/// The Tool properties tabs still in their dock: the ones not floating as docks of their own.
pub(super) fn props_kept(ctx: &egui::Context) -> Vec<usize> {
    let floats = read_floats(ctx);
    (0..DOCK_TABS[PROPS].len()).filter(|t| floats[fkey(PROPS, *t)].is_none()).collect()
}

/// What a floating dock asks for this frame.
#[derive(Default)]
pub(super) struct FloatOut {
    pub moved: Option<[f32; 2]>,
    /// Dock it back into the left (true) or right (false) column.
    pub dock_to: Option<bool>,
    pub hide: bool,
}

pub(super) fn lay_id() -> egui::Id {
    egui::Id::unique("paint_dock_layout")
}

pub(super) type DockLay = ([usize; COLUMN], [bool; COLUMN]);

pub(super) fn read_lay(ctx: &egui::Context) -> DockLay {
    // The mockup's layout (docs/design/paint-ui/redesign/Main.png): Brushes on the left, the rest on the right.
    ctx.data_mut(|m| *m.get_persisted_mut_or(lay_id(), ([0, 1, 2, 3], [false, true, false, false])))
}

/// One panel of a template: (panel, left, open, floating top-left, folded).
type Spot = (usize, bool, bool, Option<[f32; 2]>, bool);

fn preset(name: &str, places: [Spot; 5]) -> Workspace {
    let places =
        places.iter().map(|&(k, left, open, float, folded)| Place { panel: PANELS[k].to_string(), left, open, folded, float }).collect();
    Workspace { name: name.to_string(), layout: Layout { places } }
}

/// The built-in templates. Each is a different way of working, not a variation: where the docks sit, which are shown,
/// which float over the canvas and which are folded to their header (0 Colour, 1 Brushes, 2 Layers, 3 Preview, 4 Tool properties).
pub(super) fn presets() -> Vec<Workspace> {
    let (up, down) = (Some([80.0, 90.0]), Some([1060.0, 90.0]));
    vec![
        // The mockup: brushes on the left, everything else in one column on the right.
        preset(
            "Painting",
            [
                (1, true, true, None, false),
                (0, false, true, None, false),
                (2, false, true, None, false),
                (3, false, true, None, false),
                (4, false, true, None, false),
            ],
        ),
        // Pixel art: colour on the left, layers and settings on the right, no brush or preview docks.
        preset(
            "Pixel art",
            [
                (0, true, true, None, false),
                (2, false, true, None, false),
                (1, false, false, None, false),
                (3, false, false, None, false),
                (4, false, true, None, false),
            ],
        ),
        // Focus: no docks at the edges; Colour and Layers float over the canvas, the rest is hidden.
        preset(
            "Focus",
            [
                (0, false, true, up, false),
                (2, false, true, down, false),
                (1, false, false, None, false),
                (3, false, false, None, false),
                (4, false, false, None, false),
            ],
        ),
        // Inking: brushes on the left, layers on the right, colour floating over the canvas.
        preset(
            "Inking",
            [
                (1, true, true, None, false),
                (2, false, true, None, false),
                (0, false, true, up, false),
                (3, false, false, None, false),
                (4, false, true, None, false),
            ],
        ),
        // Review: only Layers and the preview docks (layers left and preview right when there is room); the painting docks are away.
        preset(
            "Review",
            [
                (2, true, true, None, false),
                (3, false, true, None, false),
                (0, false, false, None, false),
                (1, false, false, None, false),
                (4, false, false, None, false),
            ],
        ),
        // Canvas only: every dock hidden; the Docks menu brings one back.
        preset(
            "Canvas only",
            [
                (0, false, false, None, false),
                (1, false, false, None, false),
                (2, false, false, None, false),
                (3, false, false, None, false),
                (4, false, false, None, false),
            ],
        ),
    ]
}

/// The panels of one side in the order they show: the column's docks, then Tool properties on the right.
fn side_panels(lay: &DockLay, open: &[bool; 5], left: bool) -> Vec<usize> {
    let mut out: Vec<usize> = lay.0.iter().copied().filter(|k| open[*k] && lay.1[*k] == left).collect();
    if open[PROPS] && props_left(lay, open) == left {
        out.push(PROPS);
    }
    out
}

/// Laptop has no left dock: every open panel is a tab of the right dock, so the left column's panels move there.
pub(super) fn stacked(lay: DockLay, laptop: bool) -> DockLay {
    if laptop { (lay.0, [false; COLUMN]) } else { lay }
}

/// Whether the docks are laid out for Laptop (the last frame's layout).
pub(super) fn laptop(ctx: &egui::Context) -> bool {
    adaptive::last(ctx, MODULE) == Some(adaptive::Fit::Laptop)
}

/// Tool properties joins the left column when that column has a dock (mockup Main: Brush settings under Brushes),
/// else it goes on the right.
pub(super) fn props_left(lay: &DockLay, open: &[bool; 5]) -> bool {
    lay.0.iter().any(|k| open[*k] && lay.1[*k])
}

/// Laptop's right column: the tabs of Colour, Brushes and Tool properties (the upper dock) and the rest (the lower).
pub(super) fn split_pages(ps: &[(usize, usize)]) -> (Vec<(usize, usize)>, Vec<(usize, usize)>) {
    ps.iter().copied().partition(|(k, _)| *k == 0 || *k == 1 || *k == PROPS)
}

/// Every tab of the docks `ks`, as (dock, tab) pairs, for the tabbed dock and the icon strips.
pub(super) fn pages(ks: &[usize]) -> Vec<(usize, usize)> {
    ks.iter().flat_map(|&k| (0..DOCK_TABS[k].len()).map(move |t| (k, t))).collect()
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

fn panel_w(ui: &egui::Ui, id: &str) -> f32 {
    egui::PanelState::load(ui, ui.scope_id().with_salt(egui::IdSalt::new(id))).map_or(DOCK_W, |s| s.size().x)
}

impl Paint {
    pub(super) fn open_flags(&self) -> [bool; 5] {
        [self.colour_open, self.brushes_open, self.layers_open, self.preview_open, self.props_open]
    }

    pub(super) fn layout_now(&self, ctx: &egui::Context) -> Layout {
        let lay = read_lay(ctx);
        let open = self.open_flags();
        let place = |k: usize| Place {
            panel: PANELS[k].to_string(),
            left: k < COLUMN && lay.1[k],
            open: open[k],
            folded: crate::ui::dock::folded(ctx, FOLD_IDS[k]),
            float: read_floats(ctx)[fkey(k, 0)],
        };
        Layout { places: lay.0.iter().copied().chain([PROPS]).map(place).collect() }
    }

    pub(super) fn apply_layout(&mut self, ctx: &egui::Context, layout: &Layout) {
        let mut lay = read_lay(ctx);
        let mut open = self.open_flags();
        // A template starts clean: tabs pulled out by hand go back to their docks.
        let mut floats: Floats = [None; FLOAT_SLOTS];
        let order: Vec<usize> =
            layout.places.iter().filter_map(|p| PANELS.iter().position(|n| *n == p.panel)).filter(|k| *k < COLUMN).collect();
        let mut seen: Vec<usize> = Vec::new();
        for k in order.into_iter().chain(lay.0) {
            if !seen.contains(&k) {
                seen.push(k);
            }
        }
        lay.0 = std::array::from_fn(|i| seen[i]);
        for (k, name) in PANELS.iter().enumerate() {
            if let Some(p) = layout.place(name) {
                open[k] = p.open;
                for t in 0..DOCK_TABS[k].len() {
                    floats[fkey(k, t)] = p.float;
                }
                if k < COLUMN {
                    lay.1[k] = p.left;
                    crate::ui::dock::set_folded(ctx, FOLD_IDS[k], p.folded);
                }
            }
        }
        [self.colour_open, self.brushes_open, self.layers_open, self.preview_open, self.props_open] = open;
        ctx.data_mut(|m| {
            m.insert_persisted(lay_id(), lay);
            m.insert_persisted(float_id(), floats);
        });
    }

    /// Where the docks go this frame: the shared plan for the room `width` leaves.
    pub(super) fn dock_plan(&self, ui: &egui::Ui, width: f32, has_doc: bool, hidden: bool) -> Plan {
        let ctx = ui.ctx();
        let fit = adaptive::fit(ctx, MODULE, width);
        let lay = stacked(read_lay(ctx), fit == adaptive::Fit::Laptop);
        let open = self.open_flags();
        let left = side_panels(&lay, &open, true);
        let right = side_panels(&lay, &open, false);
        let column = right.iter().any(|k| *k < COLUMN).then(|| panel_w(ui, "paint_layers")).unwrap_or(0.0);
        // On the left, Tool properties is stacked in the column and adds no width.
        // Laptop stacks Tool properties in the right dock as a tab: it adds no width of its own (mockup Laptop.png).
        let tabbed = fit == adaptive::Fit::Laptop;
        let props = if open[PROPS] && !props_left(&lay, &open) && !tabbed { panel_w(ui, "paint_tool_props") } else { 0.0 };
        let need = Need {
            width,
            fixed: if hidden { 0.0 } else { TOOL_COLUMN_W },
            left: (has_doc && !left.is_empty()).then(|| panel_w(ui, "paint_docks_left")),
            right: (has_doc && !right.is_empty()).then_some(column + props),
        };
        adaptive::plan(fit, need, hidden)
    }

    /// Shows tab `tab` of dock `k` and brings it to the front: opens and unfolds the dock, makes the tab current and,
    /// when the docks are closed to icon strips or one tabbed dock, opens that tab there. The menu entries and
    /// buttons that used to open a floating window call this.
    pub(super) fn show_dock_tab(&mut self, ctx: &egui::Context, k: usize, tab: usize) {
        let mut open = self.open_flags();
        open[k] = true;
        [self.colour_open, self.brushes_open, self.layers_open, self.preview_open, self.props_open] = open;
        crate::ui::dock::set_active(ctx, FOLD_IDS[k], tab);
        crate::ui::dock::set_folded(ctx, FOLD_IDS[k], false);
        let lay = stacked(read_lay(ctx), laptop(ctx));
        let left = k < COLUMN && lay.1[k];
        let Some(i) = pages(&side_panels(&lay, &open, left)).iter().position(|p| *p == (k, tab)) else { return };
        crate::ui::dock::set_active(ctx, "paint_right_tabs", i);
        if !left {
            let (upper, lower) = split_pages(&pages(&side_panels(&lay, &open, false)));
            if let Some(j) = upper.iter().position(|p| *p == (k, tab)) {
                crate::ui::dock::set_active(ctx, "paint_right_upper", j);
            } else if let Some(j) = lower.iter().position(|p| *p == (k, tab)) {
                crate::ui::dock::set_active(ctx, "paint_right_lower", j);
            }
        }
        let strip = if left { "paint_strip_left" } else { "paint_strip_right" };
        let mut state = crate::ui::dock::card_state(ctx, strip);
        state.open = Some(i);
        crate::ui::dock::set_card_state(ctx, strip, state);
    }

    /// True when tab `tab` of dock `k` is the one showing in its open dock.
    pub(super) fn dock_tab_shown(&self, ctx: &egui::Context, k: usize, tab: usize) -> bool {
        self.open_flags()[k] && crate::ui::dock::active(ctx, FOLD_IDS[k], DOCK_TABS[k].len()) == tab
    }

    /// The body of tab `tab` of column dock `k`.
    pub(super) fn dock_page(&mut self, ui: &mut egui::Ui, cx: &TabCtx, k: usize, tab: usize, d: &mut Doc) {
        match (k, tab) {
            (0, 1) => self.palette_row(ui, Some(d), true),
            (0, 2) => self.sliders_page(ui),
            (0, _) => {
                self.colour_panel(ui);
                ui.add_space(crate::theme::size::GAP_M);
                self.palette_row(ui, Some(d), false);
            }
            (1, 0) => self.brush_panel(ui),
            (1, _) => self.library_page(ui),
            (2, 0) => self.layer_panel(ui, d),
            (2, 1) => self.history_panel(ui, d),
            (2, 2) => self.fill_page(ui, d),
            (2, _) => self.effects_page(ui, d),
            (3, 0) => self.game_preview(ui, cx, d),
            (3, 1) => self.navigator_tab(ui, cx, d),
            _ => self.timelapse_page(ui),
        }
    }

    /// The Tool properties dock (mockup: Brush settings) with its Pen pressure tab. True when it was hidden.
    pub(super) fn props_dock(&mut self, ui: &mut egui::Ui, doc: Option<&mut Doc>, movable: bool) -> bool {
        let ctx = ui.ctx().clone();
        let mut hide = false;
        // A tab floating as its own dock is not also in this one.
        let kept = props_kept(&ctx);
        if kept.is_empty() {
            return false;
        }
        let props: Vec<crate::ui::dock::PanelTab> = kept.iter().map(|t| DOCK_TABS[PROPS][*t]).collect();
        let active = crate::ui::dock::active(&ctx, FOLD_IDS[PROPS], props.len());
        let which = kept[active];
        let mut menu = |ui: &mut egui::Ui| {
            let tip = "Show it again from the Docks menu";
            if crate::theme::icon_text_button(ui, "eye", "Hide Tool properties", false, tip).clicked() {
                hide = true;
                ui.close();
            }
        };
        let spec = crate::ui::dock::PanelSpec {
            id: FOLD_IDS[PROPS],
            tabs: &props,
            active,
            menu: true,
            fold: false,
            control_rows: 0,
            footer: false,
        };
        let parts = crate::ui::dock::Parts { menu: Some(&mut menu), ..Default::default() };
        let page = |ui: &mut egui::Ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| if which == PEN_TAB { self.pen_curve_page(ui) } else { self.tool_panel(ui, doc) });
        };
        // The column's own centre panel (movable false) cannot float: it is the stack's last dock.
        if movable {
            let dock = crate::theme::size::DockSize { default: DOCK_W, min: DOCK_MIN_W, max: DOCK_MAX_W };
            crate::ui::dock::movable::movable(ui, spec.id, crate::ui::dock::Edge::Right, dock, &spec, parts, page);
        } else {
            let out = crate::ui::dock::show(ui, &spec, parts, page);
            if let Some(i) = out.picked {
                crate::ui::dock::set_active(&ctx, FOLD_IDS[PROPS], i);
            }
        }
        hide
    }

    /// A column dock out in its own panel: its tab drags it, and letting go over a side zone docks it there.
    pub(super) fn float_dock(
        &mut self,
        ctx: &egui::Context,
        cx: &TabCtx,
        (k, ts): (usize, &[usize]),
        pos: [f32; 2],
        doc: &mut Option<Doc>,
    ) -> FloatOut {
        use crate::ui::dock::{Edge, movable};
        let id = FLOAT_IDS[k][ts[0]];
        let tab_list: Vec<crate::ui::dock::PanelTab> = ts.iter().map(|t| DOCK_TABS[k][*t]).collect();
        let name = tab_list[0].name;
        let active = crate::ui::dock::active(ctx, id, ts.len());
        let spec = crate::ui::dock::PanelSpec { id, tabs: &tab_list, active, menu: true, fold: false, control_rows: 0, footer: false };
        let (mut dock_to, mut hide) = (None, false);
        let mut menu = |ui: &mut egui::Ui| {
            for (left, icon) in [(true, "left"), (false, "right")] {
                let side = if left { "left" } else { "right" };
                let tip = "Back into the column";
                if crate::theme::icon_text_button(ui, icon, &format!("Dock {name} on the {side}"), false, tip).clicked() {
                    dock_to = Some(left);
                    ui.close();
                }
            }
            let tip = "Show it again from the Docks menu";
            if crate::theme::icon_text_button(ui, "eye", &format!("Hide {name}"), false, tip).clicked() {
                hide = true;
                ui.close();
            }
        };
        let size = movable::float_size(crate::theme::size::DockSize { default: DOCK_W, min: DOCK_MIN_W, max: DOCK_MAX_W }, Edge::Right);
        let out = movable::float_area(ctx, id, egui::pos2(pos[0], pos[1]), size, |ui| {
            let parts = crate::ui::dock::Parts { menu: Some(&mut menu), ..Default::default() };
            crate::ui::dock::show(ui, &spec, parts, |ui| self.dock_body(ui, cx, (k, ts[active]), doc))
        });
        if let Some(i) = out.picked {
            crate::ui::dock::set_active(ctx, id, i);
        }
        let mut res = FloatOut { dock_to, hide, ..Default::default() };
        if let Some(tab) = out.drag {
            let area = ctx.content_rect();
            let over = ctx.pointer_latest_pos().and_then(|p| movable::zone_at(area, p));
            if tab.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                let delta = tab.drag_delta();
                let at = movable::clamp_float(egui::pos2(pos[0] + delta.x, pos[1] + delta.y), area);
                res.moved = Some([at.x, at.y]);
                if let Some(r) = movable::zones(area).into_iter().find(|(e, _)| Some(*e) == over && *e != Edge::Bottom).map(|(_, r)| r) {
                    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("paint_float_drop", k)));
                    ctx.layer_painter(layer).rect_filled(r, 6.0, crate::theme::a(crate::theme::TEXT_SECONDARY, 48));
                }
            }
            if tab.drag_stopped() {
                match over {
                    Some(Edge::Left) => res.dock_to = Some(true),
                    Some(Edge::Right) => res.dock_to = Some(false),
                    _ => {}
                }
            }
        }
        res
    }

    fn dock_body(&mut self, ui: &mut egui::Ui, cx: &TabCtx, (k, tab): (usize, usize), doc: &mut Option<Doc>) {
        if k == PROPS {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| if tab == PEN_TAB { self.pen_curve_page(ui) } else { self.tool_panel(ui, doc.as_mut()) });
        } else if let Some(d) = doc.as_mut() {
            self.dock_page(ui, cx, k, tab, d);
        }
    }

    /// The sides the plan does not dock as Wide: one tabbed right dock (Laptop) and icon strips with their cards.
    pub(super) fn adaptive_docks(&mut self, ui: &mut egui::Ui, cx: &TabCtx, plan: &Plan, doc: &mut Option<Doc>) {
        if doc.is_none() {
            return;
        }
        let ctx = ui.ctx().clone();
        let lay = stacked(read_lay(&ctx), laptop(&ctx));
        let open = self.open_flags();
        let mut floats = read_floats(&ctx);
        for left in [false, true] {
            let side = if left { plan.left } else { plan.right };
            // A tab floating as its own dock is neither in the column nor an icon in a strip.
            let ks: Vec<(usize, usize)> =
                pages(&side_panels(&lay, &open, left)).into_iter().filter(|(k, t)| floats[fkey(*k, *t)].is_none()).collect();
            if ks.is_empty() {
                continue;
            }
            let tabs: Vec<crate::ui::dock::PanelTab> = ks.iter().map(|(k, t)| DOCK_TABS[*k][*t]).collect();
            match side {
                Side::Dock { tabbed: true, .. } => {
                    // Laptop: the right column holds two stacked tabbed docks, as the mockup (Laptop.png): Colour,
                    // Brushes and Tool properties above, Layers and the Game preview below.
                    let (upper, lower) = split_pages(&ks);
                    let groups = [("paint_right_upper", upper), ("paint_right_lower", lower)];
                    let shown = groups.iter().filter(|(_, g)| !g.is_empty()).count().max(1) as f32;
                    let dock = crate::theme::size::DockSize { default: DOCK_W, min: DOCK_MIN_W, max: DOCK_MAX_W };
                    crate::ui::dock::side_panel("paint_right_tabs", crate::ui::dock::Edge::Right, dock)
                        .frame(crate::theme::flush_dock())
                        .show(ui, |ui| {
                            let h = ui.available_height() / shown;
                            for (id, group) in &groups {
                                let id = *id;
                                if group.is_empty() {
                                    continue;
                                }
                                let group_tabs: Vec<crate::ui::dock::PanelTab> = group.iter().map(|(k, t)| DOCK_TABS[*k][*t]).collect();
                                let active = crate::ui::dock::active(&ctx, id, group_tabs.len());
                                let spec = crate::ui::dock::PanelSpec {
                                    id,
                                    tabs: &group_tabs,
                                    active,
                                    menu: false,
                                    fold: false,
                                    control_rows: 0,
                                    footer: false,
                                };
                                ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| {
                                    let out = crate::ui::dock::show(ui, &spec, Default::default(), |ui| {
                                        self.dock_body(ui, cx, group[active], doc)
                                    });
                                    if let Some(i) = out.picked {
                                        crate::ui::dock::set_active(&ctx, id, i);
                                    }
                                });
                            }
                        });
                    // A tab dragged out of its group floats as its own dock where it is dropped; the others stay.
                    for (id, group) in &groups {
                        let Some(t) = crate::ui::dock::movable::tab_drag(&ctx, id) else { continue };
                        let (Some(&(k, tab)), Some(p)) = (group.get(t.index), ctx.pointer_latest_pos()) else { continue };
                        let area = ctx.content_rect();
                        let away = crate::ui::dock::movable::zone_at(area, p).is_none();
                        if t.dragged && away {
                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                            let size = crate::ui::dock::movable::float_size(
                                crate::theme::size::DockSize { default: DOCK_W, min: DOCK_MIN_W, max: DOCK_MAX_W },
                                crate::ui::dock::Edge::Right,
                            );
                            let r =
                                egui::Rect::from_min_size(crate::ui::dock::movable::clamp_float(p - egui::vec2(60.0, 14.0), area), size);
                            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("paint_tab_drop", k, tab)));
                            ctx.layer_painter(layer).rect_stroke(
                                r,
                                6.0,
                                egui::Stroke::new(2.0, crate::theme::TEXT_SECONDARY),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if t.stopped && away {
                            let q = crate::ui::dock::movable::clamp_float(p - egui::vec2(60.0, 14.0), area);
                            floats[fkey(k, tab)] = Some([q.x, q.y]);
                            ctx.data_mut(|m| m.insert_persisted(float_id(), floats));
                        }
                    }
                }
                Side::Strip => {
                    let id = if left { "paint_strip_left" } else { "paint_strip_right" };
                    let panel = if left { egui::Panel::left(id) } else { egui::Panel::right(id) };
                    let mut state = crate::ui::dock::card_state(&ctx, id);
                    state.open = state.open.filter(|i| *i < ks.len());
                    let (clicked, slots) = panel
                        .exact_size(crate::theme::size::STRIP)
                        .resizable(false)
                        .frame(crate::theme::flush_dock())
                        .show(ui, |ui| crate::ui::dock::icon_strip(ui, id, &tabs, state.open))
                        .inner;
                    if let Some(i) = clicked {
                        state.toggle(i);
                    }
                    // Dragging an icon to the other half of the window moves its dock to that side.
                    for (i, &(k, _)) in ks.iter().enumerate().filter(|_| !laptop(&ctx)) {
                        let Some(t) = crate::ui::dock::movable::tab_drag(&ctx, &crate::ui::dock::strip_tab_id(id, i)) else { continue };
                        let area = ctx.content_rect();
                        let Some(p) = ctx.pointer_latest_pos() else { continue };
                        let to_left = p.x < area.center().x;
                        if t.dragged && to_left != left {
                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                            let zone = Some(crate::ui::dock::movable::zones(area)[usize::from(!to_left)].1);
                            if let Some(r) = zone {
                                let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("paint_strip_drop", k)));
                                ctx.layer_painter(layer).rect_filled(r, 6.0, crate::theme::a(crate::theme::TEXT_SECONDARY, 48));
                            }
                        }
                        if t.stopped && to_left != left {
                            let mut flipped = read_lay(&ctx);
                            flipped.1[k] = to_left;
                            ctx.data_mut(|m| m.insert_persisted(lay_id(), flipped));
                        }
                    }
                    if let Some(i) = state.open {
                        let strip = slots.iter().fold(slots[i], |a, b| a.union(*b));
                        let rect = crate::ui::dock::card_rect(slots[i], left, ctx.content_rect());
                        let card_id = CARD_IDS[ks[i].0][ks[i].1];
                        let mut pinned = state.pinned;
                        let k = ks[i];
                        let keep =
                            crate::ui::dock::card(&ctx, card_id, rect, strip, tabs[i], &mut pinned, |ui| self.dock_body(ui, cx, k, doc));
                        state.pinned = pinned;
                        if !keep {
                            state = Default::default();
                        }
                    }
                    crate::ui::dock::set_card_state(&ctx, id, state);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/docks/tests.rs"]
mod tests;
