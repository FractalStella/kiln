//! What Kiln tells the user: a note at the bottom for some seconds, and a page with everything it said since it started.
use crate::module::Request;
use egui::{
    Align, Align2, Area, Color32, Context, Frame, Id, Key, Label, Layout, Margin, Modifiers, Order, RichText, ScrollArea, Sense, Ui,
    ViewportId, vec2,
};
use kiln_base::time::{ago, unix_now};
use kiln_controls::{Button, button, by_hand, message};
use kiln_look::colours::*;
use kiln_look::sizes::{ROUND, STATUS, gap, text};
use kiln_look::{Icon, card};
use std::time::{Duration, Instant};

/// Older ones fall off the end.
const KEPT: usize = 100;
/// The widest a note and a message on the page get: easy to read.
const NOTE_WIDTH: f32 = 420.0;
const PAGE_WIDTH: f32 = 900.0;

/// What a message is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Done,
    Warning,
    Error,
}

impl Level {
    /// Its name.
    pub fn word(self) -> &'static str {
        match self {
            Level::Info => "Info",
            Level::Done => "Done",
            Level::Warning => "Warning",
            Level::Error => "Error",
        }
    }
    /// The colour of its icon.
    pub fn colour(self) -> Color32 {
        match self {
            Level::Info => INFO,
            Level::Done => SUCCESS,
            Level::Warning => WARNING,
            Level::Error => DANGER,
        }
    }
    fn icon(self) -> Icon {
        match self {
            Level::Info => Icon::Info,
            Level::Done => Icon::Check,
            Level::Warning | Level::Error => Icon::Warning,
        }
    }
    /// How long a note about it stays: as long as it takes to read, and to act on.
    fn stays(self) -> Duration {
        Duration::from_secs(match self {
            Level::Error => 10,
            Level::Warning => 7,
            Level::Info | Level::Done => 4,
        })
    }
    /// Whether the user has to do something about it.
    fn is_trouble(self) -> bool {
        matches!(self, Level::Warning | Level::Error)
    }
}

/// One message.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub level: Level,
    pub words: String,
    /// The raw text of a program or an error. Only the page shows it.
    pub details: Option<String>,
    /// Where it leads to, and the name of the button for that. Only the note has it.
    pub lead: Option<(String, Request)>,
    /// When it was said last, in Unix seconds.
    pub at: i64,
}

impl Message {
    /// As it is copied.
    fn as_text(&self) -> String {
        let details = self.details.as_ref().map(|details| format!("\n{details}")).unwrap_or_default();
        format!("{}: {}{details}", self.level.word(), self.words)
    }
}

/// All of them, newest first, and the one that shows as a note.
#[derive(Debug, Default)]
pub struct Messages {
    list: Vec<Message>,
    note: Option<(Message, Instant)>,
    /// The window that the note is about, when it is about one.
    about: Option<ViewportId>,
}

/// What the user did with a note or the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Pressed {
    OpenPage,
    Go(Request),
    Close,
}

impl Messages {
    /// All of them, newest first.
    pub fn list(&self) -> &[Message] {
        &self.list
    }
    /// The one that shows as a note.
    pub fn note(&self) -> Option<&Message> {
        self.note.as_ref().map(|(message, _)| message)
    }

    /// Adds one. Said again, it moves to the top instead of filling the list. Good news does not hide a note about trouble.
    pub fn say(&mut self, level: Level, words: impl Into<String>, details: Option<String>) {
        self.add(Message { level, words: words.into(), details, lead: None, at: unix_now() });
    }

    /// Adds one with a button with this name, which does `request`.
    pub(crate) fn lead(&mut self, words: String, name: String, request: Request) {
        self.add(Message { level: Level::Info, words, details: None, lead: Some((name, request)), at: unix_now() });
    }

    fn add(&mut self, message: Message) {
        let level = message.level;
        self.list.retain(|other| other.words != message.words);
        self.list.insert(0, message.clone());
        self.list.truncate(KEPT);
        if level.is_trouble() || self.note().is_none_or(|note| !note.level.is_trouble()) {
            (self.note, self.about) = (Some((message, Instant::now() + level.stays())), None);
        }
    }

    /// Adds one about something that happened in this window.
    pub(crate) fn say_in(&mut self, window: ViewportId, level: Level, words: String, details: Option<String>) {
        self.say(level, words.clone(), details);
        if self.note().is_some_and(|note| note.words == words) {
            self.about = Some(window);
        }
    }

    /// Whether the note belongs in the window that is drawn: the one that the user is in. While that is another program,
    /// such as the one something was dragged from, it is the window that the note is about, or else the main one.
    pub(crate) fn is_here(&self, ctx: &Context) -> bool {
        ctx.input(|i| {
            let windows = &i.raw.viewports;
            if windows.values().any(|window| window.focused == Some(true)) {
                return i.viewport().focused == Some(true);
            }
            let about = self.about.filter(|window| windows.contains_key(window));
            i.raw.viewport_id == about.unwrap_or(ViewportId::ROOT)
        })
    }

