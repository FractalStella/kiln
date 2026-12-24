//! Picking one of a few: a row of choices (`segmented`) and choice tiles (`tiles`).
use crate::theme::*;
use eframe::egui::{self, Align2, Color32, FontId, Rect, pos2, vec2};

/// Where `segmented` puts each choice in `room`: (index, x, row).
pub fn segmented_rows(widths: &[f32], room: f32) -> Vec<(usize, f32, usize)> {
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

fn even_rows(widths: &mut [f32], wrapped: &[(usize, f32, usize)], room: f32) -> Vec<(usize, f32, usize)> {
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

/// A row of choices, `(value, label, tip)`: switches a mode or a view. Wraps to more rows where room is short.
pub fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str)]) -> bool {
    let items: Vec<(T, &str, &str, &str)> = items.iter().map(|(v, t, tip)| (*v, "", *t, *tip)).collect();
    segmented_icons(ui, value, &items)
}

/// `segmented` over text values, for settings kept as words.
pub fn segmented_str(ui: &mut egui::Ui, value: &mut String, items: &[(&str, &str, &str)]) -> bool {
    let mut at = items.iter().position(|i| i.0 == value.as_str()).unwrap_or(0);
    let list: Vec<(usize, &str, &str)> = items.iter().enumerate().map(|(i, it)| (i, it.1, it.2)).collect();
    let changed = segmented(ui, &mut at, &list);
    if changed {
        *value = items[at].0.to_string();
    }
    changed
}

/// `segmented` with an icon on each choice, `(value, glyph, label, tip)`: a choice with an empty label is the icon
/// alone (the tip names it). The chosen one looks the same whatever its icon is.
pub fn segmented_icons<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str, &str)]) -> bool {
    choices(ui, value, items, false)
}

/// `segmented_icons` across all the room there is, every choice as wide as the others: for a settings row. Where they
/// do not fit on one line it wraps as `segmented_icons` does.
pub fn segmented_even<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str, &str)]) -> bool {
    choices(ui, value, items, true)
}

/// The widths of `segmented_even`: equal shares of `room` when the widest fits one, else as they are.
pub fn even_widths(natural: &[f32], room: f32) -> Vec<f32> {
    let share = room / natural.len().max(1) as f32;
    if natural.iter().all(|w| *w <= share) { vec![share; natural.len()] } else { natural.to_vec() }
}

fn choices<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, items: &[(T, &str, &str, &str)], even: bool) -> bool {
    /// The dark edge of the row around its choices.
    const EDGE: f32 = 1.0;
    let icon_w = size::ICON + SPACE_XS;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let extra = |g: &str, t: &str| match (g.is_empty(), t.is_empty()) {
        (true, _) => 2.0 * size::GAP_M,
        (false, true) => size::ICON_BUTTON,
        (false, false) => 2.0 * size::GAP_M + icon_w,
    };
    let natural: Vec<f32> =
        items.iter().map(|(_, g, t, _)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), TEXT).size().x + extra(g, t)).collect();
    let avail = ui.available_width();
    let room = (avail - 2.0 * EDGE).max(40.0);
    let shown: Vec<String> =
        items
            .iter()
            .zip(&natural)
            .map(|((_, g, t, _), w)| {
                if *w > room && avail > 60.0 { elide(ui.painter(), t, &font, (room - extra(g, t)).max(14.0), false) } else { t.to_string() }
            })
            .collect();
    let mut ws: Vec<f32> = shown
        .iter()
        .zip(items)
        .map(|(t, (_, g, label, _))| ui.painter().layout_no_wrap(t.clone(), font.clone(), TEXT).size().x + extra(g, label))
        .collect();
    if even && avail > 60.0 {
        ws = even_widths(&ws, room);
    }
    let mut places = segmented_rows(&ws, if avail > 60.0 { room } else { f32::INFINITY });
    if places.last().is_some_and(|p| p.2 > 0) {
        places = even_rows(&mut ws, &places, room);
    }
    let rows = places.last().map_or(1, |p| p.2 + 1);
    let wide = places.iter().map(|(i, x, _)| x + ws[*i]).fold(0.0f32, f32::max);
    let tall = ui.spacing().interact_size.y - 2.0 * EDGE;
    let (rect, _) = ui.allocate_exact_size(vec2(wide + 2.0 * EDGE, rows as f32 * tall + 2.0 * EDGE), egui::Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, look::ROUND, BAR);
    let mut changed = false;
    for (i, (v, g, t, tip)) in items.iter().enumerate() {
        let (_, x, row) = places[i];
        let r = Rect::from_min_size(rect.min + vec2(EDGE + x, EDGE + row as f32 * tall), vec2(ws[i], tall));
        let on = *value == *v;
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, *t, *g)), egui::Sense::click());
        let name = if t.is_empty() { *tip } else { *t };
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, name));
        let resp = super::finish(ui, resp);
        let state = look::State::of(&resp, on);
        look::choice(&p, r, state);
        focus_ring(ui, &resp);
        let gal = p.layout_no_wrap(shown[i].clone(), font.clone(), state.ink());
        let lead = match (g.is_empty(), t.is_empty()) {
            (true, _) => 0.0,
            (false, true) => size::ICON,
            (false, false) => icon_w,
        };
        let left = r.center().x - (lead + gal.size().x) / 2.0;
        if !g.is_empty() {
            glyph(&p, g, pos2(left + size::ICON / 2.0, r.center().y), state.ink());
        }
        p.galley(pos2(left + lead, r.center().y - gal.size().y / 2.0), gal, state.ink());
        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(*tip) };
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}

