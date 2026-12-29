//! Picking one of a few: a row of choices ([`row`]), choices that need a line of explanation ([`tiles`]), and the list at
//! the side of a window that switches its pages ([`page`]).
use crate::{by_hand, text};
use egui::{Color32, FontId, Rect, Response, Role, Sense, TextStyle, Ui, WidgetInfo, pos2, vec2};
use kiln_look::colours::*;
use kiln_look::sizes::{self, CONTROL as HIGH, ICON, ICON_BUTTON, ROUND, gap};
use kiln_look::{Icon, State, fonts, states};

/// The dark edge of a row around its choices.
const EDGE: f32 = 1.0;
/// With less room than this, choices do not wrap: the place is being measured.
const WRAP_LEAST: f32 = 60.0;
const TILE_H: f32 = 48.0;

/// One of the choices of [`row`].
#[derive(Clone, Copy, Debug)]
pub struct Choice<'a, V> {
    value: V,
    name: &'a str,
    icon: Option<Icon>,
    bare: bool,
    tip: &'a str,
}

impl<'a, V> Choice<'a, V> {
    pub fn new(value: V, name: &'a str) -> Self {
        Choice { value, name, icon: None, bare: false, tip: "" }
    }
    /// Only an icon; its name shows in the tooltip.
    pub fn icon(value: V, icon: Icon, name: &'a str) -> Self {
        Choice { icon: Some(icon), bare: true, ..Self::new(value, name) }
    }
    /// An icon before the name.
    pub fn with_icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// What it means, when its name does not say enough.
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }
    /// The words on it.
    fn label(&self) -> &'a str {
        if self.bare { "" } else { self.name }
    }
    /// The room it takes around those words.
    fn around(&self) -> f32 {
        match (self.icon, self.bare) {
            (None, _) => 2.0 * gap::M,
            (_, true) => ICON_BUTTON,
            _ => 2.0 * gap::M + ICON + gap::XS,
        }
    }
}

/// A row of choices that switches a mode or a view: the one in `value` is marked, a click picks another. Wraps to more
/// lines where the room is short. True when it changed.
pub fn row<V: PartialEq + Copy>(ui: &mut Ui, value: &mut V, list: &[Choice<V>]) -> bool {
    choices(ui, value, list, false)
}

/// [`row`] across all the room there is, every choice as wide as the others: for a row of settings.
pub fn even_row<V: PartialEq + Copy>(ui: &mut Ui, value: &mut V, list: &[Choice<V>]) -> bool {
    choices(ui, value, list, true)
}

/// Where each choice goes in `room`: (index, x, line).
fn lines(widths: &[f32], room: f32) -> Vec<(usize, f32, usize)> {
    let mut out = vec![];
    let (mut x, mut row) = (0.0f32, 0usize);
    for (index, width) in widths.iter().enumerate() {
        if x > 0.0 && x + width > room + 0.5 {
            row += 1;
            x = 0.0;
        }
        out.push((index, x, row));
        x += width;
    }
    out
}

/// The same over whole lines: as many choices on each where that fits, and the room that is left shared out.
fn even_lines(widths: &mut [f32], wrapped: &[(usize, f32, usize)], room: f32) -> Vec<(usize, f32, usize)> {
    let rows = wrapped.last().map_or(1, |p| p.2 + 1);
    let per = widths.len().div_ceil(rows);
    let balanced = widths.chunks(per).all(|row| row.iter().sum::<f32>() <= room + 0.5);
    let row_of: Vec<usize> = if balanced { (0..widths.len()).map(|i| i / per).collect() } else { wrapped.iter().map(|p| p.2).collect() };
    let mut out = vec![];
    let mut x = 0.0;
    for index in 0..widths.len() {
        let row = row_of[index];
        if index == 0 || row_of[index - 1] != row {
            x = 0.0;
            let mine: Vec<usize> = (index..widths.len()).take_while(|i| row_of[*i] == row).collect();
            let extra = (room - mine.iter().map(|i| widths[*i]).sum::<f32>()).max(0.0) / mine.len() as f32;
            for i in mine {
                widths[i] += extra;
            }
        }
        out.push((index, x, row));
        x += widths[index];
    }
    out
}

/// The widths of [`even_row`]: equal shares of `room` when the widest fits one, else as they are.
fn even_widths(natural: Vec<f32>, room: f32) -> Vec<f32> {
    let share = room / natural.len().max(1) as f32;
    if natural.iter().all(|w| *w <= share) { vec![share; natural.len()] } else { natural }
}

