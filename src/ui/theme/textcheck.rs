use super::*;

pub fn elide(p: &egui::Painter, text: &str, font: &egui::FontId, max_w: f32, middle: bool) -> String {
    let width = |s: &str| p.layout_no_wrap(s.to_string(), font.clone(), TEXT).size().x;
    if text.is_empty() || width(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    if max_w < width("…") {
        return String::new();
    }
    let build = |keep: usize| -> String {
        if !middle {
            let mut s: String = chars[..keep.min(n)].iter().collect();
            s.push('…');
            return s;
        }
        let tail = (keep / 2).min(n);
        let head = keep - tail;
        let mut s: String = chars[..head.min(n)].iter().collect();
        s.push('…');
        s.extend(chars[n - tail..].iter());
        s
    };
    let (mut lo, mut hi) = (0usize, n);
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if width(&build(mid)) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    build(lo)
}

/// Use for any text painted into a fixed box (cards, tiles, graph nodes): `painter.text` draws past the box's edge.
pub fn text_fit(
    p: &egui::Painter,
    at: egui::Pos2,
    align: egui::Align2,
    text: &str,
    font: egui::FontId,
    color: Color32,
    max_w: f32,
    middle: bool,
) -> egui::Rect {
    let s = elide(p, text, &font, max_w.max(0.0), middle);
    p.text(at, align, s, font, color)
}

/// `out` without the texts under an opaque fill drawn after them that is larger than `wide` by `tall`.
#[cfg(test)]
pub fn uncovered(out: &egui::FullOutput, wide: f32, tall: f32) -> egui::FullOutput {
    // A frame with a shadow is a list of shapes, its fill among them.
    fn fills(shape: &Shape, found: &mut Vec<Rect>) {
        match shape {
            Shape::Vec(list) => list.iter().for_each(|inner| fills(inner, found)),
            Shape::Rect(r) if r.fill.a() == 255 && r.blur_width == 0.0 => found.push(r.rect),
            _ => {}
        }
    }
    let mut walls: Vec<(usize, Rect)> = vec![];
    for (k, c) in out.shapes.iter().enumerate() {
        let mut found = vec![];
        fills(&c.shape, &mut found);
        walls.extend(found.into_iter().filter(|r| r.width() > wide && r.height() > tall).map(|r| (k, r.intersect(c.clip_rect))));
    }
    let shapes = out
        .shapes
        .iter()
        .enumerate()
        .filter(|(k, c)| match &c.shape {
            egui::epaint::Shape::Text(t) => {
                !walls.iter().any(|(at, wall)| at > k && wall.intersects(t.visual_bounding_rect().intersect(c.clip_rect).shrink(2.0)))
            }
            _ => true,
        })
        .map(|(_, c)| c.clone())
        .collect();
    egui::FullOutput { shapes, ..Default::default() }
}

// Only the tests use this.
#[cfg(test)]
pub fn text_overlaps(out: &egui::FullOutput) -> Vec<String> {
    fn collect(shape: &Shape, clip: Rect, found: &mut Vec<(Rect, String)>, cropped: &mut Vec<String>) {
        match shape {
            Shape::Vec(list) => {
                for inner in list {
                    collect(inner, clip, found, cropped);
                }
            }
            Shape::Text(text) => {
                let raw: String = text.galley.text().to_string();
                if raw.trim().is_empty() || text.opacity_factor <= 0.01 {
                    return;
                }
                for row in &text.galley.rows {
                    if row.row.glyphs.is_empty() {
                        continue;
                    }
                    // Per row and without the leading space: galley.rect of a label inside a wrapped layout also covers the widgets before it, which gives false overlaps.
                    let full: Rect = row.rect_without_leading_space().translate(text.pos.to_vec2());
                    let visible: Rect = full.intersect(clip);
                    if visible.width() > 2.0 && visible.height() > 2.0 {
                        found.push((visible, raw.clone()));
                    }
                    let small_box: bool = clip.width() < 260.0 && clip.height() < 260.0 && clip.width() > 8.0;
                    if small_box
                        && full.width() * full.height() > 1.0
                        && (visible.width() * visible.height()) / (full.width() * full.height()) < 0.88
                        && visible.width() > 0.0
                    {
                        cropped.push(format!("{raw:?} is cropped by its box {:?} (text {:?})", clip, full));
                    }
                }
            }
            _ => {}
        }
    }
    let mut found: Vec<(Rect, String)> = Vec::new();
    let mut cropped: Vec<String> = Vec::new();
    for clipped in &out.shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut found, &mut cropped);
    }
    let mut report: Vec<String> = Vec::new();
    for a in 0..found.len() {
        for b in (a + 1)..found.len() {
            let (ra, ta) = &found[a];
            let (rb, tb) = &found[b];
            if ta == tb {
                continue;
            }
            let both: Rect = ra.intersect(*rb);
            if both.width() <= 0.0 || both.height() <= 0.0 {
                continue;
            }
            let area: f32 = both.width() * both.height();
            let small: f32 = (ra.width() * ra.height()).min(rb.width() * rb.height());
            if small > 0.0 && area / small > 0.2 && both.width() > 3.0 && both.height() > 3.0 {
                report.push(format!("{ta:?} {:?} overlaps {tb:?} {:?}", ra, rb));
            }
        }
    }
    let _ = cropped;
    report
}

