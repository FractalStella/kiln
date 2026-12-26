//! The one search (Ctrl+K, Ctrl+P, F3): how its rows are ranked and how its list is drawn. What is in it, and what a
//! picked row does, is the shell's (`app/shell/search.rs`); a module hands it commands through `Source`, which lists
//! them without the module being open.
use crate::theme::{self, look};
use eframe::egui::{self, Align2, Color32, FontId, Key, Modifiers, pos2, vec2};

/// A row of the list. Its height and the field's room are fixed, so the window can follow the results exactly.
const ROW_H: f32 = 26.0;
/// The list is as tall as its rows, up to this many; more scroll.
const MOST_ROWS: usize = 13;
/// How many near names are offered when nothing matches.
const CLOSEST: usize = 5;
/// Two names are near when this share of their letter pairs is the same.
const NEAR: f32 = 0.3;
const ICON_X: f32 = 14.0;
const NAME_X: f32 = 28.0;
const STAR_W: f32 = 22.0;
/// Where the window starts: under the top bar and a module's two rows (its bar and tool options), so it covers neither.
const TOP: f32 = theme::size::TOP_BAR + 2.0 * theme::size::BAR + 16.0;

/// The window's title and id; the usage count files its controls under Kiln by it.
pub const TITLE: &str = "Search";

/// What stands before a name.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
    None,
    Glyph(&'static str),
    /// A module, in its group's colour.
    Module(Color32),
}

/// One thing that can be found.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub mark: Mark,
    /// What it is, or where it lives: "Project", "Model tool".
    pub kind: String,
    /// Its keys, drawn as caps; "" for none.
    pub keys: String,
    /// More words that find it (what a module is for), ranked after every match of the name.
    pub words: String,
    /// Whether it is a favourite, for what can be one.
    pub star: Option<bool>,
    /// Of a module that is not on screen: found by typing, left out of the list before anything is typed.
    pub far: bool,
}

impl Entry {
    pub fn new(name: impl Into<String>, kind: impl Into<String>) -> Entry {
        Entry { name: name.into(), mark: Mark::None, kind: kind.into(), keys: String::new(), words: String::new(), star: None, far: false }
    }

    pub fn icon(mut self, id: &'static str) -> Entry {
        self.mark = if id.is_empty() { Mark::None } else { Mark::Glyph(id) };
        self
    }

    pub fn keys(mut self, keys: impl Into<String>) -> Entry {
        self.keys = keys.into();
        self
    }

    pub fn words(mut self, words: impl Into<String>) -> Entry {
        self.words = words.into();
        self
    }
}

/// A command a tab runs by `Tab::run_command(id)`.
#[derive(Clone, Debug)]
pub struct Command {
    pub id: String,
    pub name: String,
    pub icon: &'static str,
    pub keys: &'static str,
    /// More words that find it, "" for none.
    pub words: &'static str,
    /// A tool to pick rather than a command to run.
    pub tool: bool,
    /// Whether it can be a favourite.
    pub star: bool,
}

/// Where a tab's favourites are kept, by command name.
pub struct Stars {
    pub has: fn(&str) -> bool,
    pub toggle: fn(&str),
}

/// The commands of a tab that can be listed without opening it.
pub struct Source {
    pub tab: &'static str,
    pub list: fn() -> Vec<Command>,
    pub stars: Option<&'static Stars>,
}

fn plain(name: &str) -> String {
    name.trim_end_matches('…').trim().to_lowercase()
}

fn word_starts(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(word))
}

/// How well `query` (lower case) finds an entry; lower is better, None not at all: the whole name, the start of the
/// name, the start of its words, inside it, and last its other words and kind.
fn tier(query: &str, e: &Entry) -> Option<u8> {
    let name = plain(&e.name);
    let words: Vec<&str> = query.split_whitespace().collect();
    if name == query {
        Some(0)
    } else if name.starts_with(query) {
        Some(1)
    } else if words.iter().all(|w| word_starts(&name, w)) {
        Some(2)
    } else if words.iter().all(|w| name.contains(w)) {
        Some(3)
    } else {
        let all = format!("{name} {} {}", e.words, e.kind).to_lowercase();
        words.iter().all(|w| all.contains(w)).then_some(4)
    }
}

