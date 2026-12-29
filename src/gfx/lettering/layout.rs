//! Where every letter of a block stands: shaping, lines, columns, furigana, the caret's places, and the way from there to
//! the picture (warps and turning).
use super::path::{PathBuilder, Transform};
use super::{Align, Block, Fit, Look, Pt, Span, Warp, fonts};
use crate::gfx::letters::{Face, Letters};
use resvg::tiny_skia::Rect;
use std::ops::Range;
use std::sync::Arc;
use unicode_bidi::BidiClass;

/// How much heavier and how leaning a font without its own bold or italic is drawn, in ems.
pub const BOLDER: f32 = 0.035;
const LEAN: f32 = 0.21;
/// Where the middle of Latin letters is above their baseline, to centre them in a column.
const LATIN_MIDDLE: f32 = 0.36;
/// Half the room of a column, in ems.
const COLUMN_HALF: f32 = 0.6;
/// Furigana: its size and the room it takes over the letters, in ems of theirs.
const RUBY: f32 = 0.5;
const RUBY_ROOM: f32 = 0.55;

/// One letter to draw.
pub struct Glyph {
    pub face: Arc<Face>,
    pub id: ab_glyph::GlyphId,
    /// From the letter's own ems to the block's box.
    pub to: Transform,
    /// The span it belongs to.
    pub span: usize,
    /// Extra weight in pixels.
    pub thick: f32,
}

/// A line of the text (a column, when it is set in columns). `along` is where the text runs, `across` is from line to line.
pub struct Line {
    pub range: Range<usize>,
    /// The baseline, and how far the line reaches above and below it.
    pub base: f32,
    pub up: f32,
    pub down: f32,
}

/// A place the caret can stand at: before byte `at`.
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub at: usize,
    pub line: usize,
    pub along: f32,
}

/// The letters of one step of the caret and the part of their line they take.
pub struct Cell {
    pub range: Range<usize>,
    pub line: usize,
    pub along: f32,
    pub wide: f32,
}

/// A block laid out in its box, which starts at (0, 0).
pub struct Laid {
    pub size: Pt,
    pub column: bool,
    pub glyphs: Vec<Glyph>,
    /// Lines under and through letters, and the dots that stress them, with their span.
    pub marks: Vec<(super::path::Path, usize)>,
    pub lines: Vec<Line>,
    pub stops: Vec<Stop>,
    pub cells: Vec<Cell>,
    /// How long each line is.
    pub widths: Vec<f32>,
}

struct Put {
    face: Arc<Face>,
    id: ab_glyph::GlyphId,
    to: Transform,
}

/// Letters that stay together: what the font shaped from some characters.
struct Cluster {
    range: Range<usize>,
    first: char,
    last: char,
    wide: f32,
    puts: Vec<Put>,
    rtl: u8,
    span: usize,
    up: f32,
    down: f32,
    thick: f32,
}

impl Cluster {
    fn space(&self) -> bool {
        self.first.is_whitespace()
    }
}

/// A letter that stands upright in a column: Chinese, Japanese, Korean and their marks, full-width forms, pictures.
fn upright(c: char) -> bool {
    matches!(u32::from(c), 0x1100..=0x11FF | 0x2025..=0x2026 | 0x2014..=0x2015 | 0x2460..=0x24FF | 0x25A0..=0x27BF | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF01..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF
        | 0x20000..=0x3FFFF)
}

/// Marks a line must not start with, and must not end with. Characters, not a string: they are never drawn by the
/// interface's font, which the glyph test asks of every string.
const NOT_FIRST: &[char] = &[
    '、', '。', '，', '．', '・', '：', '；', '？', '！', 'ー', '」', '』', '）', '】', '〕', '〉', '》', '］', '｝', '’', '”', '…', '‥',
    '〜', 'ぁ', 'ぃ', 'ぅ', 'ぇ', 'ぉ', 'っ', 'ゃ', 'ゅ', 'ょ', 'ゎ', 'ァ', 'ィ', 'ゥ', 'ェ', 'ォ', 'ッ', 'ャ', 'ュ', 'ョ', 'ヮ', 'ヵ',
    'ヶ', '々', '!', '?', ')', ',', '.', ':', ';', ']', '}',
];
const NOT_LAST: &[char] = &['「', '『', '（', '【', '〔', '〈', '《', '［', '｛', '‘', '“', '(', '[', '{'];

