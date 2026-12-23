//! Notes inside a panel (docs/design.md, Redesign system): one line or two with a coloured edge, and the git one
//! every git feature shares. Messages after an action are `modules::notify`; empty screens are in states.rs.
use super::*;

/// What a note is about. Only messages are coloured by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Ember,
    Moss,
    Gold,
    Rust,
    Teal,
}

pub fn tone_color(t: Tone) -> Color32 {
    match t {
        Tone::Plain => TEXT_SECONDARY,
        Tone::Ember => ACCENT,
        Tone::Moss => SUCCESS,
        Tone::Gold => DECORATION,
        Tone::Rust => DANGER, // a state: what destroys
        Tone::Teal => INFO,
    }
}

/// A tone is also the ink of a `kit::chip`.
impl From<Tone> for Color32 {
    fn from(t: Tone) -> Self {
        tone_color(t)
    }
}

/// A note in a panel, with an edge in the tone's colour.
pub fn note(ui: &mut egui::Ui, tone: Tone, text: &str) {
    let col = tone_color(tone);
    let r = egui::Frame::NONE.fill(DOCK).corner_radius(6).inner_margin(egui::Margin { left: 12, right: 10, top: 7, bottom: 7 }).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(text).size(super::text::BODY).color(TEXT_SECONDARY));
        },
    );
    let rect = r.response.rect;
    ui.painter().rect_filled(Rect::from_min_size(rect.left_top() + vec2(0.0, 3.0), vec2(3.0, (rect.height() - 6.0).max(2.0))), 2.0, col);
    ui.add_space(4.0);
}

/// The raw text of a failure, folded away behind "Details".
pub fn details(ui: &mut egui::Ui, id_salt: impl std::hash::Hash + std::fmt::Debug, raw: &str) {
    let id = ui.make_persistent_id(("details", id_salt));
    let mut open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    if quiet_button(ui, if open { "Hide details" } else { "Details" }, "The message as the system gave it").clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    if open {
        ui.add_space(super::size::GAP_S);
        egui::Frame::new().fill(BAR).inner_margin(8.0).corner_radius(3.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(raw).monospace().size(super::text::SMALL).color(TEXT_SECONDARY));
        });
    }
}

/// A failed download or program: what happened, what to do, and the raw text under Details.
pub fn failure(ui: &mut egui::Ui, what: &str, raw: &str) {
    note(ui, Tone::Rust, &format!("{what} {}", crate::util::text::network_advice(raw)));
    details(ui, what, raw);
}

/// The note every git feature shows while git cannot be used: the install command on Linux (with Copy and Check
/// again), a download button on Windows. Draws nothing once git is ready; returns whether it is.
pub fn git_missing(ui: &mut egui::Ui) -> bool {
    use crate::platform::git::{self, State};
    match git::state() {
        State::Ready(_) => return true,
        State::Checking => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        State::Missing => {
            note(ui, Tone::Gold, git::install_hint());
            if git::CAN_DOWNLOAD {
                let tip = format!("MinGit {} from GitHub (git-for-windows), about 50 MB", git::MINGIT_VERSION);
                if btn(ui, "Download git").on_hover_text(tip).clicked() {
                    git::download(ui.ctx());
                }
            } else {
                row(ui, |ui| {
                    if let Some(command) = git::install_command() {
                        ui.label(egui::RichText::new(command).monospace());
                        if btn(ui, "Copy").clicked() {
                            ui.ctx().copy_text(command.to_string());
                        }
                    }
                    if btn(ui, "Check again").clicked() {
                        git::check_again();
                    }
                });
            }
        }
        State::Downloading(done) => {
            ui.add(look::progress(done).text("Downloading git…"));
        }
        State::Failed(why) => {
            failure(ui, "Git did not download.", &why);
            if btn(ui, "Download git again").clicked() {
                git::download(ui.ctx());
            }
        }
    }
    false
}
