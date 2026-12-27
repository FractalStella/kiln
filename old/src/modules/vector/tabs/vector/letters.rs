use super::model::{Anchor, Sub};
use eframe::egui::{Vec2, vec2};
use ttf_parser::{Face, OutlineBuilder};

static FONT: &[u8] = include_bytes!("../../../../../assets/fonts/Inter-Medium.ttf");

struct Trace {
    subs: Vec<Sub>,
    open: Vec<Anchor>,
    place: Box<dyn Fn(f32, f32) -> Vec2>,
}

impl Trace {
    fn end(&mut self) {
        let mut anchors = std::mem::take(&mut self.open);
        if anchors.len() > 1 && anchors[0].p == anchors[anchors.len() - 1].p {
            let last = anchors.pop().unwrap();
            anchors[0].i = last.i;
        }
        if anchors.len() > 1 {
            self.subs.push(Sub { anchors, closed: true });
        }
    }
    fn curve(&mut self, first: Vec2, second: Vec2, to: Vec2) {
        if let Some(last) = self.open.last_mut() {
            last.o = [first.x, first.y];
        }
        let mut anchor = Anchor::corner(to);
        anchor.i = [second.x, second.y];
        self.open.push(anchor);
    }
}

impl OutlineBuilder for Trace {
    fn move_to(&mut self, x: f32, y: f32) {
        self.end();
        let at = (self.place)(x, y);
        self.open.push(Anchor::corner(at));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let at = (self.place)(x, y);
        self.open.push(Anchor::corner(at));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (hold, to) = ((self.place)(x1, y1), (self.place)(x, y));
        let from = self.open.last().map_or(to, |a| vec2(a.p[0], a.p[1]));
        self.curve(from + (hold - from) * (2.0 / 3.0), to + (hold - to) * (2.0 / 3.0), to);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, to) = ((self.place)(x1, y1), (self.place)(x2, y2), (self.place)(x, y));
        self.curve(a, b, to);
    }
    fn close(&mut self) {
        self.end();
    }
}

fn face() -> Option<Face<'static>> {
    Face::parse(FONT, 0).ok()
}

pub fn width(letter: char, size: f32) -> f32 {
    let Some(face) = face() else { return size * 0.55 };
    let units = size / face.units_per_em() as f32;
    face.glyph_index(letter).and_then(|g| face.glyph_hor_advance(g)).map_or(size * 0.55, |a| a as f32 * units)
}

pub fn outline(letter: char, size: f32, at: Vec2, turn: f32) -> Vec<Sub> {
    let Some(face) = face() else { return vec![] };
    let Some(glyph) = face.glyph_index(letter) else { return vec![] };
    let units = size / face.units_per_em() as f32;
    let (sin, cos) = turn.sin_cos();
    let place = Box::new(move |x: f32, y: f32| {
        let (x, y) = (x * units, -y * units);
        at + vec2(x * cos - y * sin, x * sin + y * cos)
    });
    let mut trace = Trace { subs: vec![], open: vec![], place };
    face.outline_glyph(glyph, &mut trace);
    trace.end();
    trace.subs
}