/// Whether a line may end between `a` and `b`.
fn breaks(a: char, b: char) -> bool {
    if a == '\u{a0}' || b == '\u{a0}' {
        return false;
    }
    if a.is_whitespace() || a == '\u{200b}' {
        return true;
    }
    if matches!(a, '-' | '\u{2010}' | '\u{2013}') {
        return b.is_alphabetic();
    }
    let free = |c: char| upright(c) && !matches!(u32::from(c), 0x1100..=0x11FF | 0xAC00..=0xD7AF | 0x2014..=0x2026);
    (free(a) || free(b)) && !b.is_whitespace() && !NOT_FIRST.contains(&b) && !NOT_LAST.contains(&a)
}

/// How the letters of a stretch are set in a column.
#[derive(Clone, Copy, PartialEq)]
enum Set {
    /// Along the line, as in a horizontal text.
    Flat,
    Upright,
    /// Turned a quarter: Latin words in a column.
    Turned,
    /// A few digits or marks side by side in the room of one letter.
    Side,
}

/// The stretches of `text` in a column.
fn sets(text: &str) -> Vec<(Range<usize>, Set)> {
    let mut out: Vec<(Range<usize>, Set)> = vec![];
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        let set = if upright(c) { Set::Upright } else { Set::Turned };
        match out.last_mut() {
            Some((r, last)) if *last == set => r.end = end,
            _ => out.push((at..end, set)),
        }
    }
    for (r, set) in &mut out {
        let run = &text[r.clone()];
        let digits = run.len() <= 3 && run.bytes().all(|b| b.is_ascii_digit());
        let marks = run.len() <= 3 && run.bytes().all(|b| matches!(b, b'!' | b'?'));
        if *set == Set::Turned && (digits || marks) {
            *set = Set::Side;
        }
    }
    out
}

/// `text` in capitals, and where each byte of it comes from.
fn capitals(text: &str) -> (String, Vec<usize>) {
    let (mut out, mut from) = (String::with_capacity(text.len()), Vec::with_capacity(text.len()));
    for (at, c) in text.char_indices() {
        for u in c.to_uppercase() {
            out.push(u);
            from.resize(out.len(), at);
        }
    }
    (out, from)
}

/// Shapes `text`, a stretch in one look that runs one way, starting at byte `start` of the words.
fn shape(text: &str, start: usize, look: &Look, span: usize, rtl: u8, set: Set, out: &mut Vec<Cluster>) {
    let Some(font) = fonts::get(&look.font, look.bold, look.italic) else { return };
    let size = look.size;
    let (stretch, lean) = (size * look.wide / 100.0, if font.slant { LEAN * size } else { 0.0 });
    let thick = size * (look.thick / 100.0 + if font.thicken { BOLDER } else { 0.0 });
    let rise = size * look.rise / 100.0;
    let (shown, map) = if look.caps { capitals(text) } else { (text.to_string(), vec![]) };
    let shown = shown.replace('\t', " ");
    let mut puts: Vec<(usize, Put, f32)> = vec![];
    for piece in font.letters.shaped(&shown, rtl % 2 == 1, set == Set::Upright) {
        for l in piece.letters {
            let from = map.get(l.from).copied().unwrap_or(l.from);
            let to = Transform::from_row(stretch, 0.0, -lean, size, l.right * stretch, l.down * size - rise);
            let ahead = l.ahead * if set == Set::Upright { size } else { stretch };
            puts.push((from, Put { face: piece.face.clone(), id: l.id, to }, ahead));
        }
    }
    let first = out.len();
    puts.sort_by_key(|p| p.0);
    let (up, line) = (font.letters.ascent(size), font.letters.line(size));
    let (up, down) =
        if set == Set::Flat { (up + rise.max(0.0), line - up + (-rise).max(0.0)) } else { (COLUMN_HALF * size, COLUMN_HALF * size) };
    for (from, mut put, ahead) in puts {
        let new = out.len() == first || out.last().is_some_and(|c| c.range.start != start + from);
        if new {
            let at = start + from;
            out.push(Cluster { range: at..at, first: ' ', last: ' ', wide: 0.0, puts: vec![], rtl, span, up, down, thick });
        }
        let Some(c) = out.last_mut() else { continue };
        let pen = if set == Set::Upright { Transform::from_translate(0.0, c.wide) } else { Transform::from_translate(c.wide, 0.0) };
        put.to = pen.pre_concat(put.to);
        c.puts.push(put);
        c.wide += ahead;
    }
    let end = start + text.len();
    let starts: Vec<usize> = out[first..].iter().skip(1).map(|c| c.range.start).chain([end]).collect();
    for (c, to) in out[first..].iter_mut().zip(starts) {
        c.range.end = to;
        let own = &text[c.range.start - start..to - start];
        c.first = own.chars().next().unwrap_or(' ');
        c.last = own.chars().next_back().unwrap_or(' ');
        c.wide += size * look.track / 1000.0 + thick;
        if set == Set::Turned {
            // A quarter turn, with the middle of the letters on the middle of the column.
            let turn = Transform::from_row(0.0, 1.0, -1.0, 0.0, -LATIN_MIDDLE * size, 0.0);
            c.puts.iter_mut().for_each(|p| p.to = turn.pre_concat(p.to));
        }
    }
    if set == Set::Side && out.len() > first {
        let wide: f32 = out[first..].iter().map(|c| c.wide).sum();
        let squeeze = (size / wide.max(1.0)).min(1.0);
        let mut x = -wide * squeeze / 2.0;
        let mut all = vec![];
        for c in out.drain(first..) {
            let to = Transform::from_row(squeeze, 0.0, 0.0, 1.0, x, size * (0.5 + LATIN_MIDDLE));
            all.extend(c.puts.into_iter().map(|p| Put { to: to.pre_concat(p.to), ..p }));
            x += c.wide * squeeze;
        }
        let (a, b) = (text.chars().next().unwrap_or(' '), text.chars().next_back().unwrap_or(' '));
        out.push(Cluster { range: start..end, first: a, last: b, wide: size, puts: all, rtl: 0, span, up, down, thick });
    }
}