/// Draws a row of choices.
fn choices<V: PartialEq + Copy>(ui: &mut Ui, value: &mut V, list: &[Choice<V>], even: bool) -> bool {
    let font = TextStyle::Button.resolve(ui.style());
    let avail = ui.available_width();
    let wraps = avail > WRAP_LEAST;
    let room = if wraps { avail - 2.0 * EDGE } else { f32::INFINITY };
    let labels: Vec<_> = list
        .iter()
        .map(|c| text::one_line(ui.painter(), c.label(), font.clone(), Color32::PLACEHOLDER, (room - c.around()).max(ICON)))
        .collect();
    let mut widths: Vec<f32> = labels.iter().zip(list).map(|(label, c)| label.size().x + c.around()).collect();
    if even && wraps {
        widths = even_widths(widths, room);
    }
    let mut places = lines(&widths, room);
    if places.last().is_some_and(|p| p.2 > 0) {
        places = even_lines(&mut widths, &places, room);
    }
    let count = places.last().map_or(1, |p| p.2 + 1);
    let wide = places.iter().map(|(i, x, _)| x + widths[*i]).fold(0.0f32, f32::max);
    let tall = ui.spacing().interact_size.y - 2.0 * EDGE;
    let (rect, _) = ui.allocate_exact_size(vec2(wide + 2.0 * EDGE, count as f32 * tall + 2.0 * EDGE), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, ROUND, BAR);
    let mut changed = false;
    for (((i, x, line), label), choice) in places.into_iter().zip(labels).zip(list) {
        let at = rect.min + vec2(EDGE + x, EDGE + line as f32 * tall);
        let r = Rect::from_min_size(at, vec2(widths[i], tall));
        let on = *value == choice.value;
        let resp = ui.interact(r, ui.scope_id().with(("choice", i, choice.name)), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), on, choice.name));
        let state = State::of(&resp, on);
        states::choice(&p, r, state);
        states::focus_ring(ui, &resp);
        let lead = match (choice.icon, choice.bare) {
            (None, _) => 0.0,
            (_, true) => ICON,
            _ => ICON + gap::XS,
        };
        let left = r.center().x - (lead + label.size().x) / 2.0;
        if let Some(icon) = choice.icon {
            icon.draw(&p, pos2(left + ICON / 2.0, r.center().y), state.ink());
        }
        let cut = label.elided;
        p.galley(pos2(left + lead, r.center().y - label.size().y / 2.0), label, state.ink());
        let tip = match (choice.bare || cut, choice.tip) {
            (true, "") => choice.name.to_owned(),
            (true, tip) => format!("{}: {tip}", choice.name),
            (false, tip) => tip.to_owned(),
        };
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
        if resp.clicked() && !on {
            *value = choice.value;
            changed = true;
        }
    }
    changed
}

/// One choice of [`tiles`]: a name, a line about it and an icon in the colour of its kind.
#[derive(Clone, Copy, Debug)]
pub struct Tile<'a> {
    pub name: &'a str,
    pub about: &'a str,
    pub icon: Icon,
    pub colour: Color32,
    pub tip: &'a str,
}

/// Choices that need a line of explanation each, in as many columns as fit (each at least `least` wide). Gives the one
/// that was clicked.
pub fn tiles(ui: &mut Ui, least: f32, list: &[Tile], chosen: Option<usize>) -> Option<usize> {
    let gap = gap::M;
    let room = ui.available_width().max(least);
    let columns = (((room + gap) / (least + gap)).floor() as usize).clamp(1, list.len().max(1));
    let width = (room - gap * (columns as f32 - 1.0)) / columns as f32;
    let mut hit = None;
    for (r, row) in list.chunks(columns).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (c, one) in row.iter().enumerate() {
                let i = r * columns + c;
                if tile(ui, width, one, chosen == Some(i)).clicked() {
                    hit = Some(i);
                }
            }
        });
    }
    hit
}

/// Draws one tile.
fn tile(ui: &mut Ui, width: f32, t: &Tile, chosen: bool) -> Response {
    let resp = by_hand::area_chosen(ui, vec2(width, TILE_H), Sense::click(), t.name, chosen);
    let rect = resp.rect;
    let p = ui.painter();
    states::press_tile(p, rect, State::of(&resp, chosen));
    states::focus_ring(ui, &resp);
    let y = rect.center().y;
    let ink = |colour: Color32| if resp.enabled() { colour } else { TEXT_MUTED };
    t.icon.draw(p, pos2(rect.left() + gap::L + ICON / 2.0, y), ink(t.colour));
    let x = rect.left() + 2.0 * gap::L + ICON;
    let room = rect.right() - x - gap::M;
    let name = text::one_line(p, t.name, FontId::new(sizes::text::BODY, fonts::medium()), ink(TEXT), room);
    let about = text::one_line(p, t.about, FontId::proportional(sizes::text::SMALL), ink(TEXT_SECONDARY), room);
    let cut = name.elided || about.elided;
    let apart = if t.about.is_empty() { 0.0 } else { gap::M };
    for (line, dy) in [(name, -apart), (about, apart)] {
        p.galley(pos2(x, y + dy - line.size().y / 2.0), line, TEXT);
    }
    match (cut, t.tip) {
        (true, tip) => resp.on_hover_text([t.name, t.about, tip].join("\n").trim_end().to_owned()),
        (false, "") => resp,
        (false, tip) => resp.on_hover_text(tip),
    }
}

/// One entry of a list at the side that switches pages: an icon and a name, the open one marked.
pub fn page(ui: &mut Ui, name: &str, icon: Icon, open: bool) -> Response {
    let resp = by_hand::area_chosen(ui, vec2(ui.available_width(), HIGH + gap::XS), Sense::click(), name, open);
    let (rect, state) = (resp.rect, State::of(&resp, open));
    let p = ui.painter();
    states::row(p, rect, state);
    let at = pos2(rect.left() + gap::M + ICON / 2.0, rect.center().y);
    icon.draw(p, at, state.ink());
    let left = at.x + ICON / 2.0 + gap::M;
    let label = text::one_line(p, name, FontId::proportional(sizes::text::BODY), state.ink(), rect.right() - left - gap::S);
    let cut = label.elided;
    p.galley(pos2(left, rect.center().y - label.size().y / 2.0), label, state.ink());
    states::focus_ring(ui, &resp);
    if cut { resp.on_hover_text(name) } else { resp }
}