    /// Draws the note at the bottom, over the status bar's edge. It stays while the pointer is on it.
    pub(crate) fn show_note(&mut self, ctx: &Context) -> Option<Pressed> {
        let (message, until) = self.note.as_mut()?;
        let now = Instant::now();
        if *until <= now {
            self.note = None;
            return None;
        }
        let mut pressed = None;
        let place = Area::new(Id::unique("kiln_note")).order(Order::Tooltip).anchor(Align2::RIGHT_BOTTOM, vec2(-gap::L, -STATUS - gap::L));
        let shown = place.show(ctx, |ui| {
            card().inner_margin(Margin::same(gap::M as i8)).show(ui, |ui| {
                ui.set_max_width(NOTE_WIDTH.min(ctx.content_rect().width() - gap::XXL * 2.0));
                ui.horizontal_top(|ui| {
                    let (icon, _) = ui.allocate_exact_size(vec2(gap::XL, gap::XL), Sense::hover());
                    message.level.icon().draw(ui.painter(), icon.center(), message.level.colour());
                    // The text and what it can lead to stand left of the ×, however long it is.
                    let room = ui.available_width() - gap::XXL - gap::M;
                    ui.vertical(|ui| {
                        ui.set_max_width(room);
                        ui.add(Label::new(RichText::new(&message.words).color(TEXT)).wrap());
                        if let Some((name, request)) = &message.lead
                            && Button::new(name).show(ui).clicked()
                        {
                            pressed = Some(Pressed::Go(request.clone()));
                        }
                        if message.level.is_trouble() && button::link(ui, "Show all messages").clicked() {
                            pressed = Some(Pressed::OpenPage);
                        }
                    });
                    if Button::icon(Icon::Close, "Close this message").small().show(ui).clicked() {
                        pressed = Some(Pressed::Close);
                    }
                });
            });
        });
        if shown.response.contains_pointer() {
            *until = (*until).max(now + Duration::from_secs(1));
        }
        ctx.request_repaint_after(until.saturating_duration_since(now));
        if pressed.is_some() {
            self.note = None;
        }
        pressed
    }

    /// Draws the page over the whole window. True when the user leaves it.
    pub(crate) fn show_page(&self, ctx: &Context) -> bool {
        let screen = ctx.content_rect();
        // A menu that is open closes first.
        let mut closes = !egui::Popup::is_any_open(ctx) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let area = Area::new(page_id()).fixed_pos(screen.min).order(Order::Foreground);
        area.show(ctx, |ui| {
            // Neither the Tab key nor a click reaches what is under it.
            ctx.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
            ui.set_min_size(screen.size());
            ui.painter().rect_filled(screen, 0.0, BACKGROUND);
            by_hand::at(ui, screen, page_id().with("ground"), Sense::click_and_drag(), "Messages");
            let inside = egui::UiBuilder::new().max_rect(screen.shrink(gap::L)).layout(Layout::top_down(Align::Min));
            ui.scope_builder(inside, |ui| closes |= self.page(ui));
        });
        closes
    }

    /// What is on the page. True when its button closes it.
    fn page(&self, ui: &mut Ui) -> bool {
        let mut closes = false;
        ui.horizontal(|ui| {
            closes = Button::icon(Icon::Left, "Back").tip("Closes this page").keys("Esc").show(ui).clicked();
            ui.label(RichText::new("Messages").size(text::TITLE).color(TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let copy = Button::new("Copy all").with_icon(Icon::Copy).on_if(!self.list.is_empty()).why_off("There is nothing to copy");
                if copy.show(ui).clicked() {
                    ui.ctx().copy_text(self.list.iter().map(Message::as_text).collect::<Vec<_>>().join("\n\n"));
                }
            });
        });
        ui.add_space(gap::M);
        if self.list.is_empty() {
            message::empty_note(ui, Icon::Info, "No messages yet", "What Kiln tells you stays here until it closes.");
            return closes;
        }
        let now = unix_now();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for message in &self.list {
                ui.push_id(&message.words, |ui| row(ui, message, now));
                ui.add_space(gap::M);
            }
        });
        closes
    }
}

/// The id of the page.
pub(crate) fn page_id() -> Id {
    Id::unique("kiln_messages")
}

/// One message on the page.
fn row(ui: &mut Ui, message: &Message, now: i64) {
    Frame::NONE.fill(BAR).corner_radius(ROUND).inner_margin(gap::M).show(ui, |ui| {
        ui.set_width(ui.available_width().min(PAGE_WIDTH));
        ui.horizontal_top(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if Button::icon(Icon::Copy, "Copy this message").small().show(ui).clicked() {
                    ui.ctx().copy_text(message.as_text());
                }
                ui.label(RichText::new(ago(message.at, now)).size(text::SMALL).color(TEXT_MUTED));
                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    ui.label(RichText::new(message.level.word()).strong().color(message.level.colour()));
                    ui.add(Label::new(RichText::new(&message.words).color(TEXT)).wrap().selectable(true));
                });
            });
        });
        if let Some(details) = &message.details {
            message::details(ui, details);
        }
    });
}
