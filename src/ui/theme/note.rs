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
        Tone::Rust => DANGER,
        Tone::Teal => INFO,
    }
}

/// A tone is also the ink of a `kit::chip`.
impl From<Tone> for Color32 {
    fn from(t: Tone) -> Self {
        tone_color(t)
    }
}

/// A row card: a recessed icon well on the left and free content beside it. `lit` puts an ember edge on it.
pub fn card<R>(ui: &mut egui::Ui, icon_id: &str, icon_col: Color32, lit: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card_marked(ui, icon_id, icon_col, lit, false, add)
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
            note(ui, Tone::Rust, &format!("Git did not download. {}", crate::util::text::network_advice(&why)));
            egui::CollapsingHeader::new("Details").show(ui, |ui| ui.label(why));
            if btn(ui, "Download git again").clicked() {
                git::download(ui.ctx());
            }
        }
    }
    false
}
