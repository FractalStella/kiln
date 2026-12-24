//! Export: the board, or the picked item, drawn into a PNG. The same geometry as the board on screen (`Item::uvs`,
//! `strokes`, `adjusted`), drawn by the processor so that it can be any size.
use super::tools::{LINE_W, adjusted, turned};
use super::{Item, NOTE_PAD, NOTE_SIZE, NOTE_TEXT, RefBoard, actions};
use crate::theme::{self, kit};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use eframe::egui::{self, Color32, Rect, Vec2, vec2};
use std::{collections::HashMap, sync::Arc};

static FONT: &[u8] = include_bytes!("../../../../../assets/fonts/Inter-Regular.ttf");
/// The room around the whole board, and a note's corner radius, on the board.
const MARGIN: f32 = 24.0;
const RADIUS: f32 = 6.0;
/// The most an exported picture is across, and in all: beyond this a PNG takes too long and too much memory.
const MAX_SIDE: f32 = 8192.0;
const MAX_PIXELS: f32 = 40_000_000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum What {
    #[default]
    Board,
    Picked,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Detail {
    /// Every picture at its own pixels or better.
    #[default]
    Full,
    One,
    Two,
}

#[derive(Default)]
pub(super) struct Options {
    what: What,
    detail: Detail,
    clear: bool,
}

/// What a picture to draw is made from: its own size and pixels.
pub(super) type Source = (u32, u32, Arc<Vec<u8>>);

/// The box on the board that holds `items`, turned as they are. A whole board gets a margin.
pub(super) fn area(items: &[Item], margin: f32) -> Option<Rect> {
    let mut all = Rect::NOTHING;
    for it in items {
        let r = it.rect();
        // A drawing's lines and head reach a little outside its box.
        let r = if it.is_drawing() { r.expand(LINE_W * 4.0 * it.scale) } else { r };
        for c in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
            all.extend_with(turned(c, r.center(), it.angle));
        }
    }
    (!items.is_empty()).then(|| all.expand(margin))
}

/// Board units to pixels: the detail asked for, held within the largest picture.
pub(super) fn scale(items: &[Item], area: Rect, detail: Detail) -> f32 {
    let want = match detail {
        Detail::One => 1.0,
        Detail::Two => 2.0,
        Detail::Full => items.iter().filter(|i| i.is_picture()).map(|i| own_pixels(i) / i.size().x.max(0.001)).fold(1.0, f32::max),
    };
    let (w, h) = (area.width().max(1.0), area.height().max(1.0));
    want.min(MAX_SIDE / w.max(h)).min((MAX_PIXELS / (w * h)).sqrt())
}

/// How many of the picture's own pixels span the width of its box.
fn own_pixels(it: &Item) -> f32 {
    let [l, t, r, b] = it.crop;
    if it.turn % 2 == 1 { (b - t).abs() * it.h as f32 } else { (r - l).abs() * it.w as f32 }
}

pub(super) fn pixels(area: Rect, k: f32) -> (u32, u32) {
    (((area.width() * k).round() as u32).max(1), ((area.height() * k).round() as u32).max(1))
}

/// Straight alpha `c` over the straight alpha pixel `dst`.
fn over(dst: &mut [u8], c: [u8; 3], a: f32) {
    let under = dst[3] as f32 / 255.0 * (1.0 - a);
    let out = a + under;
    if out <= 0.0 {
        return;
    }
    for i in 0..3 {
        dst[i] = ((c[i] as f32 * a + dst[i] as f32 * under) / out).round().min(255.0) as u8;
    }
    dst[3] = (out * 255.0).round().min(255.0) as u8;
}

