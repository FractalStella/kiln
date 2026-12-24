//! The right side of the top bar (docs/design.md, Top bar), the same in every module and for every account: each item has
//! a fixed place, counted from the right end, so nothing slides when the module, the user or the saved state changes.
//! What comes and goes (Git, the team's work, an update) stands at the left end, before the fixed places.
use super::*;

/// From this window width up Search shows its words and its keys; under it only the magnifier, so a 1366 laptop keeps
/// room for the module tabs.
const SEARCH_WORDS_FROM: f32 = 1440.0;
const SEARCH_W: f32 = 190.0;

/// The place of the file's name and whether it is saved (on Home: of the version), and in a window under
/// `size::LAPTOP`, where only the name shows.
const FILE_W: f32 = 200.0;
const FILE_W_NARROW: f32 = 112.0;

/// The round picture of you: its radius and its ring.
const AVATAR_R: f32 = 10.0;
const AVATAR_RING: f32 = 1.2;

/// What the top bar says about the open file.
#[derive(Debug, PartialEq)]
pub(super) struct FileWords {
    pub(super) name: String,
    pub(super) state: &'static str,
    pub(super) tip: String,
}

/// `path` is where the file is, `has_file` false for a module that keeps its data in Kiln's own folder.
pub(super) fn file_words(path: Option<&Path>, has_file: bool, dirty: bool) -> FileWords {
    if !has_file {
        let tip = "This module keeps its data in Kiln's data folder; there is no file to save".to_string();
        return FileWords { name: String::new(), state: "Saved automatically", tip };
    }
    let Some(path) = path else {
        let tip = "Not saved yet. Click to choose where (Ctrl+S)".to_string();
        return FileWords { name: "Untitled".to_string(), state: if dirty { "Unsaved" } else { "" }, tip };
    };
    let name = path.file_name().map_or("Untitled".to_string(), |n| n.to_string_lossy().to_string());
    let (state, about) = if dirty { ("Unsaved", "Unsaved changes. Click to save (Ctrl+S)") } else { ("Saved", "All changes saved") };
    FileWords { name, state, tip: format!("{}\n{about}", path.display()) }
}

/// The width of the file's place in a window this wide.
pub(super) fn file_width(window: f32) -> f32 {
    if window < theme::size::LAPTOP { FILE_W_NARROW } else { FILE_W }
}

/// A name, then a quiet state, in a place of a fixed width: a long name is cut, a short one leaves room. The narrow
/// place shows the name alone; the tooltip has the rest.
pub(super) fn quiet_place(ui: &mut egui::Ui, width: f32, words: &FileWords) -> egui::Response {
    let spoken = format!("{} {}", words.name, words.state);
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(width, theme::size::HEADER), egui::Sense::click(), spoken.trim());
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    theme::look::choice(&p, rect, theme::look::State::of(&resp, false));
    theme::look::focus_ring(ui, &resp);
    let name_font = egui::TextStyle::Button.resolve(ui.style());
    let state_font = egui::FontId::proportional(crate::theme::text::SMALL);
    let room = width - 2.0 * theme::size::GAP_S;
    let state = if words.name.is_empty() || width > FILE_W_NARROW { words.state } else { "" };
    let state = theme::elide(&p, state, &state_font, room, false);
    let state = p.layout_no_wrap(state, state_font, theme::TEXT_MUTED);
    let taken = if state.size().x > 0.0 && !words.name.is_empty() { state.size().x + theme::size::GAP_M } else { 0.0 };
    let name = theme::elide(&p, &words.name, &name_font, (room - taken).max(0.0), false);
    let name = p.layout_no_wrap(name, name_font, theme::TEXT_SECONDARY);
    let mut x = rect.left() + theme::size::GAP_S;
    let y = rect.center().y;
    if !words.name.is_empty() {
        let w = name.size().x;
        p.galley(egui::pos2(x, y - name.size().y * 0.5), name, theme::TEXT_SECONDARY);
        x += w + theme::size::GAP_M;
    }
    p.galley(egui::pos2(x, y - state.size().y * 0.5), state, theme::TEXT_MUTED);
    resp.on_hover_text(&words.tip)
}