#[cfg(test)]
pub fn long_text(out: &egui::FullOutput, longest: usize) -> Vec<String> {
    fn walk(shape: &Shape, clip: Rect, longest: usize, found: &mut Vec<String>) {
        match shape {
            Shape::Vec(list) => {
                for inner in list {
                    walk(inner, clip, longest, found);
                }
            }
            Shape::Text(text) => {
                let seen: Rect = text.visual_bounding_rect().intersect(clip);
                if text.opacity_factor <= 0.01 || seen.width() <= 2.0 || seen.height() <= 2.0 {
                    return;
                }
                for piece in text.galley.text().split('\n') {
                    if piece.trim().chars().count() > longest {
                        found.push(piece.trim().to_string());
                    }
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &out.shapes {
        walk(&clipped.shape, clipped.clip_rect, longest, &mut found);
    }
    found
}

#[cfg(test)]
pub fn small_text(out: &egui::FullOutput, floor: f32) -> Vec<String> {
    fn walk(shape: &Shape, clip: Rect, floor: f32, found: &mut Vec<String>) {
        match shape {
            Shape::Vec(list) => {
                for inner in list {
                    walk(inner, clip, floor, found);
                }
            }
            Shape::Text(text) => {
                let seen: Rect = text.visual_bounding_rect().intersect(clip);
                if text.opacity_factor <= 0.01 || seen.width() <= 2.0 || seen.height() <= 2.0 {
                    return;
                }
                for section in &text.galley.job.sections {
                    let piece: &str = &text.galley.job.text[section.byte_range.start.0..section.byte_range.end.0];
                    if section.format.font_id.size < floor && !piece.trim().is_empty() {
                        found.push(format!("{:.1} pt {:?}", section.format.font_id.size, piece.trim()));
                    }
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &out.shapes {
        walk(&clipped.shape, clipped.clip_rect, floor, &mut found);
    }
    found
}

#[cfg(test)]
pub fn text_cropped(out: &egui::FullOutput) -> Vec<String> {
    fn walk(shape: &Shape, clip: Rect, cropped: &mut Vec<String>) {
        match shape {
            Shape::Vec(list) => {
                for inner in list {
                    walk(inner, clip, cropped);
                }
            }
            Shape::Text(text) => {
                let raw: String = text.galley.text().to_string();
                if raw.trim().is_empty() {
                    return;
                }
                for row in &text.galley.rows {
                    if row.row.glyphs.is_empty() {
                        continue;
                    }
                    let full: Rect = row.rect_without_leading_space().translate(text.pos.to_vec2());
                    let visible: Rect = full.intersect(clip);
                    let small_box: bool = clip.width() < 260.0 && clip.height() < 260.0 && clip.width() > 8.0;
                    if small_box
                        && full.width() * full.height() > 1.0
                        && visible.width() > 0.0
                        && (visible.width() * visible.height()) / (full.width() * full.height()) < 0.88
                    {
                        cropped.push(format!("{raw:?} is cropped by its box {:?}", clip));
                    }
                }
            }
            _ => {}
        }
    }
    let mut cropped: Vec<String> = Vec::new();
    for clipped in &out.shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut cropped);
    }
    cropped.sort();
    cropped.dedup();
    cropped
}

#[cfg(test)]
// egui panics in debug when a test drops a FullOutput with texture updates: test frames go through here, and screenshot helpers apply the updates then clear textures_delta.
pub fn run_headless(ctx: &egui::Context, input: egui::RawInput, f: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let mut out = ctx.run_ui(input, f);
    out.textures_delta.clear();
    out
}
