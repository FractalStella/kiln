// The first-start question that turns counting of feature use on (crate::ui::usage). Settings > Privacy has the switch
// and shows the counts (owner, 2026-12-20).
use super::*;
use crate::modules::settings::CountUsage;
use crate::ui::usage;
use crate::ui::window;

const ASK_TITLE: &str = "Count which features you use?";
// Kiln's own windows by title: controls in them count for Kiln, not for the module under them. A window missing
// here (the update window has a title built at run time) files its controls under the module.
pub(super) const KILN_WINDOWS: [&str; 3] = [crate::ui::search::TITLE, ASK_TITLE, crate::ui::help::TITLE];
const ASK_MORE: &str = "You can then see, in Settings > Privacy, what you use in each module and what you never touch. \
     Controls named after your files or layers count under a general name, and the counts leave this computer \
     only if you export them. The same page turns it on or off";

impl Shell {
    /// Asks once, and takes the answer the user gave in Settings.
    pub(super) fn usage_question(&mut self, ctx: &egui::Context) {
        if let Some(CountUsage(on)) = tabs::mailbox::receive().pop() {
            self.set_usage(on);
        }
        if self.prefs.usage.is_some() || self.data_dir.is_none() || self.script.is_some() || self.auto_shot.is_some() {
            return;
        }
        let mut answer = None;
        let w = theme::fit_width(ctx, theme::MODAL_W);
        // Opens unasked, once, on first start: the owner wants consent asked before anything is counted
        // (2026-12-20), an exception to "nothing happens unasked". Small, in a corner, and it blocks nothing.
        window::Window::new(ASK_TITLE)
            .collapsible(false)
            .resizable(false)
            .default_width(w)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-theme::SPACE_L, -theme::SPACE_L])
            .show(ctx, |ui| {
                ui.set_max_width(w);
                ui.label("Count the buttons and shortcuts you use, on this computer only?").on_hover_text(ASK_MORE);
                ui.add_space(theme::SPACE_M);
                ui.horizontal(|ui| {
                    // The safe choice first.
                    if theme::btn_icon(ui, "close", "No thanks").clicked() {
                        answer = Some(false);
                    }
                    if theme::btn_icon(ui, "check", "Yes, count").on_hover_text(ASK_MORE).clicked() {
                        answer = Some(true);
                    }
                });
            });
        if let Some(on) = answer {
            self.set_usage(on);
        }
    }

    fn set_usage(&mut self, on: bool) {
        self.prefs.usage = Some(on);
        usage::set_on(on);
        if let Some(dir) = &self.data_dir {
            if let Err(e) = self.prefs.save(dir) {
                eprintln!("prefs: {e}");
            }
        }
    }
}