/// The clusters of one paragraph (`words[range]`, without its line end), in the order they are read.
fn paragraph(b: &Block, range: Range<usize>) -> Vec<Cluster> {
    let text = &b.words[range.clone()];
    let mut out = vec![];
    if text.is_empty() {
        return out;
    }
    let bidi = (!b.column).then(|| unicode_bidi::ParagraphBidiInfo::new(text, None));
    for (n, (r, span)) in b.stretches().enumerate() {
        let (from, to) = (r.start.max(range.start), r.end.min(range.end));
        if from >= to {
            continue;
        }
        let part = &b.words[from..to];
        match &bidi {
            None => {
                for (r, set) in sets(part) {
                    shape(&part[r.clone()], from + r.start, &span.look, n, 0, set, &mut out);
                }
            }
            Some(bidi) => {
                let level = |at: usize| bidi.levels[at - range.start].number();
                let mut at = from;
                while at < to {
                    let end = (at..to).find(|i| level(*i) != level(at)).unwrap_or(to);
                    shape(&b.words[at..end], at, &span.look, n, level(at), Set::Flat, &mut out);
                    at = end;
                }
            }
        }
        if !span.ruby.is_empty() {
            out.iter_mut().filter(|c| c.span == n && c.range.start >= from).for_each(|c| c.up += span.look.size * RUBY_ROOM);
        }
    }
    out
}

/// How long a line of these clusters is; spaces at its end hang over.
fn long(line: &[Cluster]) -> f32 {
    let end = line.iter().rposition(|c| !c.space()).map_or(0, |i| i + 1);
    line[..end].iter().map(|c| c.wide).sum()
}

/// Cuts a paragraph into lines, line `n` (counted from `first`) no longer than `most(n)` where that can be.
fn wrap(all: &[Cluster], first: usize, most: impl Fn(usize) -> f32) -> Vec<Range<usize>> {
    let mut out = vec![];
    let (mut start, mut last_break, mut wide) = (0, 0, 0.0);
    let mut i = 0;
    while i < all.len() {
        let c = &all[i];
        if !c.space() && wide + c.wide > most(first + out.len()) + 0.01 && i > start {
            // Back to the last place a line may end; a word longer than the line is cut.
            let cut = if last_break > start { last_break } else { i };
            out.push(start..cut);
            (start, last_break, i, wide) = (cut, cut, cut, 0.0);
            continue;
        }
        wide += c.wide;
        if all.get(i + 1).is_some_and(|next| breaks(c.last, next.first)) {
            last_break = i + 1;
        }
        i += 1;
    }
    out.push(start..all.len());
    out
}

/// The longest stretch of `all` that no line may end in.
fn longest_word(all: &[Cluster]) -> f32 {
    let (mut most, mut wide) = (0.0f32, 0.0);
    for (i, c) in all.iter().enumerate() {
        if !c.space() {
            wide += c.wide;
            most = most.max(wide);
        }
        if all.get(i + 1).is_none_or(|next| breaks(c.last, next.first)) {
            wide = 0.0;
        }
    }
    most
}

/// How far the lines reach out of a round shape with half sides `half`: 1 when the furthest corner touches its edge.
/// `power` is the shape's: 2 for an oval, more for a boxier one.
pub fn reach(widths: &[f32], pitch: f32, half: Pt, power: f32) -> f32 {
    let tall = widths.len() as f32 * pitch;
    let mut most = 0.0f32;
    for (n, w) in widths.iter().enumerate() {
        let top = n as f32 * pitch - tall / 2.0;
        let y = top.abs().max((top + pitch).abs());
        most = most.max((w / 2.0 / half[0].max(0.01)).powf(power) + (y / half[1].max(0.01)).powf(power));
    }
    most.powf(1.0 / power)
}

