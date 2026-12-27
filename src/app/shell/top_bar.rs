//! The right side of the top bar (docs/design.md, Top bar), counted from the right end. What is always there comes first
//! and keeps its width, so it does not slide when the user or the saved state changes; what grows, comes and goes (Git's
//! count, the file's name, the team's work, an update) stands left of it. What a screen does not have (Export, Undo, a
//! file) takes no room, so the bar has no holes.
use super::*;

/// From this window width up Search shows its words and its keys; under it only the magnifier, so a 1366 laptop keeps
/// room for the module tabs.
const SEARCH_WORDS_FROM: f32 = 1440.0;
const SEARCH_W: f32 = 190.0;

/// The most room for the file's name and whether it is saved (on Home: for the version), and in a window under
/// `size::LAPTOP`, where only the name shows.
const FILE_W: f32 = 200.0;
const FILE_W_NARROW: f32 = 112.0;

/// What the top bar says about the open file.
#[derive(Debug, PartialEq)]
pub(super) struct FileWords {
    pub(super) name: String,
    pub(super) state: &'static str,
    pub(super) tip: String,
}

/// `path` is where the file is, `has_file` false for a module that keeps its data in Kiln's own folder.
pub(super) fn file_words(path: Option<&Path>, has_file: bool, dirty: bool) -> FileWords {
    // Nothing to name: the tab's dot says what is unsaved, and Ctrl+S and File > Save still save.
    let Some(path) = path.filter(|_| has_file) else {
        return FileWords { name: String::new(), state: "", tip: String::new() };
    };
    let name = path.file_name().map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string());
    let (state, about) = if dirty { ("Unsaved", "Unsaved changes. Click to save (Ctrl+S)") } else { ("Saved", "All changes saved") };
    FileWords { name, state, tip: format!("{}\n{about}", path.display()) }
}

/// The most room the file gets in a window this wide.
pub(super) fn file_width(window: f32) -> f32 {
    if window < theme::size::LAPTOP { FILE_W_NARROW } else { FILE_W }
}

/// A name, then a quiet state, as wide as they are and at most `most`: a longer name is cut. In a narrow window the name
/// stands alone; the tooltip has the rest. `None` when there is nothing to say.
pub(super) fn quiet_place(ui: &mut egui::Ui, most: f32, words: &FileWords) -> Option<egui::Response> {
    if words.name.is_empty() && words.state.is_empty() {
        return None;
    }
    let p = ui.painter().clone();
    let name_font = egui::TextStyle::Button.resolve(ui.style());
    let state_font = egui::FontId::proportional(crate::theme::text::SMALL);
    let room = most - 2.0 * theme::size::GAP_S;
    let state = if words.name.is_empty() || most > FILE_W_NARROW { words.state } else { "" };
    let state = theme::elide(&p, state, &state_font, room, false);
    let state = p.layout_no_wrap(state, state_font, theme::TEXT_MUTED);
    let state_w = match (words.name.is_empty(), state.size().x) {
        (false, w) if w > 0.0 => theme::size::GAP_M + w,
        (_, w) => w,
    };
    let name = theme::elide(&p, &words.name, &name_font, (room - state_w).max(0.0), false);
    let name = p.layout_no_wrap(name, name_font, theme::TEXT_SECONDARY);
    let spoken = format!("{} {}", words.name, words.state);
    let area = vec2(name.size().x + state_w + 2.0 * theme::size::GAP_S, theme::size::HEADER);
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, area, egui::Sense::click(), spoken.trim());
    theme::look::choice(&p, rect, theme::look::State::of(&resp, false));
    theme::look::focus_ring(ui, &resp);
    let mut x = rect.left() + theme::size::GAP_S;
    let y = rect.center().y;
    if !words.name.is_empty() {
        let w = name.size().x;
        p.galley(egui::pos2(x, y - name.size().y * 0.5), name, theme::TEXT_SECONDARY);
        x += w + theme::size::GAP_M;
    }
    p.galley(egui::pos2(x, y - state.size().y * 0.5), state, theme::TEXT_MUTED);
    Some(resp.on_hover_text(&words.tip))
}

