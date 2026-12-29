//! Where Kiln's window was, so that it opens there again.
use egui::{Context, Pos2, Vec2, ViewportBuilder, pos2, vec2};
use kiln_settings::kept::{Kept, Loaded};
use kiln_window::LEAST;
use serde::{Deserialize, Serialize};
use std::io::Result;
use std::path::Path;
use std::time::{Duration, Instant};

/// Its file in `state/`.
const FILE: &str = "window/place.json";
/// At the first start.
const SIZE: Vec2 = vec2(1600.0, 900.0);
/// As much of the window's title stays on the screen, so that the user can always take it.
const TITLE: Vec2 = vec2(160.0, 80.0);
/// How long it stays the same before it is written: not in every frame of a drag.
const STILL: Duration = Duration::from_secs(1);

/// The size and the place of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    size: Option<[f32; 2]>,
    at: Option<[f32; 2]>,
    maximized: bool,
    /// The size of the screen it was on.
    screen: Option<[f32; 2]>,
}

impl Place {
    /// How big the window opens, and where: on the screen, also when that is a smaller one now.
    pub fn fitted(&self) -> (Vec2, Option<Pos2>) {
        let is_good = |pair: &[f32; 2]| pair.iter().all(|n| n.is_finite());
        let screen = self.screen.filter(is_good).map_or(Vec2::INFINITY, Vec2::from);
        let size = self.size.filter(is_good).map_or(SIZE, Vec2::from).min(screen).max(LEAST);
        // A second screen can be left of the first one, or right of it.
        let at = self.at.filter(is_good).map(|[x, y]| {
            let lowest = (screen.y - TITLE.y).max(0.0);
            pos2(x.max(TITLE.x - size.x), y.clamp(0.0, lowest))
        });
        (size, at)
    }

    /// Gives it to the window that opens.
    pub fn give(&self, window: ViewportBuilder) -> ViewportBuilder {
        let (size, at) = self.fitted();
        let window = window.with_inner_size(size).with_min_inner_size(LEAST).with_maximized(self.maximized);
        if let Some(at) = at { window.with_position(at) } else { window }
    }

    /// The place now. While it fills the screen, the size and the place from before stay.
    fn now(self, ctx: &Context) -> Place {
        ctx.input(|i| {
            let view = i.viewport();
            let maximized = view.maximized.unwrap_or(false);
            let screen = view.monitor_size.map(Into::into).or(self.screen);
            if maximized || view.fullscreen.unwrap_or(false) || view.minimized.unwrap_or(false) {
                return Place { maximized, screen, ..self };
            }
            let size = view.inner_rect.map(|rect| rect.size().into()).or(self.size);
            let at = view.outer_rect.map(|rect| rect.min.into()).or(self.at);
            Place { size, at, maximized, screen }
        })
    }
}

/// Follows the window and writes its place down.
pub struct Follow {
    kept: Option<Kept<Place>>,
    now: Place,
    since: Instant,
}

impl Follow {
    /// Reads where it was. `state` is the folder for what Kiln remembers.
    pub fn open(state: &Path) -> Result<Follow> {
        // One that is damaged is not worth a message.
        let Loaded { value: kept, .. } = Kept::<Place>::open(state.join(FILE))?;
        let now = *kept.get();
        Ok(Follow { kept: Some(kept), now, since: Instant::now() })
    }

    /// The place to open the window at.
    pub fn place(&self) -> Place {
        self.now
    }

    /// Call it in every frame of Kiln's window.
    pub fn look(&mut self, ctx: &Context) {
        let now = self.now.now(ctx);
        if now != self.now {
            (self.now, self.since) = (now, Instant::now());
        }
        if self.kept.as_ref().is_none_or(|kept| *kept.get() == now) {
            return;
        }
        match STILL.checked_sub(self.since.elapsed()) {
            Some(wait) if !wait.is_zero() => ctx.request_repaint_after(wait),
            _ => self.write(),
        }
    }

    /// Writes it. A place that cannot be written is not worth a message; it is not tried again.
    fn write(&mut self) {
        let now = self.now;
        if self.kept.as_ref().is_some_and(|kept| kept.change(|kept| *kept = now).is_err()) {
            self.kept = None;
        }
    }
}

/// Kiln closes.
impl Drop for Follow {
    fn drop(&mut self) {
        self.write();
    }
}
