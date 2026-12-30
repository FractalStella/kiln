//! The size of the interface, in percent: not so small that nobody can read it, and not so large that nothing fits. The window
//! remembers it on this computer.
use egui::Context;
use kiln_commands::Fixed;

const LEAST: u32 = 90;
const MOST: u32 = 150;
/// Between two sizes in the settings.
const STEP: u32 = 5;
/// What a press of the key changes.
const KEY_STEP: u32 = 10;

/// Every size there is.
pub fn sizes() -> impl Iterator<Item = u32> {
    (LEAST..=MOST).step_by(STEP as usize)
}

/// The size now.
pub fn percent(ctx: &Context) -> u32 {
    (ctx.zoom_factor() * 100.0).round() as u32
}

/// Changes it to the nearest size there is.
pub fn set(ctx: &Context, percent: u32) {
    let nearest = (percent.clamp(LEAST, MOST) + STEP / 2) / STEP * STEP;
    ctx.set_zoom_factor(nearest as f32 / 100.0);
}

/// Changes it when one of its keys was pressed.
pub(crate) fn hear(ctx: &Context) {
    if Fixed::Larger.pressed(ctx) {
        set(ctx, percent(ctx) + KEY_STEP);
    }
    if Fixed::Smaller.pressed(ctx) {
        set(ctx, percent(ctx).saturating_sub(KEY_STEP));
    }
}