/// The entries `query` finds, best first; equals keep the order they were listed in. With nothing typed, every entry
/// near at hand, favourites first.
pub fn rank(query: &str, entries: &[Entry]) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<(u8, usize)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            if query.is_empty() { (!e.far).then_some((u8::from(e.star != Some(true)), i)) } else { tier(&query, e).map(|t| (t, i)) }
        })
        .collect();
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| f.1).collect()
}

fn pairs(text: &str) -> std::collections::HashSet<(char, char)> {
    let c: Vec<char> = text.chars().filter(|c| c.is_alphanumeric()).collect();
    c.windows(2).map(|p| (p[0], p[1])).collect()
}

/// The names nearest to a query that finds nothing (a typing slip), best first.
pub fn closest(query: &str, entries: &[Entry]) -> Vec<usize> {
    let want = pairs(&query.to_lowercase());
    let mut near: Vec<(f32, usize)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let has = pairs(&plain(&e.name));
            let share = 2.0 * want.intersection(&has).count() as f32 / (want.len() + has.len()).max(1) as f32;
            (share >= NEAR).then_some((share, i))
        })
        .collect();
    near.sort_by(|a, b| b.0.total_cmp(&a.0));
    near.into_iter().take(CLOSEST).map(|n| n.1).collect()
}

/// The open search.
#[derive(Default)]
pub struct Search {
    pub query: String,
    /// The picked row.
    pub sel: usize,
    /// Opened by typing: the cursor still has to go behind what was typed.
    pub seeded: bool,
    /// The height above the list, measured when drawn; 0 before.
    pub head: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    None,
    /// The entry at this index was picked.
    Pick(usize),
    /// Its star was clicked.
    Star(usize),
    Close,
}

/// Draws the search over everything and answers what was done in it.
pub fn show(ctx: &egui::Context, search: &mut Search, entries: &[Entry]) -> Answer {
    let mut found = rank(&search.query, entries);
    let nothing = found.is_empty();
    if nothing {
        found = closest(&search.query, entries);
    }
    let (down, up, enter, esc) = ctx.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    if down {
        search.sel += 1;
    }
    if up {
        search.sel = search.sel.saturating_sub(1);
    }
    search.sel = search.sel.min(found.len().saturating_sub(1));
    let mut answer = match found.get(search.sel) {
        Some(&i) if enter => Answer::Pick(i),
        _ => Answer::None,
    };
    let room = ctx.content_rect().size();
    let width = (room.x - 40.0).max(160.0).min(480.0);
    let top = ctx.content_rect().top() + TOP;
    let head = if search.head > 0.0 { search.head } else { 2.0 * ROW_H + 12.0 };
    let margin = ctx.global_style().spacing.window_margin.bottomf();
    let rows = (found.len() + usize::from(nothing)).max(1).min(MOST_ROWS);
    let list_h = (rows as f32 * ROW_H).min((room.y - TOP - head - margin - 20.0).max(ROW_H));
    // The shared dialog's look: a title strip, and the rest of Kiln dimmed behind.
    crate::ui::dialog::dim(ctx, egui::Id::unique(TITLE));
    let win = crate::ui::window::Window::new(TITLE)
        .id(egui::Id::unique(TITLE))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .fixed_size(vec2(width, head + list_h + margin))
        .anchor(Align2::CENTER_TOP, vec2(0.0, TOP))
        .show(ctx, |ui| {
            let field =
                ui.add(theme::kit::TextEdit::search(&mut search.query, "Find a file, tool or command").desired_width(f32::INFINITY));
            field.request_focus();
            if std::mem::take(&mut search.seeded) {
                let mut state = egui::text_edit::TextEditState::load(ui.ctx(), field.id).unwrap_or_default();
                let end = egui::text::CCursor::new(egui::text::CharIndex(search.query.chars().count()));
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                state.store(ui.ctx(), field.id);
            }
            let typed = field.changed();
            if typed {
                search.sel = 0;
                ui.ctx().request_repaint();
            }
            ui.separator();
            search.head = ui.cursor().top() - top;
            ui.spacing_mut().item_spacing.y = 0.0;
            theme::short_scroll(ui.spacing_mut(), list_h);
            egui::ScrollArea::vertical().max_height(list_h).min_scrolled_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
                if nothing {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), egui::Sense::hover());
                    let text = if found.is_empty() { "Nothing matches" } else { "Nothing matches. Closest:" };
                    let font = FontId::proportional(theme::text::BODY);
                    ui.painter().text(rect.left_center() + vec2(NAME_X, 0.0), Align2::LEFT_CENTER, text, font, theme::TEXT_MUTED);
                }
                for (n, &i) in found.iter().enumerate() {
                    let on = n == search.sel;
                    let (resp, star) = row(ui, &entries[i], on);
                    if on && (down || up || typed) {
                        resp.scroll_to_me(None);
                    }
                    if star {
                        answer = Answer::Star(i);
                    } else if resp.clicked() {
                        answer = Answer::Pick(i);
                    }
                }
            });
        });
    let outside = win
        .is_some_and(|w| ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !w.response.rect.contains(p))));
    if esc || outside { Answer::Close } else { answer }
}

