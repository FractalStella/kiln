//! The list of suggestions under the caret and the call that is being typed above it. The languages say what is in them.
use std::ops::Range;

use egui::{Align2, Area, Color32, Context, FontId, Id, Key, Label, Margin, Modifiers, Order, Pos2, RichText, Role, Sense, Ui, pos2, vec2};
use kiln_controls::by_hand;
use kiln_controls::text::width;
use kiln_look::colours::{ACCENT, GROUP_2, GROUP_4, GROUP_5, GROUP_6, GROUP_7, SEPARATOR, TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{BORDER, CONTROL, ICON, gap, text};
use kiln_look::states::{State, row};
use kiln_look::{Icon, card};

use crate::letters::length;

/// What a suggestion is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Function,
    Method,
    Property,
    Variable,
    Signal,
    Type,
    Keyword,
    Other,
}

impl Is {
    pub fn colour(self) -> Color32 {
        match self {
            Is::Function | Is::Method => GROUP_6,
            Is::Property | Is::Variable => GROUP_5,
            Is::Signal => GROUP_7,
            Is::Type => GROUP_4,
            Is::Keyword => GROUP_2,
            Is::Other => TEXT_SECONDARY,
        }
    }
    fn icon(self) -> Icon {
        match self {
            Is::Function | Is::Method => Icon::Function,
            Is::Property | Is::Variable => Icon::Variable,
            Is::Signal => Icon::Trigger,
            Is::Type => Icon::Cube,
            Is::Keyword => Icon::Key,
            Is::Other => Icon::Text,
        }
    }
    fn word(self) -> &'static str {
        match self {
            Is::Function => "func",
            Is::Method => "method",
            Is::Property => "property",
            Is::Variable => "var",
            Is::Signal => "signal",
            Is::Type => "type",
            Is::Keyword => "keyword",
            Is::Other => "",
        }
    }
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub is: Is,
    pub name: String,
    /// More about it, shown under the list while it is chosen.
    pub detail: String,
}

/// What taking a suggestion writes, and how many signs into it the caret goes. A function comes as `name(`: it gets its
/// other bracket, or none when one already follows.
pub fn completed(name: &str, next: Option<char>) -> (String, usize) {
    match name.strip_suffix('(') {
        Some(bare) if next == Some('(') => (bare.to_owned(), length(bare)),
        Some(_) if next.is_none_or(|c| c.is_whitespace() || ")]},:;.".contains(c)) => (format!("{name})"), length(name)),
        _ => (name.to_owned(), length(name)),
    }
}

/// How many rows are in view.
const ROWS: usize = 10;

/// What the user did with the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Take(usize),
    Close,
}

/// Takes the keys of an open list, so that the editor does not hear them: up and down choose, Enter and Tab take, Esc
/// closes. Call it before the editor is drawn. `editor` is the id of that editor: without the keyboard, the keys are for
/// something else, such as the find bar.
pub fn keys(ctx: &Context, editor: Id, chosen: &mut usize, rows: usize) -> Option<Pick> {
    if rows == 0 || !ctx.memory(|memory| memory.has_focus(editor)) {
        return None;
    }
    *chosen = (*chosen).min(rows - 1);
    ctx.input_mut(|i| {
        let mut pressed = |key| i.consume_key(Modifiers::NONE, key);
        if pressed(Key::ArrowDown) {
            *chosen = (*chosen + 1) % rows;
        }
        if pressed(Key::ArrowUp) {
            *chosen = (*chosen + rows - 1) % rows;
        }
        if pressed(Key::Enter) || pressed(Key::Tab) {
            return Some(Pick::Take(*chosen));
        }
        pressed(Key::Escape).then_some(Pick::Close)
    })
}

/// The rows in view: the chosen one is in the middle, except at the ends.
fn in_view(chosen: usize, rows: usize) -> Range<usize> {
    let from = chosen.saturating_sub(ROWS / 2).min(rows.saturating_sub(ROWS));
    from..(from + ROWS).min(rows)
}

/// Draws the list below `at`, the bottom of the caret. Gives the row that was clicked.
pub fn list(ctx: &Context, id: Id, at: Pos2, rows: &[Suggestion], chosen: usize) -> Option<usize> {
    if rows.is_empty() {
        return None;
    }
    let area = Area::new(id).order(Order::Foreground).fixed_pos(at);
    area.show(ctx, |ui| card().inner_margin(Margin::same(gap::S as i8)).show(ui, |ui| draw_rows(ui, id, rows, chosen)).inner).inner
}

fn draw_rows(ui: &mut Ui, id: Id, rows: &[Suggestion], chosen: usize) -> Option<usize> {
    let (code, small) = (FontId::monospace(text::BODY), FontId::proportional(text::SMALL));
    let shown = in_view(chosen, rows.len());
    let widest = |of: &dyn Fn(&Suggestion) -> f32| rows[shown.clone()].iter().map(of).fold(0.0, f32::max);
    let p = ui.painter().clone();
    let names = widest(&|row| width(&p, &row.name, code.clone()));
    let words = widest(&|row| width(&p, row.is.word(), small.clone()));
    let room = gap::M * 3.0 + ICON + names + gap::L + words;
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut clicked = None;
    for n in shown {
        let one = &rows[n];
        let (_, rect) = ui.allocate_space(vec2(room, CONTROL));
        let resp = by_hand::at_chosen(ui, rect, id.with(n), Role::ListBoxOption, &one.name, n == chosen);
        row(&p, rect, State::of(&resp, n == chosen));
        let left = rect.left() + gap::M;
        one.is.icon().draw(&p, pos2(left + ICON / 2.0, rect.center().y), one.is.colour());
        let ink = if n == chosen { TEXT } else { TEXT_SECONDARY };
        p.text(pos2(left + ICON + gap::M, rect.center().y), Align2::LEFT_CENTER, &one.name, code.clone(), ink);
        p.text(pos2(rect.right() - gap::M, rect.center().y), Align2::RIGHT_CENTER, one.is.word(), small.clone(), TEXT_MUTED);
        if resp.clicked() {
            clicked = Some(n);
        }
    }
    if let Some(one) = rows.get(chosen).filter(|one| !one.detail.is_empty()) {
        ui.add_space(gap::S);
        let (line, _) = ui.allocate_exact_size(vec2(room, BORDER), Sense::hover());
        p.rect_filled(line, 0.0, SEPARATOR);
        ui.add_space(gap::S);
        ui.horizontal(|ui| {
            ui.add_space(gap::M);
            ui.set_max_width(room - gap::M * 2.0);
            let detail = RichText::new(&one.detail).font(FontId::monospace(text::SMALL)).color(TEXT_MUTED);
            // A row does not wrap by itself.
            ui.add(Label::new(detail).wrap());
        });
        ui.add_space(gap::S);
    }
    clicked
}

/// The call that is being typed, above `at`, the top of the caret. The part between the other two is the value that the
/// caret is in.
pub fn call(ctx: &Context, id: Id, at: Pos2, (before, now, after): (&str, &str, &str)) {
    let area = Area::new(id).order(Order::Foreground).pivot(Align2::LEFT_BOTTOM).fixed_pos(at - vec2(0.0, gap::S));
    area.interactable(false).show(ctx, |ui| {
        card().inner_margin(Margin::symmetric(gap::M as i8, gap::S as i8)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.horizontal(|ui| {
                for (part, ink) in [(before, TEXT_SECONDARY), (now, ACCENT), (after, TEXT_SECONDARY)] {
                    ui.label(RichText::new(part).font(FontId::monospace(text::BODY)).color(ink));
                }
            });
        });
    });
}
