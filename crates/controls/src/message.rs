//! What a screen says instead of its usual content, or beside it: a note, a failure, work that is going on, nothing here
//! yet. Each says what happened, offers one clear action, and never blocks the rest of Kiln.
use crate::{Button, steady};
use egui::{
    Color32, Frame, Label, Layout, Margin, ProgressBar, Rect, Response, RichText, Role, ScrollArea, Sense, Ui, UiBuilder, Vec2, WidgetInfo,
    pos2, vec2,
};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::{ICON, ROUND, ROW, SELECTED_EDGE as EDGE, gap, text};

/// The disc behind the icon of a card and of a small note.
const DISC: f32 = 52.0;
const DISC_SMALL: f32 = 36.0;
const CARD_WIDEST: f32 = 460.0;
/// The least a card is, and what its details add.
const CARD_H: f32 = 260.0;
const DETAILS_H: f32 = 80.0;
/// The most lines of a program that show.
const MOST_LINES: usize = 300;
/// The thin bar over a part that is loading.
const THIN: f32 = 3.0;

/// A note in a panel: what it says, with an edge in the colour of what it is about (INFO, WARNING, DANGER, SUCCESS).
pub fn note(ui: &mut Ui, colour: Color32, words: &str) {
    let frame = Frame::NONE.fill(DOCK).corner_radius(ROUND).inner_margin(Margin::symmetric(gap::L as i8, gap::M as i8));
    let rect = frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(RichText::new(words).color(TEXT_SECONDARY)).wrap());
        })
        .response
        .rect;
    ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(EDGE, rect.height())), 0.0, colour);
}

/// The raw text of a failure, folded away behind "Details".
pub fn details(ui: &mut Ui, raw: &str) {
    let id = ui.next_auto_id().with("details");
    let mut open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let name = if open { "Hide details" } else { "Details" };
    if Button::quiet(name).steady().tip("The message as the system gave it").show(ui).clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    if open {
        Frame::NONE.fill(BAR).corner_radius(ROUND).inner_margin(Margin::same(gap::M as i8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(Label::new(RichText::new(raw).monospace().size(text::SMALL).color(TEXT_SECONDARY)).wrap().selectable(true));
        });
    }
}

/// A failed download or program: what happened, what to do, and the raw text under Details.
pub fn failure(ui: &mut Ui, what: &str, raw: &str) {
    note(ui, DANGER, &format!("{what} {}", network_advice(raw)));
    details(ui, raw);
}

/// What to do about a failed download or web request, from its raw text.
pub fn network_advice(raw: &str) -> &'static str {
    let raw = raw.to_ascii_lowercase();
    if raw.contains("certificate") || raw.contains("unknownissuer") {
        "The secure connection was refused. Check the computer's clock, proxy or antivirus, then try again."
    } else if ["proxy", "dns", "connect", "timed out", "timeout", "resolve", "network"].iter().any(|k| raw.contains(k)) {
        "Check the internet connection, then try again."
    } else {
        "Try again in a while."
    }
}

/// The last lines that a program said, the newest at the bottom, in a place that is `height` high from the start. `empty` shows
/// before the first one. Its lines can be marked and copied.
pub fn terminal(ui: &mut Ui, id: &str, lines: &[String], empty: &str, height: f32) {
    Frame::NONE.fill(BACKGROUND).corner_radius(ROUND).inner_margin(gap::M).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ScrollArea::vertical().id_salt(id).max_height(height).min_scrolled_height(height).auto_shrink(false).stick_to_bottom(true).show(
            ui,
            |ui| {
                if lines.is_empty() {
                    ui.label(RichText::new(empty).color(TEXT_MUTED));
                }
                for line in &lines[lines.len().saturating_sub(MOST_LINES)..] {
                    let is_mistake = line.starts_with("fatal:") || line.starts_with("error:");
                    let ink = if is_mistake { DANGER } else { TEXT_SECONDARY };
                    ui.add(Label::new(RichText::new(line).monospace().color(ink)).wrap());
                }
            },
        );
    });
}

