//! The size a window keeps while it is open.
use egui::{Context, Id, TextStyle, Vec2};

/// Drawn passes before a measured size is held: grids and wrapped rows know their widths from the pass before.
const SETTLE_PASSES: u8 = 2;
/// Points a size may differ by from rounding to pixels.
pub(super) const ROUNDING: f32 = 0.6;

/// What is known of an open window's size. Forgotten when it closes, so the next opening measures again.
#[derive(Clone, Copy, Default)]
pub(super) struct Held {
    pub size: Option<Vec2>,
    passes: u8,
    /// The last frame it was drawn in: a gap means it was closed.
    frame: u64,
    /// The size last drawn from `size`, and the screen it was drawn on.
    pub shown: Option<(Vec2, Vec2)>,
    /// The spacing it was measured with. Another density in Settings measures it again.
    style: [f32; 7],
}

/// The spacing that sizes depend on.
fn style_of(ctx: &Context) -> [f32; 7] {
    let style = ctx.global_style();
    let s = &style.spacing;
    let text = TextStyle::Body.resolve(&style).size;
    [s.item_spacing.x, s.item_spacing.y, s.button_padding.x, s.button_padding.y, s.interact_size.x, s.interact_size.y, text]
}

impl Held {
    /// What is known of the window kept under `key`: nothing when it was closed, or the density changed.
    pub fn load(ctx: &Context, key: Id) -> Self {
        let frame = ctx.cumulative_frame_nr();
        let style = style_of(ctx);
        let last = ctx.data(|d| d.get_temp::<Self>(key));
        let mut held = last.filter(|h| frame <= h.frame + 1 && h.style == style).unwrap_or_default();
        held.frame = frame;
        held.style = style;
        held
    }

    /// Takes one measured pass; the size is held once the layout has settled.
    pub fn measure(&mut self, ctx: &Context, size: Vec2) {
        self.passes += 1;
        // Again in this same frame where egui allows it: an opening window must not wobble, nor slip from under a click.
        ctx.request_discard("measuring a window");
        if self.passes >= SETTLE_PASSES {
            // Whole points: rounded down, content that fits would get a scroll bar.
            self.size = Some(size.ceil());
        }
    }

    /// Notes the size just drawn. `wanted` says that somebody dragged it or asked for it.
    pub fn drawn(&mut self, ctx: &Context, size: Vec2, wanted: bool) {
        let screen = ctx.content_rect().size();
        if self.shown.is_none() && self.passes == SETTLE_PASSES {
            // A centred window learns its place from the pass before.
            ctx.request_discard("placing a measured window");
        }
        let jumped = self.shown.filter(|(before, on)| *on == screen && !wanted && (size - *before).abs().max_elem() >= ROUNDING);
        debug_assert!(jumped.is_none(), "a window resized itself from {jumped:?} to {size:?}: see crates/controls/src/window.rs");
        self.shown = Some((size, screen));
    }
}
