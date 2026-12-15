//! The adaptive layout of every module's docks (docs/design.md, Redesign system, Layout; M-Adaptive.png): which docks
//! show at a window width, and what folds first when room runs out. Pure functions here, the dock host applies them.
use crate::theme::size;
use eframe::egui;
use serde::{Deserialize, Serialize};

/// The three layouts: two docks, one right dock with tabs and an icon strip, icon strips only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fit {
    #[default]
    Wide,
    Laptop,
    Narrow,
}

impl Fit {
    pub const ALL: [Fit; 3] = [Fit::Wide, Fit::Laptop, Fit::Narrow];

    pub fn name(self) -> &'static str {
        match self {
            Fit::Wide => "Wide",
            Fit::Laptop => "Laptop",
            Fit::Narrow => "Narrow",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Fit::Wide => "Two docks, 1600 px and up",
            Fit::Laptop => "One right dock with tabs and an icon strip, 1200 to 1600 px",
            Fit::Narrow => "Icon strips; panels open as cards, under 1200 px",
        }
    }

    fn rank(self) -> u8 {
        match self {
            Fit::Narrow => 0,
            Fit::Laptop => 1,
            Fit::Wide => 2,
        }
    }
}

/// The layout for `width` with no history.
pub fn fit_at(width: f32) -> Fit {
    if width >= size::WIDE {
        Fit::Wide
    } else if width >= size::LAPTOP {
        Fit::Laptop
    } else {
        Fit::Narrow
    }
}

/// The layout for `width` when the window had `prev`: it changes only once the width is BREAK_SLACK past a
/// breakpoint, so resizing near one never makes the docks jump back and forth.
pub fn fit_for(width: f32, prev: Option<Fit>) -> Fit {
    let Some(prev) = prev else { return fit_at(width) };
    let up = fit_at(width - size::BREAK_SLACK);
    let down = fit_at(width + size::BREAK_SLACK);
    if up.rank() > prev.rank() {
        up
    } else if down.rank() < prev.rank() {
        down
    } else {
        prev
    }
}

/// How one side of the work area shows its panels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    /// No panels there, or every panel hidden (Tab).
    Off,
    /// A dock this wide; `tabbed` stacks every panel of the side as tabs of one panel.
    Dock { width: f32, tabbed: bool },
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

/// What the host knows before it lays out: the room, the fixed columns (a tool column) and each side's dock width,
/// None when the side has no open panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
    pub width: f32,
    pub fixed: f32,
    pub left: Option<f32>,
    pub right: Option<f32>,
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

/// The layout of both sides: Wide docks both, Laptop docks the right with tabs and turns the left into an icon strip,
/// Narrow shows icon strips. Then, while the work area is under WORK_SHARE of the width, the left dock and then the
/// right one close to icon strips.
pub fn plan(fit: Fit, need: Need, hidden: bool) -> Plan {
    let side = |w: Option<f32>, dock: bool, tabbed: bool| match w {
        None => Side::Off,
        Some(_) if hidden => Side::Off,
        Some(width) if dock => Side::Dock { width, tabbed },
        Some(_) => Side::Strip,
    };
    let (left, right) = match fit {
        Fit::Wide => (side(need.left, true, false), side(need.right, true, false)),
        Fit::Laptop => (side(need.left, false, false), side(need.right, true, true)),
        Fit::Narrow => (side(need.left, false, false), side(need.right, false, false)),
    };
    let mut p = Plan { fit, left, right, hidden };
    let floor = need.width * size::WORK_SHARE;
    if p.work(&need) < floor && matches!(p.left, Side::Dock { .. }) {
        p.left = Side::Strip;
    }
    if p.work(&need) < floor && matches!(p.right, Side::Dock { .. }) {
        p.right = Side::Strip;
    }
    p
}

fn prev_id(module: &str) -> egui::Id {
    egui::Id::unique(("dock_fit", module))
}

fn forced_id() -> egui::Id {
    egui::Id::unique("dock_fit_forced")
}

fn hidden_id() -> egui::Id {
    egui::Id::unique("dock_panels_hidden")
}

/// The layout the user forced (Wide, Laptop or Narrow), None to follow the window; Kiln-wide, kept between runs.
pub fn forced(ctx: &egui::Context) -> Option<Fit> {
    ctx.data_mut(|d| d.get_persisted(forced_id())).unwrap_or(None)
}

pub fn set_forced(ctx: &egui::Context, fit: Option<Fit>) {
    ctx.data_mut(|d| d.insert_persisted(forced_id(), fit));
}

/// The layout of `module` at `width` this frame, with hysteresis against its last frame.
pub fn fit(ctx: &egui::Context, module: &str, width: f32) -> Fit {
    if let Some(f) = forced(ctx) {
        return f;
    }
    let prev = ctx.data(|d| d.get_temp(prev_id(module)));
    let now = fit_for(width, prev);
    ctx.data_mut(|d| d.insert_temp(prev_id(module), now));
    now
}

/// The layout `module` had in its last frame, None before the first frame.
pub fn last(ctx: &egui::Context, module: &str) -> Option<Fit> {
    ctx.data(|d| d.get_temp(prev_id(module))).flatten()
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
