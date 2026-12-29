//! What a frame shows: its texts, fills, and what is wrong with them.
use egui::{Color32, FullOutput, Rect, Shape, epaint::ClippedShape};

/// Every shape, those inside other shapes too, with the part of the screen it may draw on.
fn each(out: &FullOutput, mut add: impl FnMut(&Shape, Rect)) {
    fn walk(shape: &Shape, clip: Rect, add: &mut impl FnMut(&Shape, Rect)) {
        match shape {
            Shape::Vec(inner) => inner.iter().for_each(|shape| walk(shape, clip, add)),
            shape => add(shape, clip),
        }
    }
    for ClippedShape { shape, clip_rect, .. } in &out.shapes {
        walk(shape, *clip_rect, &mut add);
    }
}

/// Every shape, those inside other shapes too.
pub fn flat(out: &FullOutput) -> Vec<Shape> {
    let mut all = Vec::new();
    each(out, |shape, _| all.push(shape.clone()));
    all
}

/// Every text and where it stands.
pub fn texts(shapes: &[Shape]) -> Vec<(String, Rect)> {
    let text = |shape: &Shape| match shape {
        Shape::Text(text) => Some((text.galley.text().to_owned(), text.galley.rect.translate(text.pos.to_vec2()))),
        _ => None,
    };
    shapes.iter().filter_map(text).filter(|(words, _)| !words.trim().is_empty()).collect()
}

/// The rectangles filled with a colour.
pub fn fills(shapes: &[Shape], colour: Color32) -> Vec<Rect> {
    let fill = |shape: &Shape| match shape {
        Shape::Rect(rect) if rect.fill == colour => Some(rect.rect),
        _ => None,
    };
    shapes.iter().filter_map(fill).collect()
}

/// One row of a text on the screen.
struct Line {
    words: String,
    /// All of it, and the part that is not cut away.
    full: Rect,
    seen: Rect,
    clip: Rect,
    size: f32,
}

/// The rows of text in sight. What an opaque fill larger than a control covers later is not: a window over the page.
fn lines(out: &FullOutput) -> Vec<Line> {
    const COVER: f32 = 150.0;
    let mut lines: Vec<Line> = Vec::new();
    each(out, |shape, clip| match shape {
        Shape::Rect(rect) if rect.fill.a() == 255 && rect.blur_width == 0.0 && rect.rect.width().min(rect.rect.height()) > COVER => {
            let wall = rect.rect.intersect(clip);
            lines.retain(|line| !wall.intersects(line.seen.shrink(2.0)));
        }
        Shape::Text(text) if text.opacity_factor > 0.01 => {
            for row in text.galley.rows.iter().filter(|row| !row.row.glyphs.is_empty()) {
                // Of the row, without the space before it: the whole text of a wrapped label also covers what stands before it.
                let full = row.rect_without_leading_space().translate(text.pos.to_vec2());
                let seen = full.intersect(clip);
                let words = row.row.text();
                if seen.width() > 2.0 && seen.height() > 2.0 && !words.trim().is_empty() {
                    let size = text.galley.job.sections.iter().map(|part| part.format.font_id.size).fold(f32::MAX, f32::min);
                    lines.push(Line { words, full, seen, clip, size });
                }
            }
        }
        _ => {}
    });
    lines
}

/// Texts that stand on each other.
pub fn overlaps(out: &FullOutput) -> Vec<String> {
    let lines = lines(out);
    let mut wrong = Vec::new();
    for (i, a) in lines.iter().enumerate() {
        for b in &lines[i + 1..] {
            let both = a.seen.intersect(b.seen);
            if both.width() > 3.0 && both.height() > 3.0 && both.area() > 0.2 * a.seen.area().min(b.seen.area()) {
                wrong.push(format!("{:?} {:?} overlaps {:?} {:?}", a.words, a.seen, b.words, b.seen));
            }
        }
    }
    wrong
}

/// Texts cut off at the side by the box they stand in, or by a box no higher than a few rows.
pub fn cut_off(out: &FullOutput) -> Vec<String> {
    const LOW: f32 = 60.0;
    let cut = |line: &Line| {
        let sideways = line.full.right() > line.clip.right() + 1.0 || line.full.left() < line.clip.left() - 1.0;
        sideways || (line.clip.height() < LOW && line.seen.height() < 0.88 * line.full.height())
    };
    lines(out).iter().filter(|line| cut(line)).map(|line| format!("{:?} {:?} is cut by {:?}", line.words, line.full, line.clip)).collect()
}

/// Texts smaller than the smallest size.
pub fn small(out: &FullOutput, least: f32) -> Vec<String> {
    lines(out).iter().filter(|line| line.size < least).map(|line| format!("{:?} is {} high", line.words, line.size)).collect()
}