/// How far a piece of work is, `done` from 0 to 1, with a line about it in the bar.
pub fn progress(ui: &mut Ui, done: f32, words: &str) -> Response {
    ui.add(ProgressBar::new(done).corner_radius(ROUND).fill(TEXT_SELECTION).text(RichText::new(words).color(TEXT)))
}

/// A card in the middle of a place that has nothing to show now.
///
/// ```ignore
/// if Card::empty("No layers yet", "Add one to start drawing.").action("Add a layer").show(ui, rect) == Some(0) { ... }
/// ```
#[must_use = "call `show`"]
pub struct Card<'a> {
    icon: Icon,
    colour: Color32,
    title: &'a str,
    about: &'a str,
    actions: Vec<(&'a str, Option<Icon>)>,
    part: bool,
    small_print: &'a str,
    details: &'a str,
}

impl<'a> Card<'a> {
    /// A card for something of its own: `about` says what to do, under `title`.
    pub fn new(icon: Icon, colour: Color32, title: &'a str, about: &'a str) -> Self {
        Card { icon, colour, title, about, actions: Vec::new(), part: false, small_print: "", details: "" }
    }
    /// Nothing here yet.
    pub fn empty(title: &'a str, about: &'a str) -> Self {
        Self::new(Icon::Empty, TEXT_MUTED, title, about)
    }
    /// Something is on its way.
    pub fn loading(title: &'a str, about: &'a str) -> Self {
        Self::new(Icon::Sync, INFO, title, about)
    }
    /// Something failed. `details` is the raw text, folded away.
    pub fn error(title: &'a str, about: &'a str, details: &'a str) -> Self {
        Card { details, ..Self::new(Icon::Warning, DANGER, title, about) }.action("Try again")
    }
    /// No network. `waits` names what has to wait for it.
    pub fn offline(about: &'a str) -> Self {
        let card = Self::new(Icon::Globe, TEXT_SECONDARY, "Online extras are off", about);
        card.action("Check again").small_print("Saving and exporting are not affected")
    }
    /// A file that was used is gone. Its actions are to find it (0) or to leave its place blank (1).
    pub fn missing_file(title: &'a str, about: &'a str) -> Self {
        Self::new(Icon::Folder, GROUP_1, title, about).action("Find file…").action("Leave blank")
    }
    /// Another icon than its kind has.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }
    /// A button. The first is the main action.
    pub fn action(mut self, name: &'a str) -> Self {
        self.actions.push((name, None));
        self
    }
    /// [`Card::action`] with an icon.
    pub fn action_with_icon(mut self, icon: Icon, name: &'a str) -> Self {
        self.actions.push((name, Some(icon)));
        self
    }
    /// It fills only a part of a screen, whose main action is elsewhere: no button is the filled one.
    pub fn part(mut self) -> Self {
        self.part = true;
        self
    }
    /// A line in small print under the buttons.
    pub fn small_print(mut self, words: &'a str) -> Self {
        self.small_print = words;
        self
    }

    /// Draws it in the middle of `rect`. Gives the button that was clicked.
    pub fn show(self, ui: &mut Ui, rect: Rect) -> Option<usize> {
        let wide = CARD_WIDEST.min(rect.width() - 2.0 * gap::L).max(120.0);
        let high = if self.details.is_empty() { CARD_H } else { CARD_H + DETAILS_H };
        let place = Rect::from_center_size(rect.center(), vec2(wide, high.min(rect.height())));
        ui.scope_builder(UiBuilder::new().max_rect(place), |ui| ui.vertical_centered(|ui| self.content(ui)).inner).inner
    }

    /// What is on the card, one under the other.
    fn content(self, ui: &mut Ui) -> Option<usize> {
        disc(ui, self.icon, self.colour, DISC);
        ui.add_space(gap::M);
        ui.label(RichText::new(self.title).size(text::HEADING).color(TEXT));
        if !self.about.is_empty() {
            ui.add_space(gap::S);
            ui.label(RichText::new(self.about).color(TEXT_SECONDARY));
        }
        ui.add_space(gap::L);
        let clicked = self.buttons(ui);
        if !self.small_print.is_empty() {
            ui.add_space(gap::M);
            ui.label(RichText::new(self.small_print).size(text::SMALL).color(TEXT_MUTED));
        }
        if !self.details.is_empty() {
            ui.add_space(gap::M);
            details(ui, self.details);
        }
        clicked
    }