/// One choice of `tiles`: a name, a line about it and an icon in the colour of its kind.
pub struct Tile<'a> {
    pub title: &'a str,
    pub about: &'a str,
    pub icon: &'a str,
    pub ink: Color32,
    pub tip: &'a str,
}

const TILE_H: f32 = 48.0;

/// Choices that need a line of explanation each, in as many columns as fit (each at least `min_w` wide). Returns the
/// one that was clicked.
pub fn tiles(ui: &mut egui::Ui, min_w: f32, items: &[Tile], selected: Option<usize>) -> Option<usize> {
    let gap = size::GAP_M;
    let avail = ui.available_width().max(min_w);
    let cols = (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, items.len().max(1));
    let w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
    let mut hit = None;
    for (r, row) in items.chunks(cols).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (c, t) in row.iter().enumerate() {
                let i = r * cols + c;
                if tile(ui, w, t, selected == Some(i)).clicked() {
                    hit = Some(i);
                }
            }
        });
    }
    hit
}

fn tile(ui: &mut egui::Ui, width: f32, t: &Tile, selected: bool) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn_selected(ui, vec2(width, TILE_H), egui::Sense::click(), t.title, selected);
    let state = look::State::of(&resp, selected);
    let p = ui.painter();
    look::tile(p, rect, state, CONTROL);
    focus_ring(ui, &resp);
    let y = rect.center().y;
    // Some tile icons are still drawn there; task 2.10 (docs/refactor.md) moves them into the one icon set.
    glyph(p, t.icon, pos2(rect.left() + size::GAP_L + size::ICON / 2.0, y), if resp.enabled() { t.ink } else { TEXT_MUTED });
    let x = rect.left() + 2.0 * size::GAP_L + size::ICON;
    let room = rect.right() - x - size::GAP_M;
    let line = |dy: f32, text: &str, font: FontId, ink: Color32| {
        text_fit(p, pos2(x, y + dy), Align2::LEFT_CENTER, text, font, ink, room, false);
    };
    let name = FontId::new(text::BODY, medium());
    if t.about.is_empty() {
        line(0.0, t.title, name, TEXT);
    } else {
        line(-size::GAP_M, t.title, name, TEXT);
        line(size::GAP_M, t.about, FontId::proportional(text::SMALL), TEXT_SECONDARY);
    }
    if t.tip.is_empty() { resp } else { resp.on_hover_text(t.tip) }
}

/// One entry of a list at the side that switches pages: an icon and a name, the chosen one marked.
pub fn side_row(ui: &mut egui::Ui, name: &str, icon: &str, chosen: bool) -> egui::Response {
    let room = vec2(ui.available_width(), size::CONTROL + SPACE_XS);
    let (rect, resp) = crate::theme::kit::hand_drawn_selected(ui, room, egui::Sense::click(), name, chosen);
    let state = crate::theme::look::State::of(&resp, chosen);
    let p = ui.painter();
    crate::theme::look::row(p, rect, state);
    let at = pos2(rect.left() + SPACE_M + size::ICON / 2.0, rect.center().y);
    glyph(p, icon, at, state.ink());
    let left = at.x + size::ICON / 2.0 + SPACE_M;
    let font = FontId::proportional(text::BODY);
    let shown = elide(p, name, &font, rect.right() - left - SPACE_S, false);
    p.text(pos2(left, rect.center().y), Align2::LEFT_CENTER, shown, font, state.ink());
    focus_ring(ui, &resp);
    resp
}