/// One row: the mark and the name at the left; the kind, the keys and the star at the right. Also answers whether the
/// star was clicked.
fn row(ui: &mut egui::Ui, e: &Entry, selected: bool) -> (egui::Response, bool) {
    let size = vec2(ui.available_width(), ROW_H);
    let (rect, resp) = theme::kit::hand_drawn_selected(ui, size, egui::Sense::click(), &e.name, selected);
    let hovered = ui.rect_contains_pointer(rect);
    look::row(ui.painter(), rect, look::State::row(selected, hovered));
    let mid = rect.center().y;
    let mut right = rect.right() - 6.0;
    let mut starred = false;
    if let Some(on) = e.star {
        let at = egui::Rect::from_center_size(pos2(right - STAR_W / 2.0, mid), vec2(STAR_W, ROW_H));
        let tip = if on { "Remove from quick favourites (Q)" } else { "Add to quick favourites (Q)" };
        let hit = theme::kit::name(ui, ui.interact(at, resp.id.with("star"), egui::Sense::click()), tip);
        let ink = if on || hit.hovered() { theme::TEXT } else { theme::TEXT_MUTED };
        theme::glyph(ui.painter(), "star", at.center(), ink);
        if on {
            ui.painter().circle_filled(at.center(), 3.0, ink);
        }
        starred = hit.on_hover_text(tip).clicked();
    }
    // Every row keeps the star's place, so kinds and keys line up.
    right -= STAR_W + 4.0;
    let p = ui.painter();
    if !e.keys.is_empty() {
        right -= theme::keycaps(p, pos2(right, mid), &e.keys, theme::TEXT_MUTED) + 8.0;
    }
    let small = FontId::proportional(theme::text::SMALL);
    let kind = p.text(pos2(right, mid), Align2::RIGHT_CENTER, &e.kind, small, theme::TEXT_MUTED);
    match e.mark {
        Mark::None => {}
        Mark::Glyph(id) => theme::glyph(p, id, pos2(rect.left() + ICON_X, mid), theme::TEXT_SECONDARY),
        Mark::Module(colour) => {
            p.rect_filled(egui::Rect::from_center_size(pos2(rect.left() + ICON_X, mid), vec2(14.0, 10.0)), 2.0, colour);
        }
    }
    let name = egui::Rect::from_min_max(
        pos2(rect.left() + NAME_X, rect.top()),
        pos2((kind.left() - 8.0).max(rect.left() + NAME_X), rect.bottom()),
    );
    let font = FontId::proportional(theme::text::BODY);
    p.with_clip_rect(name).text(name.left_center(), Align2::LEFT_CENTER, &e.name, font, theme::TEXT);
    (resp, starred)
}

#[cfg(test)]
#[path = "../../tests/unit/ui/search/tests.rs"]
mod tests;
