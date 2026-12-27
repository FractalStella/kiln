//! What Kiln adds to the input of each of its windows: the pen and drops that winit does not read, and the pen's fixes.
//!
//! eframe calls `App::raw_input_hook` for the main window only, never for a window shown with `show_viewport_immediate`,
//! as all of Kiln's other windows are. Those are reached by an egui plugin.
use crate::platform::{drops, tablet};
use egui::{Context, RawInput, ViewportId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

pub(super) struct WindowInput {
    pen: Option<tablet::Tablet>,
    drops: Option<drops::Drops>,
}

/// The shell owns the readers: they have to stop before the window system's connection closes, and egui's plugins may live
/// longer than that.
pub(super) fn start(cc: &eframe::CreationContext<'_>) -> Arc<Mutex<WindowInput>> {
    let input = Arc::new(Mutex::new(WindowInput { pen: tablet::start(cc), drops: drops::start(cc) }));
    cc.egui_ctx.add_plugin(OtherWindows { input: Arc::downgrade(&input), fed: HashMap::new() });
    input
}

impl WindowInput {
    pub(super) fn feed(&mut self, ctx: &Context, raw: &mut RawInput) {
        let pen_fed = self.pen.as_mut().is_some_and(|pen| pen.feed(ctx, raw));
        if let Some(drops) = &mut self.drops {
            drops.feed(raw);
        }
        crate::ui::pointer::steady_hover(ctx, raw, pen_fed);
        tablet::absorb(raw);
    }
}

struct OtherWindows {
    input: Weak<Mutex<WindowInput>>,
    /// The frame each window was last fed in: egui asks in every pass of a frame, and only the first carries the input.
    fed: HashMap<ViewportId, u64>,
}

impl egui::Plugin for OtherWindows {
    fn debug_name(&self) -> &'static str {
        "kiln_window_input"
    }

    fn input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        let window = raw.viewport_id;
        if window == ViewportId::ROOT {
            return;
        }
        let frame = ctx.cumulative_frame_nr_for(window);
        if self.fed.insert(window, frame) == Some(frame) {
            return;
        }
        if let Some(input) = self.input.upgrade() {
            input.lock().unwrap_or_else(|e| e.into_inner()).feed(ctx, raw);
        }
    }
}
