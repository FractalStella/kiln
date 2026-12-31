//! KILN PATCH (see docs/dependencies.md): lets a Wayland window paint one frame ahead of its compositor.
//!
//! On Wayland `RedrawRequested` waits for the frame callback of the last frame. Some compositors send it more than one
//! refresh after the frame was handed over (Hyprland on a 165 Hz laptop with two graphics cards: 9.4 ms), and painting
//! only starts then, so every frame pays that wait on top of its own work. A window may therefore start its next frame
//! one refresh after the last one began, with one callback still outstanding. Never more than one, so a hidden window,
//! which gets no callbacks, stops after a single extra frame. A popped-out window that is painted inside its parent's
//! frame (an immediate viewport) keeps its parent's rhythm.
//! Only where handing a frame over never waits (`config_to_paint_ahead` in `native/wgpu_integration.rs`).

use core::time::Duration;
use std::time::Instant;

/// The rhythm of one window.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// How long the window's screen shows one frame.
    refresh: Duration,
    /// When the last frame began.
    began: Instant,
    /// The last frame was painted ahead, and the compositor has not answered since.
    ahead: bool,
    /// The compositor answered right after a frame painted ahead: the next one waits for this time.
    not_before: Option<Instant>,
}

impl Pace {
    /// The compositor asked for the frame that began at `began`.
    pub fn asked(began: Instant, refresh: Duration) -> Self {
        Self { refresh, began, ahead: false, not_before: None }
    }

    /// The frame that began at `began` was painted without waiting for the compositor.
    pub fn went_ahead(began: Instant, refresh: Duration) -> Self {
        Self { refresh, began, ahead: true, not_before: None }
    }

    /// When the next frame may begin if the compositor has not asked for it by then; `None` if it has to wait.
    /// A little over one refresh, so that a compositor that answers every refresh is never overtaken.
    pub fn next_ahead(&self) -> Option<Instant> {
        (!self.ahead).then(|| self.began + self.refresh + self.refresh / 8)
    }

    /// A frame is asked for at `now`. `Some` is when to paint it instead, if the frame painted ahead has only just
    /// begun: two frames in one refresh would show only one of them.
    pub fn answered(&mut self, now: Instant) -> Option<Instant> {
        if std::mem::take(&mut self.ahead) && now < self.began + self.refresh / 2 {
            self.not_before = Some(self.began + self.refresh);
        }
        self.not_before.filter(|at| now < *at)
    }
}
