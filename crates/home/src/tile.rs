//! The tiles of Home: a module, a recent file, a free place for a pin.
use egui::{Align2, FontId, Id, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use kiln_controls::{by_hand, text};
use kiln_look::colours::{BACKGROUND, SEPARATOR, TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::sizes::{BORDER, ICON, ROUND, gap, text as size};
use kiln_look::{Icon, State, fonts, keys, states};
use kiln_window::Kind;

/// How high a tile is.
pub const HIGH: f32 = 54.0;
/// Where its text begins.
const TEXT_AT: f32 = 2.0 * gap::L + ICON;
/// Narrower than this, a tile has no room for its keys.
const KEYS_FROM: f32 = 150.0;

/// Places for `count` tiles in as many columns as fit, each at least `least` wide and no more than `most` in a row.
pub fn grid(ui: &mut Ui, count: usize, least: f32, most: usize) -> Vec<Rect> {
    let width = ui.available_width();
    let columns = (((width + gap::M) / (least + gap::M)) as usize).clamp(1, most.max(1));
    let wide = (width - gap::M * (columns - 1) as f32) / columns as f32;
    let rows = count.div_ceil(columns);
    let (all, _) = ui.allocate_exact_size(vec2(width, rows as f32 * (HIGH + gap::M) - gap::M), Sense::hover());
    let at = |i: usize| all.min + vec2((i % columns) as f32 * (wide + gap::M), (i / columns) as f32 * (HIGH + gap::M));
    (0..count).map(|i| Rect::from_min_size(at(i), vec2(wide, HIGH))).collect()
}

/// A tile that opens something in a module.
pub struct Tile<'a> {
    pub kind: &'static Kind,
    pub name: &'a str,
    /// The line under the name. None: the name stands in the middle. Empty: its place is kept, so that nothing moves when it is known.
    pub about: Option<&'a str>,
    /// The keys that open it.
    pub keys: &'a str,
}

impl Tile<'_> {
    /// Draws it in `rect`. It can be clicked and dragged.
    pub fn show(&self, ui: &Ui, rect: Rect, id: Id) -> Response {
        let resp = by_hand::at(ui, rect, id, Sense::click_and_drag(), self.name);
        if resp.gained_focus() {
            resp.scroll_to_me(None);
        }
        self.draw(ui.painter(), rect, State::of(&resp, false));
        states::focus_ring(ui, &resp);
        resp
    }

    /// Draws how it looks, also under the pointer while it is dragged.
    pub fn draw(&self, p: &Painter, rect: Rect, state: State) {
        states::press_tile(p, rect, state);
        let middle = rect.center().y;
        self.kind.icon.draw(p, pos2(rect.left() + gap::L + ICON / 2.0, middle), self.kind.colour);
        let mut right = rect.right() - gap::M;
        if !self.keys.is_empty() && rect.width() >= KEYS_FROM {
            right -= keys::draw(p, pos2(right, middle), self.keys, TEXT_MUTED) + gap::S;
        }
        let left = rect.left() + TEXT_AT;
        let name = text::one_line(p, self.name, FontId::new(size::BODY, fonts::medium()), TEXT, right - left);
        let apart = if self.about.is_some() { gap::M } else { 0.0 };
        p.galley(pos2(left, middle - apart - name.size().y / 2.0), name, TEXT);
        if let Some(about) = self.about {
            let about = text::one_line(p, about, FontId::proportional(size::SMALL), TEXT_SECONDARY, right - left);
            p.galley(pos2(left, middle + apart - about.size().y / 2.0), about, TEXT_SECONDARY);
        }
    }
}

/// Draws a free place for a pinned module. `is_over`: one is dragged over it.
pub fn free(p: &Painter, rect: Rect, is_over: bool) {
    let ink = if is_over { TEXT } else { TEXT_MUTED };
    p.rect_filled(rect, ROUND, BACKGROUND);
    p.rect_stroke(rect, ROUND, Stroke::new(BORDER, if is_over { TEXT_MUTED } else { SEPARATOR }), StrokeKind::Inside);
    Icon::Pin.draw(p, pos2(rect.left() + gap::L + ICON / 2.0, rect.center().y), ink);
    let at = pos2(rect.left() + TEXT_AT, rect.center().y);
    p.with_clip_rect(rect.intersect(p.clip_rect())).text(
        at,
        Align2::LEFT_CENTER,
        "Drag a module here",
        FontId::proportional(size::BODY),
        ink,
    );
}
