//! Panels that let the user's background picture through. The window says once a frame whether that picture shows.
use crate::colours::{CHROME_ALPHA, DOCK, faded};
use egui::{Color32, Context, Id};

/// Marks the choice in egui's memory.
#[derive(Clone, Copy, Default)]
struct SeeThrough(bool);

/// Says whether a picture is drawn behind the panels. Call it before any panel is drawn.
pub fn set(ctx: &Context, on: bool) {
    if is_on(ctx) != on {
        ctx.data_mut(|data| data.insert_temp(Id::NULL, SeeThrough(on)));
        let panel = fill(ctx, DOCK);
        ctx.all_styles_mut(|style| style.visuals.panel_fill = panel);
    }
}

/// Whether a picture is drawn behind the panels.
pub fn is_on(ctx: &Context) -> bool {
    ctx.data(|data| data.get_temp::<SeeThrough>(Id::NULL)).unwrap_or_default().0
}

/// The colour of a panel, a header or a seam: see-through while a picture is behind it, solid otherwise. What floats
/// stays solid.
pub fn fill(ctx: &Context, colour: Color32) -> Color32 {
    if is_on(ctx) { faded(colour, CHROME_ALPHA) } else { colour }
}