/// The colour of `px` (`w` by `h`) at (u, v), each 0 to 1, between the four pixels around it.
fn sample(px: &[u8], w: usize, h: usize, u: f32, v: f32) -> [f32; 4] {
    let x = (u * w as f32 - 0.5).max(0.0).min((w - 1) as f32);
    let y = (v * h as f32 - 0.5).max(0.0).min((h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize, i: usize| px[(y * w + x) * 4 + i] as f32;
    std::array::from_fn(|i| {
        (at(x0, y0, i) * (1.0 - fx) + at(x1, y0, i) * fx) * (1.0 - fy) + (at(x0, y1, i) * (1.0 - fx) + at(x1, y1, i) * fx) * fy
    })
}

/// How much of a pixel lies inside, from its distance to the edge in pixels (negative inside).
fn cover(d: f32) -> f32 {
    (0.5 - d).max(0.0).min(1.0)
}

/// Draws one item: `paint` gives the colour at a point measured from the item's top left corner, before its turn.
fn draw(out: &mut [u8], (w, h): (u32, u32), area: Rect, k: f32, it: &Item, mut paint: impl FnMut(Vec2) -> Option<([u8; 3], f32)>) {
    let r = it.rect();
    let Some(bounds) = self::area(std::slice::from_ref(it), 1.0) else { return };
    let from = ((bounds.min - area.min) * k).max(Vec2::ZERO);
    let to = ((bounds.max - area.min) * k).max(Vec2::ZERO);
    for y in from.y as u32..(to.y.ceil() as u32).min(h) {
        for x in from.x as u32..(to.x.ceil() as u32).min(w) {
            let at = area.min + vec2(x as f32 + 0.5, y as f32 + 0.5) / k;
            let local = turned(at, r.center(), -it.angle) - r.min;
            if let Some((c, a)) = paint(local)
                && a > 0.0
            {
                let i = (y * w + x) as usize * 4;
                over(&mut out[i..i + 4], c, a.min(1.0));
            }
        }
    }
}

/// How far `p` is outside a box of `size` with round corners, in board units (negative inside).
fn outside(p: Vec2, size: Vec2, radius: f32) -> f32 {
    let half = size / 2.0;
    let q = (p - half).abs() - half + Vec2::splat(radius);
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - radius
}

/// `text` broken into lines no wider than `width`, between words where it can.
pub(super) fn wrap(text: &str, width: f32, advance: impl Fn(char) -> f32) -> Vec<String> {
    let long = |s: &str| s.chars().map(&advance).sum::<f32>();
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_inclusive(' ') {
            if !line.is_empty() && long(&line) + long(word.trim_end()) > width {
                out.push(std::mem::take(&mut line).trim_end().to_string());
            }
            for c in word.chars() {
                // A word wider than the whole line is cut.
                if !line.is_empty() && c != ' ' && long(&line) + advance(c) > width {
                    out.push(std::mem::take(&mut line));
                }
                line.push(c);
            }
        }
        out.push(line.trim_end().to_string());
    }
    out
}

/// A note's words as a picture of the note's size at `k`, in `ink` on nothing.
fn words(it: &Item, k: f32, ink: Color32) -> Option<(usize, usize, Vec<u8>)> {
    let font = FontRef::try_from_slice(FONT).ok()?;
    let size = it.size();
    let (w, h) = (((size.x * k).ceil() as usize).max(1), ((size.y * k).ceil() as usize).max(1));
    // egui's size is the em; ab_glyph's is the height of a line.
    let em = NOTE_TEXT * it.scale * k;
    let px = PxScale::from(em * font.height_unscaled() / font.units_per_em()?);
    let scaled = font.as_scaled(px);
    let pad = NOTE_PAD * it.scale * k;
    let room = (NOTE_SIZE.x - 2.0 * NOTE_PAD) * it.scale * k;
    let mut out = vec![0u8; w * h * 4];
    let lines = wrap(&it.text, room, |c| scaled.h_advance(scaled.glyph_id(c)));
    for (n, line) in lines.iter().enumerate() {
        let mut x = pad;
        let y = pad + scaled.ascent() + n as f32 * (scaled.height() + scaled.line_gap());
        for c in line.chars() {
            let id = scaled.glyph_id(c);
            if let Some(glyph) = font.outline_glyph(id.with_scale_and_position(px, point(x, y))) {
                let at = glyph.px_bounds();
                glyph.draw(|gx, gy, v| {
                    let (x, y) = (at.min.x as i64 + gx as i64, at.min.y as i64 + gy as i64);
                    if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                        let i = (y as usize * w + x as usize) * 4;
                        over(&mut out[i..i + 4], [ink.r(), ink.g(), ink.b()], v.min(1.0));
                    }
                });
            }
            x += scaled.h_advance(id);
        }
    }
    Some((w, h, out))
}

