use super::*;

/// Words a keyboard shortcut starts with.
const MODIFIERS: &[&str] = &["Ctrl", "Shift", "Alt", "Cmd", "Esc", "Enter", "Space", "Tab", "Del", "Delete", "Home", "End"];
/// Space inside a key cap, either side of its text.
const CAP_PAD: f32 = 4.0;
/// Height of a key cap.
const CAP_H: f32 = 16.0;
/// Corner radius of a key cap.
const CAP_ROUND: f32 = 3.0;
/// Gap between two key caps of one shortcut.
const CAP_GAP: f32 = 2.0;

fn is_function_key(word: &str) -> bool {
    word.strip_prefix('F').is_some_and(|n| !n.is_empty() && n.len() <= 2 && n.chars().all(|c| c.is_ascii_digit()))
}

/// Splits a label that ends in a shortcut ("Duplicate   Ctrl+D", "Search  Ctrl K") into the label and the keys.
/// The shortcut is what follows the last run of two or more spaces, when it starts with a modifier or a function key.
/// A label without one comes back whole, with empty keys.
pub fn split_keys(text: &str) -> (&str, &str) {
    let Some(at) = text.trim_end().rfind("  ") else { return (text, "") };
    let keys = text[at..].trim();
    let first = keys.split(['+', ' ']).next().unwrap_or("");
    if MODIFIERS.contains(&first) || is_function_key(first) { (text[..at].trim_end(), keys) } else { (text, "") }
}

/// The separate keys of a shortcut: "Ctrl+Shift+G" and "Ctrl Shift G" are both Ctrl, Shift, G.
pub fn key_names(keys: &str) -> Vec<&str> {
    keys.split(['+', ' ']).filter(|k| !k.is_empty()).collect()
}

fn cap_galleys(p: &egui::Painter, keys: &str, colour: Color32) -> Vec<std::sync::Arc<egui::Galley>> {
    key_names(keys).into_iter().map(|k| p.layout_no_wrap(k.to_string(), FontId::proportional(crate::theme::text::SMALL), colour)).collect()
}

fn caps_width(caps: &[std::sync::Arc<egui::Galley>]) -> f32 {
    let inner: f32 = caps.iter().map(|g| g.size().x + CAP_PAD * 2.0).sum();
    inner + CAP_GAP * caps.len().saturating_sub(1) as f32
}

/// The width [`keycaps`] takes for `keys`, to size a button before drawing it.
pub fn keycaps_width(p: &egui::Painter, keys: &str) -> f32 {
    caps_width(&cap_galleys(p, keys, TEXT_MUTED))
}

/// Draws a shortcut as small outlined key caps, one per key, starting at `left_center`. Returns the width used.
pub fn keycaps(p: &egui::Painter, left_center: Pos2, keys: &str, colour: Color32) -> f32 {
    let caps = cap_galleys(p, keys, colour);
    let mut x = left_center.x;
    for g in &caps {
        let w = g.size().x + CAP_PAD * 2.0;
        let r = egui::Rect::from_min_size(pos2(x, left_center.y - CAP_H / 2.0), vec2(w, CAP_H));
        p.rect_stroke(r, CAP_ROUND, Stroke::new(1.0, a(colour, 140)), StrokeKind::Inside);
        p.galley(pos2(x + CAP_PAD, left_center.y - g.size().y / 2.0), g.clone(), colour);
        x += w + CAP_GAP;
    }
    caps_width(&caps)
}
