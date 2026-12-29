//! Where Kiln's window was, so that it opens there again.
use egui::{Context, Pos2, Rect, Vec2, ViewportBuilder, vec2};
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
    /// How big the window opens, and where. A second screen can be on any side of the first one.
    pub fn fitted(&self) -> (Vec2, Option<Pos2>) {
        let is_good = |pair: &[f32; 2]| pair.iter().all(|n| n.is_finite());
        let screen = self.screen.filter(is_good).map_or(Vec2::INFINITY, Vec2::from);
        let size = self.size.filter(is_good).map_or(SIZE, Vec2::from).min(screen).max(LEAST);
        (size, self.at.filter(is_good).map(Pos2::from))
    }

    /// Gives it to the window that opens.
    pub fn give(&self, window: ViewportBuilder) -> ViewportBuilder {
        let (size, at) = self.fitted();
        let window = window.with_inner_size(size).with_min_inner_size(LEAST).with_maximized(self.maximized);
        if let Some(at) = at { window.with_position(at) } else { window }
    }

    /// The place now. While it fills the screen, the size and the place from before stay.
    fn now(self, ctx: &Context) -> Place {
        // The window opens before the size of the interface is known, so this is written as if that was the usual one.
        let zoom = ctx.zoom_factor();
        let whole = |pair: Vec2| Some((pair * zoom).round().into());
        ctx.input(|i| {
            let view = i.viewport();
            let maximized = view.maximized.unwrap_or(false);
            let screen = view.monitor_size.and_then(whole).or(self.screen);
            if maximized || view.fullscreen.unwrap_or(false) || view.minimized.unwrap_or(false) {
                return Place { maximized, screen, ..self };
            }
            let size = view.inner_rect.and_then(|rect| whole(rect.size())).or(self.size);
            let at = view.outer_rect.and_then(|rect| whole(rect.min.to_vec2())).or(self.at);
            Place { size, at, maximized, screen }
        })
    }
}

/// Where the window goes when no more of its title is on one of the `screens` than a sliver: to the middle of the first one,
/// and no larger than that. None when the user can take it where it is. All in pixels.
pub fn onto_a_screen(window: Rect, screens: &[Rect]) -> Option<Rect> {
    let title = Rect::from_min_size(window.min, vec2(window.width(), TITLE.y));
    let is_in_reach = |screen: &Rect| {
        let seen = screen.intersect(title);
        seen.width() >= TITLE.x.min(window.width()) && seen.height() >= TITLE.y / 2.0
    };
    let first = screens.first().filter(|_| !screens.iter().any(is_in_reach))?;
    Some(Rect::from_center_size(first.center(), window.size().min(first.size())))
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