/// Lines that fill a bubble best: tries each number of lines, short at the ends and long in the middle, and takes the one
/// that needs the smallest bubble of a pleasing shape.
fn wrap_round(paras: &[Vec<Cluster>], pitch: f32) -> Vec<Vec<Range<usize>>> {
    /// How much wider than tall a bubble likes to be, and how much another shape counts against it.
    const SHAPE: f32 = 1.45;
    const DISLIKE: f32 = 0.7;
    const MOST_LINES: usize = 24;
    const HALVINGS: usize = 12;
    let word = paras.iter().map(|p| longest_word(p)).fold(1.0, f32::max);
    let whole = paras.iter().map(|p| long(p)).fold(word, f32::max);
    let cut = |most: f32, lines: usize| {
        // An oval's width at the line's height.
        let room = |n: usize| {
            let y = ((n as f32 + 0.5) / lines as f32 * 2.0 - 1.0).clamp(-1.0, 1.0) * 0.8;
            (most * (1.0 - y * y).sqrt()).max(word)
        };
        let mut n = 0;
        let mut out = Vec::with_capacity(paras.len());
        for p in paras {
            let lines = wrap(p, n, room);
            n += lines.len();
            out.push(lines);
        }
        (out, n)
    };
    let mut best: Option<(f32, Vec<Vec<Range<usize>>>)> = None;
    for lines in paras.len()..=paras.len() + MOST_LINES {
        let (mut low, mut high) = (word, whole * 1.7);
        for _ in 0..HALVINGS {
            let mid = (low + high) / 2.0;
            if cut(mid, lines).1 <= lines { high = mid } else { low = mid }
        }
        let (made, count) = cut(high, lines);
        let widths: Vec<f32> = made.iter().zip(paras).flat_map(|(m, p)| m.iter().map(|r| long(&p[r.clone()]))).collect();
        let half = [widths.iter().copied().fold(1.0, f32::max) / 2.0, count as f32 * pitch / 2.0];
        let k = reach(&widths, pitch, half, 2.0);
        let shape = (half[0] / half[1].max(0.01) / SHAPE).ln().abs();
        let cost = half[0] * half[1] * k * k * (1.0 + DISLIKE * shape);
        if best.as_ref().is_none_or(|b| cost < b.0) {
            best = Some((cost, made));
        }
        if high <= word * 1.01 {
            break;
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// The clusters of a line as they stand from left to right.
fn in_sight(line: &[Cluster]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..line.len()).collect();
    let top = line.iter().map(|c| c.rtl).max().unwrap_or(0);
    for level in (1..=top).rev() {
        let mut i = 0;
        while i < order.len() {
            let from = i;
            while i < order.len() && line[order[i]].rtl >= level {
                i += 1;
            }
            order[from..i].reverse();
            i += 1;
        }
    }
    order
}

fn bar(x: f32, y: f32, w: f32, h: f32) -> Option<super::path::Path> {
    Rect::from_xywh(x, y, w.max(0.01), h.max(0.01)).map(PathBuilder::from_rect)
}

/// The lines and dots that go with one cluster at `along` on the baseline `base`. In a column `base` is its middle.
fn marks(look: &Look, column: bool, along: f32, wide: f32, base: f32, out: &mut Vec<(super::path::Path, usize)>, span: usize) {
    let em = look.size;
    // Overlapping a little, so no seam shows between letters.
    let line = |at: f32, thick: f32| {
        if column { bar(base + at, along, thick, wide + 0.5) } else { bar(along, base + at, wide + 0.5, thick) }
    };
    if look.underline {
        out.extend(line(if column { -0.62 * em } else { 0.11 * em }, 0.06 * em).map(|p| (p, span)));
    }
    if look.strike {
        out.extend(line(if column { -0.03 * em } else { -0.31 * em }, 0.06 * em).map(|p| (p, span)));
    }
    if look.dots {
        let mid = along + wide / 2.0;
        let (x, y) = if column { (base + 0.66 * em, mid) } else { (mid, base - 0.98 * em) };
        out.extend(PathBuilder::from_circle(x, y, 0.09 * em).map(|p| (p, span)));
    }
}

/// Lays out furigana over the letters of span `n` (over those on its first line, when it goes on to the next).
fn ruby(laid: &mut Laid, span: &Span, n: usize, range: &Range<usize>) {
    let own = |c: &&Cell| c.range.start >= range.start && c.range.end <= range.end;
    let Some(line) = laid.cells.iter().find(own).map(|c| c.line) else { return };
    let cells = laid.cells.iter().filter(own).filter(|c| c.line == line);
    let (from, to) = cells.fold((f32::MAX, f32::MIN), |m, c| (m.0.min(c.along), m.1.max(c.along + c.wide)));
    let em = span.look.size;
    let look = Look { size: em * RUBY, track: 0.0, thick: 0.0, underline: false, strike: false, dots: false, ..span.look.clone() };
    let mut clusters = vec![];
    if laid.column {
        for (r, set) in sets(&span.ruby) {
            shape(&span.ruby[r.clone()], r.start, &look, n, 0, set, &mut clusters);
        }
    } else {
        shape(&span.ruby, 0, &look, n, 0, Set::Flat, &mut clusters);
    }
    let wide: f32 = clusters.iter().map(|c| c.wide).sum();
    let mut along = (from + to - wide) / 2.0;
    let base = laid.lines[line].base;
    for c in clusters {
        let at = if laid.column {
            Transform::from_translate(base + 0.78 * em, along)
        } else {
            Transform::from_translate(along, base - 0.92 * em)
        };
        along += c.wide;
        laid.glyphs.extend(c.puts.into_iter().map(|p| Glyph { face: p.face, id: p.id, to: at.pre_concat(p.to), span: n, thick: 0.0 }));
    }
}

fn lay(b: &Block) -> Laid {
    let mut starts = vec![];
    let mut at = 0;
    for p in b.words.split('\n') {
        starts.push(at..at + p.len());
        at += p.len() + 1;
    }
    let paras: Vec<Vec<Cluster>> = starts.iter().map(|r| paragraph(b, r.clone())).collect();
    let gap = b.gap / 100.0;
    // What a line with no letters takes: the look typing there would have.
    let bare = |at: usize| {
        let look = &b.spans.get(b.span_at(at)).map_or_else(|| b.look(), |s| &s.look);
        if b.column {
            return (COLUMN_HALF * look.size, COLUMN_HALF * look.size);
        }
        let measure = |l: Arc<Letters>| (l.ascent(look.size), l.line(look.size) - l.ascent(look.size));
        fonts::get(&look.font, look.bold, look.italic).map_or((look.size, 0.0), |f| measure(f.letters))
    };
    let cuts: Vec<Vec<Range<usize>>> = match b.fit {
        Fit::Free => paras.iter().map(|p| vec![0..p.len()]).collect(),
        Fit::Width(w) => paras.iter().map(|p| wrap(p, 0, |_| w.max(1.0))).collect(),
        Fit::Bubble => {
            let (up, down) = bare(0);
            wrap_round(&paras, (up + down) * gap)
        }
    };
    let mut laid = Laid {
        size: [0.0; 2],
        column: b.column,
        glyphs: vec![],
        marks: vec![],
        lines: vec![],
        stops: vec![],
        cells: vec![],
        widths: vec![],
    };
    laid.widths = cuts.iter().zip(&paras).flat_map(|(c, p)| c.iter().map(|r| long(&p[r.clone()]))).collect();
    let widest = laid.widths.iter().copied().fold(0.0, f32::max);
    let room = if let Fit::Width(w) = b.fit { w.max(widest) } else { widest };
    let (mut base, mut below) = (0.0, 0.0);
    // In the text's own directions first: `along` the line and `across` the lines.
    let mut placed: Vec<(Cluster, f32, usize)> = vec![];
    for ((range, clusters), cut) in starts.iter().zip(paras).zip(&cuts) {
        let mut rest = clusters.into_iter();
        for (k, r) in cut.iter().enumerate() {
            let line: Vec<Cluster> = rest.by_ref().take(r.len()).collect();
            let n = laid.lines.len();
            let (from, to) = (line.first().map_or(range.start, |c| c.range.start), line.last().map_or(range.start, |c| c.range.end));
            let empty = if line.is_empty() { bare(range.start) } else { (0.0, 0.0) };
            let (up, down) = line.iter().fold(empty, |m, c| (m.0.max(c.up), m.1.max(c.down)));
            base += if n == 0 { up } else { (below + up) * gap };
            below = down;
            laid.lines.push(Line { range: from..to, base, up, down });
            let last = k + 1 == cut.len();
            let spare = room - laid.widths[n];
            let kept = line.iter().rposition(|c| !c.space()).map_or(0, |i| i + 1);
            let spaces = line[..kept].iter().filter(|c| c.space()).count();
            // Justified: the room goes to the spaces, or between all letters where there are none.
            let (each_space, each) = match b.align {
                Align::Justify if !last && spaces > 0 => (spare / spaces as f32, 0.0),
                Align::Justify if !last && kept > 1 => (0.0, spare / (kept - 1) as f32),
                _ => (0.0, 0.0),
            };
            let mut along = match b.align {
                Align::Left | Align::Justify => 0.0,
                Align::Centre => spare / 2.0,
                Align::Right => spare,
            };
            let order = in_sight(&line);
            let mut line: Vec<Option<Cluster>> = line.into_iter().map(Some).collect();
            for i in order {
                let Some(mut c) = line[i].take() else { continue };
                c.wide += if c.space() && i < kept { each_space } else { 0.0 } + if i + 1 < kept { each } else { 0.0 };
                let (at, wide) = (along, c.wide);
                along += wide;
                laid.cells.push(Cell { range: c.range.clone(), line: n, along: at, wide });
                placed.push((c, at, n));
            }
            if last {
                // After the last letter as it is read, which in a right-to-left line stands at the left.
                let end = placed.iter().filter(|p| p.2 == n).max_by_key(|p| p.0.range.end);
                let end = end.map_or(along, |(c, at, _)| if c.rtl % 2 == 1 { *at } else { at + c.wide });
                laid.stops.push(Stop { at: range.end, line: n, along: end });
            }
        }
    }
    let across = base + below;
    laid.size = if b.column { [across, room] } else { [room, across] };
    if b.column {
        laid.lines.iter_mut().for_each(|l| l.base = across - l.base);
    }
    for (c, along, n) in placed {
        let base = laid.lines[n].base;
        let look = &b.spans[c.span].look;
        marks(look, b.column, along, c.wide, base, &mut laid.marks, c.span);
        let chars: Vec<(usize, char)> = b.words[c.range.clone()].char_indices().collect();
        for (k, (off, ch)) in chars.iter().enumerate() {
            // Not between a letter and its accents.
            if k > 0 && matches!(unicode_bidi::bidi_class(*ch), BidiClass::NSM | BidiClass::BN) {
                continue;
            }
            let part = k as f32 / chars.len() as f32;
            let part = if c.rtl % 2 == 1 { 1.0 - part } else { part };
            laid.stops.push(Stop { at: c.range.start + off, line: n, along: along + c.wide * part });
        }
        let at = if b.column { Transform::from_translate(base, along) } else { Transform::from_translate(along + c.thick / 2.0, base) };
        let (span, thick) = (c.span, c.thick);
        laid.glyphs.extend(c.puts.into_iter().map(|p| Glyph { face: p.face, id: p.id, to: at.pre_concat(p.to), span, thick }));
    }
    laid.stops.sort_by_key(|s| s.at);
    for (n, (range, span)) in b.stretches().enumerate().filter(|(_, (_, s))| !s.ruby.is_empty()) {
        ruby(&mut laid, span, n, &range);
    }
    laid
}

/// What a layout depends on.
#[derive(PartialEq)]
struct Key {
    turn: u64,
    words: String,
    spans: Vec<Span>,
    align: Align,
    fit: Fit,
    gap: f32,
    column: bool,
}

thread_local! {
    /// The blocks laid out last: the canvas asks for them again every frame.
    static KEPT: std::cell::RefCell<Vec<(Key, Arc<Laid>)>> = const { std::cell::RefCell::new(vec![]) };
}

/// `b` laid out, from what is kept when nothing it depends on changed.
pub fn laid(b: &Block) -> Arc<Laid> {
    const MOST: usize = 96;
    let turn = fonts::turn();
    let same = |k: &Key| {
        k.turn == turn
            && k.column == b.column
            && k.align == b.align
            && k.fit == b.fit
            && k.gap == b.gap
            && k.words == b.words
            && k.spans == b.spans
    };
    if let Some(hit) = KEPT.with_borrow(|kept| kept.iter().rev().find(|(k, _)| same(k)).map(|(_, l)| l.clone())) {
        return hit;
    }
    let made = Arc::new(lay(b));
    // Making it may have started on a font that arrived meanwhile: then it is made again next time.
    let key = Key { turn, words: b.words.clone(), spans: b.spans.clone(), align: b.align, fit: b.fit, gap: b.gap, column: b.column };
    KEPT.with_borrow_mut(|kept| {
        if kept.len() >= MOST {
            kept.drain(..MOST / 2);
        }
        kept.push((key, made.clone()));
    });
    made
}

/// The part of its box a block is held by: the start of its first line, or the middle of a bubble. It stays put on the
/// picture while the words grow.
pub fn hold(b: &Block) -> Pt {
    if b.bubble.is_some() {
        return [0.5, 0.5];
    }
    let part = match b.align {
        Align::Left | Align::Justify => 0.0,
        Align::Centre => 0.5,
        Align::Right => 1.0,
    };
    if b.column { [1.0, part] } else { [part, 0.0] }
}

/// Applies `change` to `b` and keeps the middle of its box where it was: for changes of what it is held by, or its turn.
pub fn in_place(b: &mut Block, change: impl FnOnce(&mut Block)) {
    let middle = |b: &Block| {
        let l = laid(b);
        Place::of(b, &l).turned([(0.5 - hold(b)[0]) * l.size[0], (0.5 - hold(b)[1]) * l.size[1]])
    };
    let before = middle(b);
    change(b);
    let after = middle(b);
    b.at = [b.at[0] + before[0] - after[0], b.at[1] + before[1] - after[1]];
}

/// The way from a block's box to the picture.
pub struct Place<'a> {
    b: &'a Block,
    size: Pt,
    from: Pt,
    sin: f32,
    cos: f32,
    /// The first baseline, which is what runs along a curve.
    base: f32,
    /// Points along the curve with how far along it they are.
    curve: Vec<(Pt, f32)>,
}

impl<'a> Place<'a> {
    pub fn of(b: &'a Block, laid: &Laid) -> Place<'a> {
        let part = hold(b);
        let (sin, cos) = b.turn.to_radians().sin_cos();
        let curve = if b.warp == Warp::Curve { along_curve(&b.curve) } else { vec![] };
        let base = laid.lines.first().map_or(0.0, |l| if laid.column { 0.0 } else { l.base });
        Place { b, size: laid.size, from: [laid.size[0] * part[0], laid.size[1] * part[1]], sin, cos, base, curve }
    }
    /// A point given from where the block is held, on the picture.
    pub fn turned(&self, p: Pt) -> Pt {
        [self.b.at[0] + p[0] * self.cos - p[1] * self.sin, self.b.at[1] + p[0] * self.sin + p[1] * self.cos]
    }
    /// The other way round.
    pub fn unturned(&self, p: Pt) -> Pt {
        let (x, y) = (p[0] - self.b.at[0], p[1] - self.b.at[1]);
        [x * self.cos + y * self.sin, y * self.cos - x * self.sin]
    }
    /// Whether the box's straight lines bend on the way.
    pub fn bends(&self) -> bool {
        self.b.warp != Warp::None && (self.b.bend != 0.0 || self.b.warp == Warp::Curve)
    }
    /// A point of the box on the picture, without the warp: for its frame and handles.
    pub fn flat(&self, p: Pt) -> Pt {
        self.turned([p[0] - self.from[0], p[1] - self.from[1]])
    }
    /// The point of the box under a point of the picture, without the warp.
    pub fn back(&self, p: Pt) -> Pt {
        let q = self.unturned(p);
        [q[0] + self.from[0], q[1] + self.from[1]]
    }
    /// A point of the box on the picture.
    pub fn out(&self, p: Pt) -> Pt {
        if !self.bends() {
            return self.flat(p);
        }
        if self.b.warp == Warp::Curve {
            return self.turned(self.on_curve(p));
        }
        let [w, h] = self.size.map(|v| v.max(1.0));
        let (x, y) = (p[0], p[1]);
        let (u, v, k) = (x / w, y / h, self.b.bend / 100.0);
        // A hill over the box: 0 at its ends, 1 in the middle.
        let hill = 1.0 - (2.0 * u - 1.0) * (2.0 * u - 1.0);
        let q = match self.b.warp {
            Warp::None | Warp::Curve => p,
            Warp::Arc => {
                /// The part of a circle that a full bend takes, in radians.
                const FULL: f32 = 3.8;
                let r = w / (FULL * k);
                let a = (x - w / 2.0) / r;
                let out = r - (y - h / 2.0);
                [w / 2.0 + a.sin() * out, h / 2.0 + r - a.cos() * out]
            }
            Warp::Arch => [x, y - (1.0 - v) * k * h * hill],
            Warp::Sag => [x, y + v * k * h * hill],
            Warp::Bulge => [x, y + (v - 0.5) * k * h * hill],
            Warp::Wave => [x, y + k * h * 0.5 * (u * std::f32::consts::TAU).sin()],
            Warp::Rise => [x, y - k * h * (u - 0.5) * 2.0],
            Warp::Taper => {
                let small = 1.0 - k.abs() * 0.85 * if k > 0.0 { u } else { 1.0 - u };
                [x, h / 2.0 + (y - h / 2.0) * small]
            }
        };
        self.flat(q)
    }
    /// Where a point of the box is on the block's curve, from where it is held.
    fn on_curve(&self, p: Pt) -> Pt {
        let long = self.curve.last().map_or(0.0, |c| c.1);
        let part = match self.b.align {
            Align::Left | Align::Justify => 0.0,
            Align::Centre => 0.5,
            Align::Right => 1.0,
        };
        let along = p[0] + (long - self.size[0]) * part;
        let n = self.curve.partition_point(|c| c.1 < along).clamp(1, self.curve.len() - 1);
        let ((a, from), (b, to)) = (self.curve[n - 1], self.curve[n]);
        let len = (to - from).max(1e-4);
        let (dx, dy) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
        // Past its ends the text goes straight on.
        let (s, off) = (along - from, p[1] - self.base);
        [a[0] + dx * s - dy * off, a[1] + dy * s + dx * off]
    }
}

/// A curve as points with their distance from its start.
fn along_curve(c: &[Pt; 4]) -> Vec<(Pt, f32)> {
    const PARTS: usize = 96;
    let at = |t: f32| {
        let u = 1.0 - t;
        let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        [0, 1].map(|i| (0..4).map(|n| c[n][i] * k[n]).sum::<f32>())
    };
    let mut out: Vec<(Pt, f32)> = vec![(at(0.0), 0.0)];
    for n in 1..=PARTS {
        let (p, (last, far)) = (at(n as f32 / PARTS as f32), out[n - 1]);
        out.push((p, far + (p[0] - last[0]).hypot(p[1] - last[1])));
    }
    out
}

impl Laid {
    /// A point `along` line `n` and `off` its baseline, in the box.
    pub fn point(&self, n: usize, along: f32, off: f32) -> Pt {
        let base = self.lines.get(n).map_or(0.0, |l| l.base);
        if self.column { [base - off, along] } else { [along, base + off] }
    }
    /// The caret before byte `at`: its two ends in the box.
    pub fn caret(&self, at: usize) -> [Pt; 2] {
        let n = self.stops.partition_point(|s| s.at < at).min(self.stops.len().saturating_sub(1));
        let Some(s) = self.stops.get(n) else { return [[0.0; 2]; 2] };
        let line = &self.lines[s.line];
        [self.point(s.line, s.along, -line.up), self.point(s.line, s.along, line.down)]
    }
    fn stop(&self, at: usize) -> Option<&Stop> {
        self.stops.get(self.stops.partition_point(|s| s.at < at).min(self.stops.len().saturating_sub(1)))
    }
    fn nearest(&self, line: usize, along: f32) -> usize {
        let own = self.stops.iter().filter(|s| s.line == line);
        own.min_by(|a, b| (a.along - along).abs().total_cmp(&(b.along - along).abs())).map_or(0, |s| s.at)
    }
    /// The byte the caret goes to for a press at `p` in the box.
    pub fn hit(&self, p: Pt) -> usize {
        let (along, across) = if self.column { (p[1], p[0]) } else { (p[0], p[1]) };
        let off = |l: &Line| {
            let mid = if self.column { l.base } else { l.base + (l.down - l.up) / 2.0 };
            (across - mid).abs()
        };
        let line = (0..self.lines.len()).min_by(|a, b| off(&self.lines[*a]).total_cmp(&off(&self.lines[*b]))).unwrap_or(0);
        self.nearest(line, along)
    }
    /// The byte `by` lines on from `at`, as near as can be to `along` (where the caret was when it set out).
    pub fn beside(&self, at: usize, by: isize, along: f32) -> Option<usize> {
        let line = self.stop(at)?.line.checked_add_signed(by).filter(|n| *n < self.lines.len())?;
        Some(self.nearest(line, along))
    }
    pub fn along(&self, at: usize) -> f32 {
        self.stop(at).map_or(0.0, |s| s.along)
    }
    /// The start and end of the line that byte `at` is on.
    pub fn line_ends(&self, at: usize) -> (usize, usize) {
        let Some(n) = self.stop(at).map(|s| s.line) else { return (0, 0) };
        let own = || self.stops.iter().filter(|s| s.line == n).map(|s| s.at);
        (own().min().unwrap_or(0), own().max().unwrap_or(0))
    }
    /// The parts of the box that the letters of `range` take, as four corners each.
    pub fn marked(&self, range: &Range<usize>) -> Vec<[Pt; 4]> {
        let own = self.cells.iter().filter(|c| c.range.start < range.end && c.range.end > range.start);
        own.map(|c| {
            let l = &self.lines[c.line];
            let (a, b) = (c.along, c.along + c.wide);
            [self.point(c.line, a, -l.up), self.point(c.line, b, -l.up), self.point(c.line, b, l.down), self.point(c.line, a, l.down)]
        })
        .collect()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/lettering/layout/tests.rs"]
mod tests;
