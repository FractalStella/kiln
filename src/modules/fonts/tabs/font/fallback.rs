use super::ttf::{Glyph, Pt};
use ab_glyph::{Font, FontArc, OutlineCurve, Point};

pub fn builtin_faces() -> Vec<FontArc> {
    let mut v: Vec<FontArc> = [
        &include_bytes!("../../../../../assets/fonts/Inter-Regular.ttf")[..],
        &include_bytes!("../../../../../assets/fonts/JetBrainsMono.ttf")[..],
    ]
    .into_iter()
    .filter_map(|b| FontArc::try_from_slice(b).ok())
    .collect();
    let d = eframe::egui::FontDefinitions::default();
    for k in ["NotoEmoji-Regular", "emoji-icon-font", "Hack"] {
        if let Some(f) = d.font_data.get(k) {
            if let Ok(f) = FontArc::try_from_vec((*f.font).as_ref().to_vec()) {
                v.push(f);
            }
        }
    }
    v
}

pub struct Source {
    font: FontArc,
    k: f32,
}
impl Source {
    pub fn new(font: FontArc, cap: f32, em: f32) -> Source {
        let id = font.glyph_id('H');
        let h = if id.0 != 0 { font.outline(id).map(|o| o.bounds.max.y.max(o.bounds.min.y)).filter(|h| *h > 1.0) } else { None };
        let k = match h {
            Some(h) => cap / h,
            None => em / (font.ascent_unscaled() - font.descent_unscaled()).max(1.0),
        };
        Source { font, k }
    }
    pub fn has(&self, c: char) -> bool {
        self.font.glyph_id(c).0 != 0
    }
    pub fn chars(&self) -> Vec<char> {
        self.font.codepoint_ids().map(|(_, c)| c).collect()
    }
    pub fn glyph(&self, c: char, tracking: i16) -> Option<Glyph> {
        let id = self.font.glyph_id(c);
        if id.0 == 0 {
            return None;
        }
        let k = self.k;
        let pt = |p: Point, on: bool| Pt {
            x: (p.x * k).round().clamp(-16000.0, 16000.0) as i16,
            y: (p.y * k).round().clamp(-16000.0, 16000.0) as i16,
            on,
        };
        fn push(cur: &mut Vec<Pt>, p: Pt) {
            match cur.last_mut() {
                Some(l) if l.x == p.x && l.y == p.y => l.on |= p.on,
                _ => cur.push(p),
            }
        }
        fn flush(cur: &mut Vec<Pt>, out: &mut Vec<Vec<Pt>>) {
            if cur.len() > 3 && cur[0].x == cur[cur.len() - 1].x && cur[0].y == cur[cur.len() - 1].y {
                cur.pop();
            }
            if cur.len() >= 3 {
                out.push(std::mem::take(cur));
            } else {
                cur.clear();
            }
        }
        let (mut contours, mut cur, mut last): (Vec<Vec<Pt>>, Vec<Pt>, Option<Point>) = (vec![], vec![], None);
        for curve in self.font.outline(id).map(|o| o.curves).unwrap_or_default() {
            let (a, b) = match curve {
                OutlineCurve::Line(a, b) | OutlineCurve::Quad(a, _, b) | OutlineCurve::Cubic(a, _, _, b) => (a, b),
            };
            if last.is_none_or(|l| (l.x - a.x).abs() + (l.y - a.y).abs() > 0.01) {
                flush(&mut cur, &mut contours);
                cur.push(pt(a, true));
            }
            match curve {
                OutlineCurve::Line(..) => push(&mut cur, pt(b, true)),
                OutlineCurve::Quad(_, q, _) => {
                    cur.push(pt(q, false));
                    cur.push(pt(b, true));
                }
                OutlineCurve::Cubic(p0, p1, p2, p3) => {
                    let at = |t: f32| {
                        let u = 1.0 - t;
                        Point {
                            x: u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x,
                            y: u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y,
                        }
                    };
                    let der = |t: f32| {
                        let u = 1.0 - t;
                        Point {
                            x: 3.0 * u * u * (p1.x - p0.x) + 6.0 * u * t * (p2.x - p1.x) + 3.0 * t * t * (p3.x - p2.x),
                            y: 3.0 * u * u * (p1.y - p0.y) + 6.0 * u * t * (p2.y - p1.y) + 3.0 * t * t * (p3.y - p2.y),
                        }
                    };
                    for i in 0..4 {
                        let (t0, t1) = (i as f32 * 0.25, (i + 1) as f32 * 0.25);
                        let (q0, q3, d0, d1) = (at(t0), at(t1), der(t0), der(t1));
                        let s = 0.25 / 3.0;
                        let (q1, q2) = (Point { x: q0.x + d0.x * s, y: q0.y + d0.y * s }, Point { x: q3.x - d1.x * s, y: q3.y - d1.y * s });
                        cur.push(pt(
                            Point { x: (3.0 * (q1.x + q2.x) - q0.x - q3.x) * 0.25, y: (3.0 * (q1.y + q2.y) - q0.y - q3.y) * 0.25 },
                            false,
                        ));
                        cur.push(pt(q3, true));
                    }
                }
            }
            last = Some(b);
        }
        flush(&mut cur, &mut contours);
        if contours.is_empty() && !c.is_whitespace() {
            return None;
        }
        Some(Glyph {
            ch: c,
            advance: (self.font.h_advance_unscaled(id) * k + tracking as f32).round().clamp(0.0, 60000.0) as u16,
            contours,
        })
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/fallback/tests.rs"]
mod tests;
