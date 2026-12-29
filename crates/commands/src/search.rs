//! The one search: what finds an entry, in which order, and how the list is drawn. What can be found, and what happens to
//! what was picked, is up to the window.
use egui::{
    Align, Align2, Color32, Context, FontId, Id, Key, Layout, Modifiers, Order, Rect, Response, ScrollArea, Sense, Ui, UiBuilder, pos2,
    vec2,
};
use kiln_base::text::search;
use kiln_controls::{Button, Field, Window, by_hand, dialog, menu, message, text::one_line, window};
use kiln_look::colours::*;
use kiln_look::sizes::{BAR as BAR_H, ICON, ROW, TOP_BAR, gap, text};
use kiln_look::states::{self, State};
use kiln_look::{Icon, keys};
use std::collections::HashSet;

/// The rows in sight; more scroll.
const ROWS: f32 = 13.0;
/// How many near names are offered when nothing is found.
const CLOSEST: usize = 5;
/// Two names are near when this share of their pairs of letters is the same.
const NEAR: f32 = 0.3;
const WIDTH: f32 = 480.0;
/// Where a name begins.
const NAME: f32 = gap::S + ICON + gap::M;
/// Under the top bar and two rows of a module's own bars, so it covers none of them.
const TOP: f32 = TOP_BAR + 2.0 * BAR_H + gap::XL;
/// The title of the window, the field and the line under it: what the list does not get of the height.
const ABOVE_LIST: f32 = 102.0;

/// Something that can be found.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub name: String,
    pub icon: Option<(Icon, Color32)>,
    /// What it is, or where: "Project", "Model tool".
    pub kind: String,
    pub keys: String,
    /// More words that find it, after everything that is found by name.
    pub words: String,
    /// Whether it is a favourite, for what can be one.
    pub favourite: Option<bool>,
    /// It is not listed before something is typed: a command of a module that is not on the screen.
    pub far: bool,
}

/// The open search.
#[derive(Clone, Debug, Default)]
pub struct Search {
    pub typed: String,
    /// The chosen row.
    chosen: usize,
    /// It was drawn before.
    shown: bool,
}

/// What the user did with the search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Done {
    /// Picked this entry.
    Picked(usize),
    /// Clicked the star of this entry.
    Starred(usize),
    Closed,
}

/// The places of the entries that `typed` finds, best first: by name, then by their other words. With nothing typed, all
/// that are near at hand, the favourites first.
pub fn found(typed: &str, entries: &[Entry]) -> Vec<usize> {
    if typed.trim().is_empty() {
        let (first, rest): (Vec<_>, Vec<_>) =
            (0..entries.len()).filter(|i| !entries[*i].far).partition(|i| entries[*i].favourite == Some(true));
        return [first, rest].concat();
    }
    let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
    let mut found = search(typed, &names);
    let by_name: HashSet<usize> = found.iter().copied().collect();
    let typed = typed.to_lowercase();
    let by_words = |entry: &Entry| {
        let all = format!("{} {} {}", entry.name, entry.words, entry.kind).to_lowercase();
        typed.split_whitespace().all(|word| all.contains(word))
    };
    found.extend((0..entries.len()).filter(|i| !by_name.contains(i) && by_words(&entries[*i])));
    found
}

/// The entries whose names are nearest to words that find nothing, best first: a slip of the finger.
pub fn closest(typed: &str, entries: &[Entry]) -> Vec<usize> {
    let pairs = |text: &str| -> HashSet<(char, char)> {
        let letters: Vec<char> = text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        letters.windows(2).map(|two| (two[0], two[1])).collect()
    };
    let wanted = pairs(typed);
    let share = |entry: &Entry| {
        let own = pairs(&entry.name);
        2.0 * wanted.intersection(&own).count() as f32 / (wanted.len() + own.len()).max(1) as f32
    };
    let mut near: Vec<(f32, usize)> = entries.iter().map(share).zip(0..).filter(|(share, _)| *share >= NEAR).collect();
    near.sort_by(|a, b| b.0.total_cmp(&a.0));
    near.into_iter().take(CLOSEST).map(|(_, i)| i).collect()
}

impl Search {
    /// Opened by typing these letters.
    pub fn with(typed: impl Into<String>) -> Self {
        Search { typed: typed.into(), ..Self::default() }
    }