    /// The buttons in the middle, by the width they had in the last frame: in one row, or under each other where the row
    /// has no room.
    fn buttons(&self, ui: &mut Ui) -> Option<usize> {
        let key = ui.next_auto_id().with("card_buttons");
        let known: f32 = ui.data(|d| d.get_temp(key)).unwrap_or(0.0);
        let mut clicked = None;
        let mut width = 0.0;
        let mut each = |ui: &mut Ui| {
            for (i, (name, icon)) in self.actions.iter().enumerate() {
                let button = if i == 0 && !self.part { Button::main(*name) } else { Button::new(*name) };
                let button = if let Some(icon) = icon { button.with_icon(*icon) } else { button };
                let resp = button.show(ui);
                width += resp.rect.width() + if i > 0 { gap::M } else { 0.0 };
                if resp.clicked() {
                    clicked = Some(i);
                }
            }
        };
        if known > ui.available_width() {
            each(ui);
        } else {
            ui.horizontal(|ui| {
                let before = (ui.available_width() - known) / 2.0;
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(before);
                ui.spacing_mut().item_spacing.x = gap::M;
                each(ui);
            });
        }
        if (known - width).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(key, width));
            steady::draw_again(ui.ctx(), "the buttons of a card are measured: now they go in the middle");
        }
        clicked
    }
}

/// An icon on a round ground.
fn disc(ui: &mut Ui, icon: Icon, colour: Color32, across: f32) {
    let (at, _) = ui.allocate_exact_size(Vec2::splat(across), Sense::hover());
    ui.painter().circle_filled(at.center(), across / 2.0, BAR);
    icon.draw(ui.painter(), at.center(), colour);
}

/// An empty list or panel: a small [`Card::empty`] without buttons, in the flow of the panel.
pub fn empty_note(ui: &mut Ui, icon: Icon, title: &str, about: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(gap::M);
        disc(ui, icon, TEXT_MUTED, DISC_SMALL);
        ui.add_space(gap::S);
        ui.add(Label::new(RichText::new(title).color(TEXT)).wrap());
        if !about.is_empty() {
            ui.add(Label::new(RichText::new(about).color(TEXT_SECONDARY)).wrap());
        }
        ui.add_space(gap::M);
    });
}

/// A list that is on its way: a title, a thin bar (`done`, 0 to 1, when that is known) and the shapes of `rows` rows.
/// True when Cancel was clicked.
pub fn loading_list(ui: &mut Ui, title: &str, about: &str, done: Option<f32>, rows: usize) -> bool {
    let cancel = ui.horizontal(|ui| {
        ui.label(RichText::new(title).color(TEXT));
        ui.label(RichText::new(about).size(text::SMALL).color(TEXT_MUTED));
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| Button::quiet("Cancel").tip("Stop loading").show(ui).clicked())
            .inner
    });
    let (bar, resp) = ui.allocate_exact_size(vec2(ui.available_width(), THIN), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, ui.is_enabled(), title));
    ui.painter().rect_filled(bar, THIN / 2.0, SEPARATOR);
    if let Some(done) = done {
        let filled = Rect::from_min_size(bar.min, vec2(bar.width() * done.clamp(0.0, 1.0), THIN));
        ui.painter().rect_filled(filled, THIN / 2.0, TEXT_SECONDARY);
    }
    ui.add_space(gap::M);
    for i in 0..rows {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        // Lines of different lengths, the same ones every time.
        let part = 0.35 + 0.05 * ((i * 7 + 3) % 10) as f32;
        let icon = Rect::from_center_size(pos2(row.left() + ICON / 2.0, row.center().y), Vec2::splat(ICON));
        let left = icon.right() + gap::M;
        let line = vec2(((row.right() - left) * part).max(ICON), text::SMALL);
        ui.painter().rect_filled(icon, ROUND, CONTROL);
        ui.painter().rect_filled(Rect::from_min_size(pos2(left, row.center().y - line.y / 2.0), line), line.y / 2.0, CONTROL);
    }
    cancel.inner
}
