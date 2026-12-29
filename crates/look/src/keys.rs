//! Shortcuts drawn as small key caps: "Ctrl+D" is two keys with an outline (`docs/design.md`, Key caps).
use crate::colours::{TEXT_MUTED, faded};
use crate::sizes::{BORDER, gap, text};
use egui::{Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use std::sync::Arc;

/// Space inside a key cap, either side of its text.
const CAP_PAD: f32 = gap::S;
/// Gap between two key caps of one shortcut.
const CAP_GAP: f32 = gap::XS;
/// Height of a key cap.
const CAP_H: f32 = 16.0;
/// Corner radius of a key cap.
const CAP_ROUND: f32 = 3.0;
/// Alpha of a key cap's outline, drawn in its text colour.
const CAP_OUTLINE_ALPHA: u8 = 140;

/// Stands between shortcuts that do the same: "Delete / Backspace".
pub const OR: &str = " / ";

/// The separate keys of a shortcut: "Ctrl+Shift+G" and "Ctrl Shift G" are both Ctrl, Shift, G. A last "+" on its own is
/// the plus key ("Ctrl+Num +", "Ctrl++").
pub fn key_names(keys: &str) -> Vec<&str> {
    let plus = (keys.ends_with(" +") || keys.ends_with("++")).then_some("+");
    keys.split(['+', ' ']).filter(|k| !k.is_empty()).chain(plus).collect()
}

/// A key, or the slash between two shortcuts, which has no outline.
struct Cap {
    text: Arc<Galley>,
    pad: f32,
}

impl Cap {
    /// The room it takes.
    fn width(&self) -> f32 {
        self.text.size().x + self.pad * 2.0
    }
}

/// The caps of `keys`, one for each key.
fn caps_of(p: &Painter, keys: &str, colour: Color32) -> Vec<Cap> {
    let cap = |text: &str, pad: f32| Cap { text: p.layout_no_wrap(text.to_string(), FontId::proportional(text::SMALL), colour), pad };
    let mut caps = Vec::new();
    for (i, chord) in keys.split(OR).enumerate() {
        if i > 0 {
            caps.push(cap(OR.trim(), 0.0));
        }
        caps.extend(key_names(chord).into_iter().map(|key| cap(key, CAP_PAD)));
    }
    caps
}

/// The room of all caps with their gaps.
fn caps_width(caps: &[Cap]) -> f32 {
    caps.iter().map(Cap::width).sum::<f32>() + CAP_GAP * caps.len().saturating_sub(1) as f32
}

/// The width [`draw`] takes for `keys`, to size a button before drawing it.
pub fn width(p: &Painter, keys: &str) -> f32 {
    caps_width(&caps_of(p, keys, TEXT_MUTED))
}

/// Draws a shortcut, or several with [`OR`] between, as small outlined key caps, one per key, ending at `right_center`. Returns the width used.
pub fn draw(p: &Painter, right_center: Pos2, keys: &str, colour: Color32) -> f32 {
    let caps = caps_of(p, keys, colour);
    let left_center = right_center - vec2(caps_width(&caps), 0.0);
    let mut x = left_center.x;
    for cap in &caps {
        let w = cap.width();
        if cap.pad > 0.0 {
            let r = Rect::from_min_size(pos2(x, left_center.y - CAP_H / 2.0), vec2(w, CAP_H));
            p.rect_stroke(r, CAP_ROUND, Stroke::new(BORDER, faded(colour, CAP_OUTLINE_ALPHA)), StrokeKind::Inside);
        }
        p.galley(pos2(x + cap.pad, left_center.y - cap.text.size().y / 2.0), cap.text.clone(), colour);
        x += w + CAP_GAP;
    }
    caps_width(&caps)
}