/// The items in their order, `area` of the board at `k` pixels per unit, on `back` or on nothing. RGBA.
pub(super) fn render(items: &[Item], pictures: &HashMap<u32, Source>, area: Rect, k: f32, back: Option<Color32>) -> (u32, u32, Vec<u8>) {
    let (w, h) = pixels(area, k);
    let back = back.map_or([0; 4], |c| [c.r(), c.g(), c.b(), 255]);
    let mut out = back.repeat(w as usize * h as usize);
    let rgb = |c: Color32| [c.r(), c.g(), c.b()];
    for it in items {
        let size = it.size();
        if it.is_drawing() {
            let lines = it.strokes();
            let half = LINE_W * it.scale / 2.0;
            draw(&mut out, (w, h), area, k, it, |p| {
                let far = lines
                    .iter()
                    .map(|[a, b]| crate::util::geom::segment_distance([p.x, p.y], [a.x, a.y], [b.x, b.y]))
                    .fold(f32::MAX, f32::min);
                Some((rgb(theme::TEXT), cover((far - half) * k) * it.opacity))
            });
        } else if it.is_note() {
            let text = words(it, k, if it.bare { theme::TEXT } else { theme::PAPER_TEXT });
            draw(&mut out, (w, h), area, k, it, |p| {
                let paper = cover(outside(p, size, RADIUS) * k);
                if paper <= 0.0 {
                    return None;
                }
                let ink = text.as_ref().map_or([0.0; 4], |(tw, th, px)| sample(px, *tw, *th, p.x / size.x, p.y / size.y));
                let a = ink[3] / 255.0;
                if it.bare {
                    return Some((rgb(theme::TEXT), a));
                }
                let (under, top) = (rgb(theme::NOTE), rgb(theme::PAPER_TEXT));
                Some((std::array::from_fn(|i| (under[i] as f32 * (1.0 - a) + top[i] as f32 * a).round() as u8), paper))
            });
        } else if let Some((sw, sh, rgba)) = pictures.get(&it.id) {
            let px = adjusted(rgba, it.grey, it.contrast);
            // Shrunk first when much smaller than its pixels, or fine detail turns to noise.
            let ratio = size.x * k / own_pixels(it).max(1.0);
            let small = (ratio < 0.7).then(|| image::RgbaImage::from_raw(*sw, *sh, px.to_vec())).flatten().map(|img| {
                let (tw, th) = (((*sw as f32 * ratio) as u32).max(1), ((*sh as f32 * ratio) as u32).max(1));
                image::imageops::resize(&img, tw, th, image::imageops::FilterType::Triangle)
            });
            let (px, sw, sh): (&[u8], usize, usize) = match &small {
                Some(s) => (s.as_raw(), s.width() as usize, s.height() as usize),
                None => (&px, *sw as usize, *sh as usize),
            };
            let uv = it.uvs();
            draw(&mut out, (w, h), area, k, it, |p| {
                let inside = cover(outside(p, size, 0.0) * k);
                if inside <= 0.0 {
                    return None;
                }
                let at = uv[0] + (uv[1] - uv[0]) * (p.x / size.x) + (uv[3] - uv[0]) * (p.y / size.y);
                let c = sample(px, sw, sh, at.x, at.y);
                Some((std::array::from_fn(|i| c[i].round() as u8), c[3] / 255.0 * it.opacity * inside))
            });
        }
    }
    (w, h, out)
}

impl RefBoard {
    /// What the export draws, with its margin.
    fn export_items(&self, what: What) -> (Vec<Item>, f32) {
        match what {
            What::Board => (self.doc.items.clone(), MARGIN),
            What::Picked => (self.doc.items.iter().filter(|i| self.sel == Some(i.id)).cloned().collect(), 0.0),
        }
    }

    /// The Export button of the top bar and its card.
    pub(super) fn export_card(&mut self, ui: &mut egui::Ui) {
        use crate::ui::export_card::{self, ExportCard, Format};
        let picked = self.sel.is_some_and(|id| self.doc.items.iter().any(|i| i.id == id));
        let card = ExportCard::new(actions::TAB, "The board or the picked item as a picture")
            .nothing_when(self.doc.items.is_empty(), "Add a picture or a note first");
        let mut options = std::mem::take(&mut self.export);
        let mut what = What::Board;
        let pressed = card.show(ui, |ui, end| {
            what = export_card::formats(
                ui,
                &mut options.what,
                &[
                    Format::new(What::Board, "PNG of the whole board", "Everything as it is arranged, with a margin"),
                    Format::new(What::Picked, "PNG of the picked item", "Only what is picked on the board")
                        .off_when(!picked, "Pick something on the board first"),
                ],
            );
            kit::prop_row(ui, "Size", "How many pixels a unit of the board gets", |ui| {
                kit::selectable_value(ui, &mut options.detail, Detail::Full, "Full detail")
                    .on_hover_text("Every picture at its own pixels, up to 8192 across");
                kit::selectable_value(ui, &mut options.detail, Detail::One, "1\u{d7}");
                kit::selectable_value(ui, &mut options.detail, Detail::Two, "2\u{d7}");
            });
            let (items, margin) = self.export_items(what);
            if let Some(a) = area(&items, margin) {
                let (w, h) = pixels(a, scale(&items, a, options.detail));
                kit::prop_row(ui, "Pixels", "", |ui| kit::shown_value(ui, &format!("{w} \u{d7} {h}"), false));
            }
            kit::checkbox(ui, &mut options.clear, "Keep the background clear");
            end.main("Export PNG\u{2026}");
        });
        if pressed {
            self.export_png(what, &options);
        }
        self.export = options;
    }

    fn export_png(&self, what: What, options: &Options) {
        let (items, margin) = self.export_items(what);
        let Some(area) = area(&items, margin) else { return };
        let k = scale(&items, area, options.detail);
        let back = (!options.clear).then_some(theme::BACKGROUND);
        let pictures: HashMap<u32, Source> = items
            .iter()
            .filter(|i| i.is_picture())
            .filter_map(|i| self.pics.get(&i.id).map(|p| (i.id, (i.w, i.h, p.rgba.clone()))))
            .collect();
        let name = if what == What::Board { "board.png" } else { "picture.png" };
        crate::ui::files::save(
            move || crate::ui::files::Dialog::new().set_file_name(name).add_filter("PNG", &["png"]),
            move |path| {
                let (w, h, px) = render(&items, &pictures, area, k, back);
                let png = crate::imgfmt::png_small(w, h, &px)?;
                crate::util::files::save_file(path, png)?;
                Ok(format!("Exported {}", path.display()))
            },
        );
    }
}
