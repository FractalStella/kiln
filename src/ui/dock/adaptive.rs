//! The adaptive layout of every module's docks (docs/design.md, Redesign system, Layout; M-Adaptive.png): which docks
//! show in the room a module has, and what narrows and folds first when room runs out. Pure functions here, the dock host applies them.
use crate::theme::size;
use eframe::egui;
use serde::{Deserialize, Serialize};

/// How docks show. There are no fixed window-width breakpoints: the room decides (owner, 2026-12-17).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fit {
    /// Follow the window: docks narrow, then fold to icon strips, when the work area runs out of room.
    #[default]
    Auto,
    /// Docks always: they narrow to their least width but never become icon strips.
    Docks,
    /// Icon strips only; panels open as cards.
    Strips,
}

impl Fit {
    pub const ALL: [Fit; 3] = [Fit::Auto, Fit::Docks, Fit::Strips];

    pub fn name(self) -> &'static str {
        match self {
            Fit::Auto => "Follow the window",
            Fit::Docks => "Docks",
            Fit::Strips => "Icon strips",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Fit::Auto => "Docks narrow, then fold to icon strips",
            Fit::Docks => "Docks narrow but never become icon strips",
            Fit::Strips => "Panels open as cards from icon strips",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Fit::Auto => "fit",
            Fit::Docks => "docks",
            Fit::Strips => "rows_compact",
        }
    }
}

/// How one side of the work area shows its panels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    /// No panels there, or every panel hidden (Tab).
    Off,
    /// A dock this wide.
    Dock { width: f32 },
    /// An icon strip: a click opens a panel as a floating card.
    Strip,
}

impl Side {
    pub fn width(self) -> f32 {
        match self {
            Side::Off => 0.0,
            Side::Dock { width, .. } => width,
            Side::Strip => size::STRIP,
        }
    }
}

/// What the host knows before it lays out: the room, the fixed columns (a tool column) and each side's dock width
/// and the narrowest it may go, None when the side has no open panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
    pub width: f32,
    pub fixed: f32,
    pub left: Option<f32>,
    pub right: Option<f32>,
    pub left_min: f32,
    pub right_min: f32,
    /// Whether the left and the right side are too short for even one open dock and the headers of the others.
    pub cramped: [bool; 2],
    /// The share of the width the work area keeps: `size::WORK_SHARE`, less where a side panel is itself a place of
    /// work (`host::Content::work_share`).
    pub share: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub fit: Fit,
    pub left: Side,
    pub right: Side,
    /// Tab hid every panel.
    pub hidden: bool,
}

impl Plan {
    /// The width left for the work area.
    pub fn work(&self, need: &Need) -> f32 {
        need.width - need.fixed - self.left.width() - self.right.width()
    }
}

/// The layout of both sides, from the room alone: docks at their widths; while the work area is under `Need::share` of
/// the width, both docks narrow together towards their least width, then the left dock and then the right one fold
/// to icon strips (not with `Fit::Docks`). A side too short for its docks is a strip at any width. The right side is
/// the last to fold: once it is a strip, so is the left. `Fit::Strips` shows icon strips only.
pub fn plan(fit: Fit, need: Need, hidden: bool) -> Plan {
    let side = |w: Option<f32>, cramped: bool| match w {
        None => Side::Off,
        Some(_) if hidden => Side::Off,
        Some(width) if fit == Fit::Docks || (fit == Fit::Auto && !cramped) => Side::Dock { width },
        Some(_) => Side::Strip,
    };
    let [short_left, short_right] = need.cramped;
    let left = side(need.left, short_left || (short_right && need.right.is_some()));
    let mut p = Plan { fit, left, right: side(need.right, short_right), hidden };
    let floor = need.width * need.share;
    let short = floor - p.work(&need);
    let docked = |s: Side| if let Side::Dock { width } = s { width } else { 0.0 };
    let [l, r] = narrowed(short, [docked(p.left), docked(p.right)], [need.left_min, need.right_min]);
    for (side, narrow) in [(&mut p.left, l), (&mut p.right, r)] {
        if let Side::Dock { width } = side {
            *width = narrow;
        }
    }
    if fit == Fit::Docks {
        return p;
    }
    if p.work(&need) < floor - 0.5 && matches!(p.left, Side::Dock { .. }) {
        p.left = Side::Strip;
        // The right dock gets back what the left gave up, up to the width it wanted.
        if let (Side::Dock { width }, Some(want)) = (&mut p.right, need.right) {
            let room = need.width - need.fixed - size::STRIP - floor;
            *width = room.min(want).max(need.right_min);
        }
    }
    if p.work(&need) < floor - 0.5 && matches!(p.right, Side::Dock { .. }) {
        p.right = Side::Strip;
    }
    p
}

/// Two docks giving up `short` between them, each in proportion to what it can spare above its least.
fn narrowed(short: f32, sizes: [f32; 2], least: [f32; 2]) -> [f32; 2] {
    let spare = [0, 1].map(|i| (sizes[i] - least[i]).max(0.0));
    let all = spare[0] + spare[1];
    if short <= 0.0 || all <= 0.0 {
        return sizes;
    }
    let take = short.min(all);
    [0, 1].map(|i| sizes[i] - take * spare[i] / all)
}

/// The heights of the top and bottom rows (0 for none) in a module `height` tall: while the work area is under
/// WORK_SHARE of it they shrink together towards their least, then the top and then the bottom one fold to their
/// headers (`shut` tall), except one the user opened last (`keep`).
pub fn rows(height: f32, sizes: [f32; 2], least: [f32; 2], keep: [bool; 2], shut: [f32; 2]) -> [f32; 2] {
    let floor = height * size::WORK_SHARE;
    let short = |s: [f32; 2]| floor - (height - s[0] - s[1]);
    let mut out = narrowed(short(sizes), sizes, least);
    for i in 0..2 {
        if short(out) > 0.5 && !keep[i] {
            out[i] = out[i].min(shut[i]);
        }
    }
    out
}

fn forced_id() -> egui::Id {
    egui::Id::unique("dock_fit_pick")
}

fn hidden_id() -> egui::Id {
    egui::Id::unique("dock_panels_hidden")
}

/// The layout the user picked; Kiln-wide, kept between runs.
pub fn fit(ctx: &egui::Context) -> Fit {
    ctx.data_mut(|d| d.get_persisted(forced_id())).unwrap_or_default()
}

pub fn set_fit(ctx: &egui::Context, fit: Fit) {
    ctx.data_mut(|d| d.insert_persisted(forced_id(), fit));
}

/// Whether Tab hid every panel.
pub fn hidden(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(hidden_id())).unwrap_or(false)
}

pub fn set_hidden(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(hidden_id(), on));
}

/// Tab with nothing focused shows or hides every panel; Tab inside a field or a focused control keeps moving focus.
/// Call once a frame before the panels are drawn.
pub fn tab_hides(ctx: &egui::Context) -> bool {
    let idle = ctx.memory(|m| m.focused().is_none()) && !ctx.egui_wants_keyboard_input();
    if idle && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
        set_hidden(ctx, !hidden(ctx));
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    hidden(ctx)
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/dock/adaptive.rs"]
mod tests;