/// Between two groups of the bar; the items of one group stand `GAP_S` apart.
fn group_gap(ui: &mut egui::Ui) {
    ui.add_space(theme::size::GAP_M);
}

impl Shell {
    /// Laid out from the right end: the module's main action, Help and Settings, Search, Team and Git, Undo and Redo,
    /// the file.
    pub(super) fn bar_right(&mut self, ui: &mut egui::Ui, window: f32, busy: bool) {
        let ctx = ui.ctx().clone();
        ui.spacing_mut().item_spacing.x = theme::size::GAP_S;
        self.main_action(ui);
        if theme::icon_text_button(ui, "help", "", false, "Shortcuts and tips (F1)").clicked() {
            self.toggle_help();
        }
        let tip = "Settings: look, keys, sound, storage and updates (Ctrl+,)";
        if theme::icon_text_button(ui, "gear", "", self.shows("customize"), tip).clicked() {
            self.open_settings();
        }
        group_gap(ui);
        if search_field(ui, window < SEARCH_WORDS_FROM).clicked() {
            self.palette = Some(Palette::default());
        }
        group_gap(ui);
        self.team_button(ui, window);
        self.git_button(ui);
        if self.module.is_some() {
            group_gap(ui);
            self.undo_buttons(ui, &ctx, busy);
        }
        group_gap(ui);
        self.file_place(ui, file_width(window), &ctx, busy);
        self.passing_items(ui, &ctx);
    }

    /// The module's main action (`Tab::bar_end`), when it has one.
    fn main_action(&mut self, ui: &mut egui::Ui) {
        let end = ui.cursor().right();
        let cur = self.cur;
        if self.module.is_some() && self.tabs[cur].loaded() {
            let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
            self.tabs[cur].bar_end(ui, &mut cx);
        }
        if ui.cursor().right() < end {
            group_gap(ui);
        }
    }

    /// Whether this module is the one on screen.
    fn shows(&self, id: &str) -> bool {
        self.module.is_some_and(|m| suite::base_id(m.id) == id)
    }

    /// Opens Team. Its mark is you, in your colour, or in the warning colour while Kiln does not know who you are; your
    /// name is in the tooltip, so it moves nothing. Under `size::LAPTOP` the mark stands alone.
    fn team_button(&mut self, ui: &mut egui::Ui, window: f32) {
        let team = crate::team::load();
        let (tip, ink) = match team.mine() {
            Some(me) => (
                format!("Team: who does what. You are {}: your commits, cards and work carry this name", me.name),
                egui::Color32::from_rgb(me.colour[0], me.colour[1], me.colour[2]),
            ),
            None => ("Team: who does what. Pick who you are so your commits, cards and work show your name".to_string(), theme::WARNING),
        };
        let label = if window < theme::size::LAPTOP { "" } else { "Team" };
        let resp = theme::place_button(ui, label, self.shows("team"), "Team", theme::size::ICON, |p, at| {
            theme::glyph(p, "user", at + vec2(theme::size::ICON / 2.0, 0.0), ink);
        });
        if resp.on_hover_text(&tip).clicked()
            && let Some(m) = suite::module("team")
        {
            self.switch_to(Some(m));
        }
    }

    /// Opens Git Tracker, and says how the open project stands in Git.
    fn git_button(&mut self, ui: &mut egui::Ui) {
        let git = self.home.overview.data.git.as_ref().filter(|_| self.ws.current.is_some());
        let chip = crate::overview::git_chip(git);
        if theme::icon_count_button(ui, "Git", self.shows("projects"), chip.icon, chip.colour, chip.count, &chip.tip).clicked()
            && let Some(m) = suite::module("projects")
        {
            self.switch_to(Some(m));
        }
    }