impl Shell {
    /// Laid out from the right end: the module's main action, Help, you and Settings, Search, Redo and Undo, the file.
    pub(super) fn bar_right(&mut self, ui: &mut egui::Ui, window: f32, busy: bool) {
        let ctx = ui.ctx().clone();
        ui.spacing_mut().item_spacing.x = theme::size::GAP_S;
        self.action_place(ui);
        ui.add_space(theme::size::GAP_S);
        if theme::icon_btn(ui, "help", "Shortcuts and tips (F1)").clicked() {
            self.toggle_help();
        }
        self.avatar(ui);
        let in_settings = self.module.is_some_and(|m| suite::base_id(m.id) == "customize");
        let tip = "Settings: look, keys, sound, storage and updates (Ctrl+,)";
        if theme::icon_text_button(ui, "gear", "", in_settings, tip).clicked() {
            self.open_settings();
        }
        ui.add_space(theme::size::GAP_M);
        if search_field(ui, window < SEARCH_WORDS_FROM).clicked() {
            self.palette = Some(Palette::default());
        }
        ui.add_space(theme::size::GAP_M);
        self.undo_place(ui, &ctx, busy);
        ui.add_space(theme::size::GAP_M);
        self.file_place(ui, file_width(window), &ctx, busy);
        ui.add_space(theme::size::GAP_S);
        self.passing_items(ui, &ctx);
    }

    /// The module's main action (`Tab::bar_end`). A module without one leaves the place empty.
    fn action_place(&mut self, ui: &mut egui::Ui) {
        let width = crate::ui::export_card::button_width(ui);
        let room = vec2(width, ui.available_height());
        ui.allocate_ui_with_layout(room, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.set_min_width(width);
            let cur = self.cur;
            if self.module.is_some() && self.tabs[cur].loaded() {
                let mut cx = TabCtx { gpu: &self.gpu, rs: &self.rs, shared: &mut self.shared, dt: 0.0 };
                self.tabs[cur].bar_end(ui, &mut cx);
            }
        });
    }

    /// The badge alone, so an account's name moves nothing; the name is in its tooltip. No name yet shows it in the
    /// warning colour.
    fn avatar(&mut self, ui: &mut egui::Ui) {
        let team = crate::team::load();
        let (tip, ink) = match team.mine() {
            Some(me) => (
                format!("You are {}. Your commits, cards and work carry this name. Click to see the team", me.name),
                egui::Color32::from_rgb(me.colour[0], me.colour[1], me.colour[2]),
            ),
            None => ("Who are you? Pick who you are so your commits, cards and work show your name".to_string(), theme::WARNING),
        };
        let side = theme::size::HEADER;
        let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(side, side), egui::Sense::click(), "Team and you");
        theme::look::choice(ui.painter(), rect, theme::look::State::of(&resp, false));
        theme::look::focus_ring(ui, &resp);
        let badge = rect.center();
        ui.painter().circle_filled(badge, AVATAR_R, ink.gamma_multiply(0.28));
        ui.painter().circle_stroke(badge, AVATAR_R, egui::Stroke::new(AVATAR_RING, ink));
        theme::glyph(ui.painter(), "user", badge, ink);
        if resp.on_hover_text(tip).clicked()
            && let Some(m) = suite::module("team")
        {
            self.switch_to(Some(m));
        }
    }

    /// Undo and Redo, the same steps as at the top of Edit. Off where a module has no steps; Home leaves the place empty.
    fn undo_place(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, busy: bool) {
        let Some(m) = self.module else {
            ui.add_space(2.0 * theme::size::ICON_BUTTON + theme::size::GAP_S);
            return;
        };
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
            if quiet_place(ui, width, &version_words()).clicked() {
                crate::update::check(ctx);
            }
            return;
        };
        let has_file = !m.ext.is_empty();
        let words = file_words(self.project_path.as_deref(), has_file, self.dirty_shown);
        if quiet_place(ui, width, &words).clicked() && has_file && !busy {
            self.save_project(ctx, false);
        }
    }

    /// What is there only at times: the project's Git, the team's new work, an update of Kiln.
    fn passing_items(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.ws.current.is_some()
            && let Some(g) = self.home.overview.data.git.as_ref()
        {
            let chip = crate::overview::git_chip(g);
            if theme::icon_count_button(ui, "Git", chip.icon, chip.colour, chip.count, &chip.tip).clicked()
                && let Some(m) = suite::module("projects")
            {
                self.switch_to(Some(m));
            }
        }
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
        p.text(rect.right_center() - vec2(8.0, 0.0), egui::Align2::RIGHT_CENTER, "Ctrl K", font, theme::TEXT_MUTED);
    }
    resp.on_hover_text("Jump to a module, a workspace or a command (Ctrl+K)")
}

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/top_bar/tests.rs"]
mod tests;
