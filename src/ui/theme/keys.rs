use super::*;

/// Words that name a key.
const MODIFIERS: &[&str] =
    &["Ctrl", "Shift", "Alt", "Cmd", "Esc", "Enter", "Space", "Tab", "Del", "Delete", "Home", "End", "Num", "Numpad"];
/// Space inside a key cap, either side of its text.
const CAP_PAD: f32 = SPACE_S;
/// Gap between two key caps of one shortcut.
const CAP_GAP: f32 = SPACE_XS;
/// Height of a key cap (docs/design.md, Key caps).
const CAP_H: f32 = 16.0;
/// Corner radius of a key cap (docs/design.md, Key caps).
const CAP_ROUND: f32 = 3.0;
/// Alpha of a key cap's outline, drawn in its text colour (docs/design.md, Key caps).
const CAP_OUTLINE_ALPHA: u8 = 140;

/// Stands between shortcuts that do the same: "Delete / Backspace".
pub const OR: &str = " / ";

pub(crate) fn is_function_key(word: &str) -> bool {
    word.strip_prefix('F').is_some_and(|n| !n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit()))
}

/// Punctuation keys a shortcut can use ("Ctrl+.").
const PUNCTUATION_KEYS: &str = "+.,/;[]-=`'\\:|?!{}";

/// One letter, digit or punctuation key on its own: "Frame it   F", "Ctrl+.".
fn is_single_key(word: &str) -> bool {
    let mut c = word.chars();
    c.next().is_some_and(|k| k.is_ascii_uppercase() || k.is_ascii_digit() || PUNCTUATION_KEYS.contains(k)) && c.next().is_none()
}

/// Splits a label that ends in a shortcut ("Duplicate   Ctrl+D", "Search  Ctrl K") into the label and the keys.
/// The shortcut is what follows the last run of two or more spaces, when every key of it is a modifier or named key,
/// a function key, or one letter or digit.
/// A label without one comes back whole, with empty keys.
pub fn split_keys(text: &str) -> (&str, &str) {
    let text = text.trim_end();
    let Some(at) = text.rfind("  ") else { return (text, "") };
    let keys = text[at..].trim();
    // Every part must be a key, so "3   Delete Sprite2D" or a game named "Space Shooter" stays whole.
    if is_shortcut(keys) { (text[..at].trim_end(), keys) } else { (text, "") }
}

/// Whether every part of `keys` is a key: a modifier or named key, a function key, or one letter or digit.
/// "F12  or  Ctrl+click" is not: "or" and "click" are words.
pub fn is_shortcut(keys: &str) -> bool {
    let is_key = |k: &str| MODIFIERS.contains(&k) || is_function_key(k) || is_single_key(k);
    keys.split(OR).all(|chord| {
        let names = key_names(chord);
        !names.is_empty() && names.iter().all(|k| is_key(k))
    })
}

/// The separate keys of a shortcut: "Ctrl+Shift+G" and "Ctrl Shift G" are both Ctrl, Shift, G. A last "+" on its own is
/// the plus key ("Ctrl+Num +", "Ctrl++").
pub fn key_names(keys: &str) -> Vec<&str> {
    let plus = (keys.ends_with(" +") || keys.ends_with("++")).then_some("+");
    keys.split(['+', ' ']).filter(|k| !k.is_empty()).chain(plus).collect()
}

/// A key, or the slash between two shortcuts, which has no outline.
struct Cap {
    text: std::sync::Arc<egui::Galley>,
    pad: f32,
}

impl Cap {
    fn width(&self) -> f32 {
        self.text.size().x + self.pad * 2.0
    }
}

fn caps_of(p: &egui::Painter, keys: &str, colour: Color32) -> Vec<Cap> {
    let cap = |text: &str, pad: f32| Cap {
        text: p.layout_no_wrap(text.to_string(), FontId::proportional(crate::theme::text::SMALL), colour),
        pad,
    };
    let mut caps = Vec::new();
    for (i, chord) in keys.split(OR).enumerate() {
        if i > 0 {
            caps.push(cap(OR.trim(), 0.0));
        }
        caps.extend(key_names(chord).into_iter().map(|key| cap(key, CAP_PAD)));
    }
    caps
}

fn caps_width(caps: &[Cap]) -> f32 {
    caps.iter().map(Cap::width).sum::<f32>() + CAP_GAP * caps.len().saturating_sub(1) as f32
}

/// The width [`keycaps`] takes for `keys`, to size a button before drawing it.
pub fn keycaps_width(p: &egui::Painter, keys: &str) -> f32 {
    caps_width(&caps_of(p, keys, TEXT_MUTED))
}

/// Draws a shortcut, or several with [`OR`] between, as small outlined key caps, one per key, ending at `right_center`. Returns the width used.
pub fn keycaps(p: &egui::Painter, right_center: Pos2, keys: &str, colour: Color32) -> f32 {
    let caps = caps_of(p, keys, colour);
    let left_center = right_center - vec2(caps_width(&caps), 0.0);
    let mut x = left_center.x;
    for cap in &caps {
        let w = cap.width();
        if cap.pad > 0.0 {
            let r = egui::Rect::from_min_size(pos2(x, left_center.y - CAP_H / 2.0), vec2(w, CAP_H));
            p.rect_stroke(r, CAP_ROUND, Stroke::new(1.0, a(colour, CAP_OUTLINE_ALPHA)), StrokeKind::Inside);
        }
        p.galley(pos2(x + cap.pad, left_center.y - cap.text.size().y / 2.0), cap.text.clone(), colour);
        x += w + CAP_GAP;
    }
    caps_width(&caps)
}
