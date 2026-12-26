// The Messages page: every toast of this session, kept after it hides, with its full text (an engine
// log, for one) and a Copy button. A click on a warning or error toast opens it, and so do Ctrl+Shift+M and "Messages" in the command palette; Esc or the Back arrow closes it.
use super::*;

// Older messages fall off the end.
const KEPT: usize = 100;
// Wide enough to read a log line, not wider than a screen column.
const PAGE_WIDTH: f32 = 900.0;

pub(super) struct Message {
    pub level: Level,
    pub msg: String,
    pub detail: Option<String>,
    pub at: i64,
}

pub(super) fn level_colour(level: Level) -> egui::Color32 {
    match level {
        Level::Error => theme::DANGER,
        Level::Warn => theme::WARNING,
        Level::Success => theme::SUCCESS,
        Level::Info => theme::INFO,
    }
}

pub(super) fn level_word(level: Level) -> &'static str {
    match level {
        Level::Error => "Error",
        Level::Warn => "Warning",
        Level::Success => "Done",
        Level::Info => "Info",
    }
}

// The same message again replaces its older copy and moves to the top, so a repeating error is one row.
pub(super) fn record(list: &mut Vec<Message>, note: Notice, at: i64) {
    list.retain(|m| m.msg != note.msg);
    list.insert(0, Message { level: note.level, msg: note.msg, detail: note.detail, at });
    list.truncate(KEPT);
}

pub(super) fn copy_text(m: &Message) -> String {
    match &m.detail {
        Some(d) => format!("{}: {}\n{}", level_word(m.level), m.msg, d),
        None => format!("{}: {}", level_word(m.level), m.msg),
    }
}

impl Shell {
    pub(super) fn messages_page(&mut self, ctx: &egui::Context) {
        if !self.messages_open {
            return;
        }
        // The page covers the module, so it alone hears the keys, as a dialog does. One over it hears them first.
        let on_top = ctx.memory(|m| m.top_modal_layer().is_none());
        self.messages_open = !crate::ui::dialog::keys::for_dialog(ctx, on_top, || {
            let shut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::M);
            crate::theme::esc(ctx) || ctx.input_mut(|i| i.consume_shortcut(&shut)) || self.draw_messages(ctx)
        });
    }

    /// Answers whether the page's own button closes it.
    fn draw_messages(&self, ctx: &egui::Context) -> bool {
        let screen = ctx.content_rect();
        let now = crate::util::time::unix_now();
        let mut close = false;
        egui::Area::new(egui::Id::unique("kiln_messages_page")).fixed_pos(screen.min).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new().fill(theme::BACKGROUND).show(ui, |ui| {
                ui.set_min_size(screen.size());
                // Swallow clicks so nothing under the page reacts.
                ui.allocate_rect(screen, egui::Sense::click_and_drag());
                ui.scope_builder(egui::UiBuilder::new().max_rect(screen.shrink(theme::PAGE_GAP)), |ui| {
                    ui.horizontal(|ui| {
                        if theme::icon_btn(ui, "left", "Back, close this page (Esc)").clicked() {
                            close = true;
                        }
                        ui.add_space(theme::PAGE_GAP);
                        ui.label(egui::RichText::new("Messages").size(theme::text::TITLE).strong().color(theme::TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let all = self.messages.iter().map(copy_text).collect::<Vec<_>>().join("\n\n");
                            if theme::btn_if(ui, !self.messages.is_empty(), "Copy all messages")
                                .on_hover_text("Copy every message below")
                                .clicked()
                            {
                                ui.ctx().copy_text(all);
                            }
                        });
                    });
                    ui.add_space(theme::PAGE_GAP);
                    if self.messages.is_empty() {
                        ui.label(egui::RichText::new("No messages yet.").color(theme::TEXT_MUTED));
                        return;
                    }
                    egui::ScrollArea::vertical().id_salt("kiln_messages").auto_shrink([false, false]).show(ui, |ui| {
                        for (i, m) in self.messages.iter().enumerate() {
                            message_row(ui, i, m, now);
                            ui.add_space(theme::SPACE_M);
                        }
                    });
                });
            });
        });
        close
    }
}

fn message_row(ui: &mut egui::Ui, i: usize, m: &Message, now: i64) {
    let accent = level_colour(m.level);
    // A row is a shade and a margin, not an outlined box (docs/design.md, "Fewer boxes"); the level word carries the colour.
    egui::Frame::new().fill(theme::DOCK).corner_radius(theme::SPACE_S).inner_margin(egui::Margin::same(theme::SPACE_M as i8)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width().min(PAGE_WIDTH));
            ui.horizontal_top(|ui| {
                ui.label(egui::RichText::new(level_word(m.level)).strong().color(accent));
                ui.add(egui::Label::new(egui::RichText::new(&m.msg).color(theme::TEXT)).wrap().selectable(true));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if theme::icon_btn(ui, "copy", "Copy this message").clicked() {
                        ui.ctx().copy_text(copy_text(m));
                    }
                    ui.label(egui::RichText::new(crate::util::time::ago(m.at, now)).size(theme::text::SMALL).color(theme::TEXT_MUTED));
                });
            });
            if let Some(detail) = &m.detail {
                ui.add_space(theme::SPACE_M);
                egui::ScrollArea::vertical().id_salt(("kiln_message_detail", i)).max_height(DETAIL_HEIGHT).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(detail).monospace().size(theme::text::SMALL).color(theme::TEXT_SECONDARY))
                            .selectable(true),
                    );
                });
            }
        },
    );
}

// A long log scrolls inside its own row so the other messages stay in view.
const DETAIL_HEIGHT: f32 = 260.0;

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/messages.rs"]
mod tests;