    /// Undo and Redo, the same steps as at the top of Edit. Off where a module has no steps.
    fn undo_buttons(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, busy: bool) {
        let Some(m) = self.module else { return };
        let steps = has_undo_buttons(m.id);
        for redo in [true, false] {
            let next = if steps { self.tabs[self.cur].undo_next(redo) } else { UndoNext::Nothing };
            let (icon, keys) = undo_look(redo);
            let tip = format!("{} ({keys})", next.label(redo));
            if theme::icon_btn_if(ui, !busy && next != UndoNext::Nothing, icon, &tip).clicked() {
                self.undo_redo(ctx, redo);
            }
        }
    }

    /// The open file and whether it is saved; a click saves it. On Home, which has no file: Kiln's version and whether it
    /// is up to date.
    fn file_place(&mut self, ui: &mut egui::Ui, width: f32, ctx: &egui::Context, busy: bool) {
        let Some(m) = self.module else {
            if quiet_place(ui, width, &version_words()).is_some_and(|r| r.clicked()) {
                crate::update::check(ctx);
            }
            return;
        };
        let has_file = !m.ext.is_empty();
        let words = file_words(self.project_path.as_deref(), has_file, self.dirty_shown);
        if quiet_place(ui, width, &words).is_some_and(|r| r.clicked()) && !busy {
            self.save_project(ctx, false);
        }
    }

    /// What is there only at times: the team's new work, an update of Kiln.
    fn passing_items(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.module.is_some() {
            let mut acts = vec![];
            if self.home.overview.data.git.as_ref().is_some_and(|g| g.behind > 0) || self.home.overview.busy().1 {
                self.home.overview.update_button(ui, &mut acts);
            }
            for a in acts {
                match a {
                    crate::overview::Do::Pull => self.home.overview.pull(ctx),
                    crate::overview::Do::SignIn => crate::github_login::ask(self.home.overview.needs_sign_in.as_deref().unwrap_or("")),
                    _ => {}
                }
            }
        }
        update_ui(ui);
    }
}

/// The icon and the keys of Undo, or of Redo.
pub(super) fn undo_look(redo: bool) -> (&'static str, &'static str) {
    if redo { ("redo", "Ctrl+Shift+Z") } else { ("undo", "Ctrl+Z") }
}

/// Kiln's version and what the last look for an update found, for Home. Elsewhere it is in Settings > About; an update
/// that waits has its own button (`update_ui`).
fn version_words() -> FileWords {
    use crate::update::{self, State};
    let (state, tip) = match update::state() {
        State::Checking => ("Checking…", "Looking for a newer version".to_string()),
        State::UpToDate => ("Up to date", "Click to look for a newer version".to_string()),
        State::Failed(why) => ("", format!("The search for an update failed: {why}\nClick to try again")),
        _ => ("", "Click to look for a newer version".to_string()),
    };
    FileWords { name: format!("Kiln {}", update::VERSION), state, tip }
}

/// The top bar's Search: looks like a text field, opens the palette (a click or Ctrl K), so it never holds text itself.
fn search_field(ui: &mut egui::Ui, compact: bool) -> egui::Response {
    let width = if compact { theme::size::HEADER } else { SEARCH_W };
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(width, theme::size::CONTROL), egui::Sense::click(), "Search Kiln");
    let p = ui.painter();
    p.rect_filled(rect, theme::look::ROUND, if resp.hovered() { theme::HOVER } else { theme::BAR });
    theme::look::focus_ring(ui, &resp);
    if compact {
        theme::glyph(p, "search", rect.center(), theme::TEXT_SECONDARY);
    } else {
        theme::glyph(p, "search", rect.left_center() + vec2(14.0, 0.0), theme::TEXT_SECONDARY);
        let font = egui::FontId::proportional(crate::theme::text::BODY);
        p.text(rect.left_center() + vec2(28.0, 0.0), egui::Align2::LEFT_CENTER, "Search Kiln", font.clone(), theme::TEXT_SECONDARY);
        theme::keycaps(p, rect.right_center() - vec2(6.0, 0.0), "Ctrl+K", theme::TEXT_MUTED);
    }
    resp.on_hover_text("Jump to a module, a workspace or a command (Ctrl+K)")
}

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/top_bar/tests.rs"]
mod tests;
