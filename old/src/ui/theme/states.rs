// Cards for empty, broken, offline and loading places are in crates/controls/src/message.rs. The scale of the interface goes with
// Kiln's window.
//! Empty, loading, error, offline and missing-file states, one widget for all modules (docs/design.md, Redesign system;
//! mockup M-States). Each says what happened, offers one clear action (the first button is the filled one), and never
//! blocks the rest of Kiln.
use super::*;

pub const UI_SCALE_MIN: f32 = 0.9;
pub const UI_SCALE_MAX: f32 = 1.5;

pub fn clamp_scale(z: f32) -> f32 {
    if z.is_finite() { z.clamp(UI_SCALE_MIN, UI_SCALE_MAX) } else { 1.0 }
}