    /// Draws it over everything. Call it in every frame until it is closed or something is picked.
    pub fn show(&mut self, ctx: &Context, entries: &[Entry]) -> Option<Done> {
        let mut rows = found(&self.typed, entries);
        let nothing = rows.is_empty();
        if nothing {
            rows = closest(&self.typed, entries);
        }
        let id = Id::unique("kiln_search");
        let words = id.with("words");
        // Tab goes to the rows and their stars, which hear Enter themselves.
        let typing = ctx.memory(|m| m.focused().is_none_or(|has| has == words));
        let [down, up, enter] =
            [Key::ArrowDown, Key::ArrowUp, Key::Enter].map(|key| typing && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)));
        self.chosen = if up { self.chosen.saturating_sub(1) } else { self.chosen + usize::from(down) };
        self.chosen = self.chosen.min(rows.len().saturating_sub(1));
        let mut done = rows.get(self.chosen).filter(|_| enter).map(|i| Done::Picked(*i));
        dialog::dim(ctx, id);
        let room = ctx.content_rect().size();
        // The same for every number of rows, so nothing moves while the user types.
        let height = (ROWS * ROW).min(room.y - TOP - ABOVE_LIST - gap::XL).max(ROW);
        let window = Window::new("Search").id(id).collapsible(false).order(Order::Foreground).anchor(Align2::CENTER_TOP, vec2(0.0, TOP));
        let size = vec2(window::fit_width(ctx, WIDTH), height + ABOVE_LIST);
        let shown = window.fixed_size(size).show(ctx, |ui| {
            let field = Field::search(&mut self.typed, "Find a file, tool or command").id(words).width(f32::INFINITY).show(ui);
            if !std::mem::replace(&mut self.shown, true) {
                // Behind the letters that opened it.
                kiln_controls::keyboard::select_from(ui.ctx(), words, self.typed.chars().count());
            }
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            if field.changed() {
                self.chosen = 0;
                ui.ctx().request_repaint();
            }
            ui.separator();
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().max_height(height).min_scrolled_height(height).auto_shrink(false).show(ui, |ui| {
                if nothing && rows.is_empty() {
                    message::empty_note(ui, Icon::Search, "Nothing found", "Try another word, or fewer letters.");
                } else if nothing {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                    let at = rect.left_center() + vec2(NAME, 0.0);
                    ui.painter().text(at, Align2::LEFT_CENTER, "Nothing found. The closest:", FontId::proportional(text::BODY), TEXT_MUTED);
                }
                for (row, &i) in rows.iter().enumerate() {
                    let chosen = row == self.chosen;
                    let (resp, starred) = draw(ui, &entries[i], chosen);
                    if chosen && (down || up || field.changed()) {
                        resp.scroll_to_me(None);
                    }
                    if starred {
                        done = Some(Done::Starred(i));
                    } else if resp.clicked() {
                        done = Some(Done::Picked(i));
                    }
                }
            });
        });
        let closed = shown.is_some_and(|window| menu::leaves(ctx, window.response.rect));
        if closed { Some(Done::Closed) } else { done }
    }
}

/// One row: its icon and name at the left; what it is, its keys and its star at the right. Says too whether the star was
/// clicked.
fn draw(ui: &mut Ui, entry: &Entry, chosen: bool) -> (Response, bool) {
    let resp = by_hand::area_chosen(ui, vec2(ui.available_width(), ROW), Sense::click(), &entry.name, chosen);
    let rect = resp.rect;
    states::row(ui.painter(), rect, State::row(chosen, ui.rect_contains_pointer(rect)));
    let y = rect.center().y;
    // Every row keeps the place of the star, so what stands before it lines up.
    let star = Rect::from_min_max(pos2(rect.right() - ROW, rect.top()), rect.max);
    let mut starred = false;
    if let Some(on) = entry.favourite {
        let name = if on { "Remove from favourites" } else { "Add to favourites" };
        let mut place =
            ui.new_child(UiBuilder::new().max_rect(star).layout(Layout::left_to_right(Align::Center)).id_salt((&entry.name, &entry.kind)));
        starred = Button::icon(Icon::Star, name).small().chosen(on).show(&mut place).clicked();
    }
    let p = ui.painter();
    let mut right = star.left() - gap::S;
    if !entry.keys.is_empty() {
        right -= keys::draw(p, pos2(right, y), &entry.keys, TEXT_MUTED) + gap::M;
    }
    let left = rect.left() + NAME;
    let kind = one_line(p, &entry.kind, FontId::proportional(text::SMALL), TEXT_MUTED, (right - left) / 2.0);
    right -= kind.size().x;
    p.galley(pos2(right, y - kind.size().y / 2.0), kind, TEXT_MUTED);
    let name = one_line(p, &entry.name, FontId::proportional(text::BODY), TEXT, right - gap::M - left);
    p.galley(pos2(left, y - name.size().y / 2.0), name, TEXT);
    if let Some((icon, colour)) = entry.icon {
        icon.draw(p, pos2(rect.left() + gap::S + ICON / 2.0, y), colour);
    }
    (resp, starred)
}
