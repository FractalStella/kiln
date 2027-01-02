//! What each kind of node works out from what comes in, beside the window.
use super::super::adjust;
use super::super::dots::Dot;
use super::super::layers::Correction;
use super::super::ops::{self, Img};
use super::pictures::{self, PATTERNS};
use super::specs::PIECE_DOTS;
use super::sprites::{self, Layout, PIVOTS};
use super::telling::{LOOKS, check, colour_blind, info, match_all, print_check};
use super::{Inks, Job, Kind, Looked, Made, Mask, Node, Pic, Value, Worked, flats, repair, shapes, specs};
use crate::util::color::rgb_hex;
use std::sync::Arc;

/// The grain of a filter that adds noise: always the same, or the picture would change each time it is worked out.
const GRAIN: u32 = 1;

impl Job {
    /// What comes in by dot `n`, the first joined first.
    fn inputs_of(&self, n: usize) -> impl Iterator<Item = &Value> {
        let from = self.node.kind.takes().get(n).map(|t| t.dot(n));
        self.inputs.iter().filter(move |(dot, _)| Some(*dot) == from).map(|(_, v)| &v.value)
    }
    fn pictures(&self, n: usize) -> Vec<&Pic> {
        self.inputs_of(n).filter_map(|v| if let Value::Picture(p) = v { Some(p) } else { None }).collect()
    }
    pub(super) fn picture(&self, n: usize) -> Option<&Pic> {
        self.pictures(n).first().copied()
    }
    fn masks(&self, n: usize) -> Vec<Mask> {
        self.inputs_of(n).filter_map(|v| if let Value::Mask(m) = v { Some(m.clone()) } else { None }).collect()
    }
    pub(super) fn mask(&self, n: usize) -> Option<Mask> {
        self.masks(n).into_iter().next()
    }
    pub(super) fn truths(&self, n: usize) -> impl Iterator<Item = bool> {
        self.inputs_of(n).filter_map(|v| if let Value::Truth(yes) = v { Some(*yes) } else { None })
    }


    pub fn run(&self) -> Worked {
        self.made(self.driven().as_ref().unwrap_or(&self.node)).unwrap_or_default()
    }

    /// What it makes with `node` as it is set now. None while something it needs is missing.
    fn made(&self, node: &Node) -> Option<Worked> {
        // A setting as a part of the whole.
        let part = |n: usize| node.value(n) / 100.0;
        Some(match node.kind {
            Kind::CleanLines => {
                let p = self.picture(0)?;
                let mut img = p.img();
                pictures::clean_lines(&mut img, part(0), node.ticked(1));
                picture(p.made(img))
            }
            Kind::Repair => {
                let (p, m) = (self.picture(0)?, self.mask(1)?);
                picture(p.made(repair::repair(&p.img(), &m, node.value(0) as i32)))
            }
            Kind::Tidy => {
                let p = self.picture(0)?;
                let mut img = p.img();
                pictures::tidy_pixels(&mut img, node.ticked(0), node.ticked(1));
                picture(p.made(img))
            }
            Kind::Flats => {
                let (lines, hints) = (self.picture(0)?, self.picture(1)?);
                let rev = self.inputs.iter().find(|(dot, _)| *dot == Dot::nth(0)).map_or(0, |(_, v)| v.rev);
                let flats::Flat { img, read, found, strokes } =
                    flats::flat(&lines.img(), rev, &hints.img(), node.ticked(0), self.read.as_ref())?;
                let wired = |n: usize| self.wired.contains(&(n + 1));
                let held = |n: usize| wired(n) || node.held >> n & 1 == 1;
                let table = flats::slots(&node.kept, &self.had, &found, &self.marks.now(&strokes, &found), held);
                let marks = self.marks.read(&table, &strokes, &found);
                // A picture only for the colours that are wired, as each takes as much memory as the whole.
                let part = |(n, c): (usize, &[u8; 3])| {
                    let name = format!("{} {}", lines.name, rgb_hex(*c));
                    wired(n).then(|| Value::Picture(Pic { name, ..lines.made(flats::only(&img, *c)) }))
                };
                let parts: Vec<Option<Value>> = table.iter().enumerate().map(part).collect();
                let mut worked = picture(lines.made(img));
                worked.outs.extend(parts);
                Worked { read: Some(read), inks: Some(Inks { table, found, marks }), ..worked }
            }
            Kind::Sheet => {
                let sprites = self.inputs_of(0).flat_map(|v| match v {
                    Value::Picture(p) => std::slice::from_ref(p),
                    Value::Frames(f) => f.as_slice(),
                    _ => &[],
                });
                let how = Layout {
                    pivot: PIVOTS.get(node.picked(0)).copied().unwrap_or(PIVOTS[0]),
                    even: node.picked(1) == 1,
                    space: node.picked(2) as u32,
                    trim: node.ticked(3),
                };
                picture(sprites::sheet(&sprites.collect::<Vec<_>>(), &how)?)
            }
            Kind::Slice => {
                let p = self.picture(0)?;
                let cell = [node.picked(0) as u32, node.picked(1) as u32];
                let pieces = sprites::slice(p, cell);
                let single: Vec<Option<Value>> = pieces.iter().take(PIECE_DOTS).map(|p| Some(Value::Picture(p.clone()))).collect();
                let mut outs = vec![Some(Value::Frames(Arc::new(pieces)))];
                outs.extend(single);
                Worked { outs, ..told(Made::Picture(sprites::cuts(p, p.small(), cell), None)) }
            }
            Kind::Directions => {
                let p = self.picture(0)?;
                let mut turned = p.img();
                ops::flip_h(&mut turned);
                let other = p.made(turned);
                let faces = if node.picked(0) == 0 { [p.clone(), other] } else { [other, p.clone()] };
                let named = faces.into_iter().zip(["left", "right"]).map(|(p, side)| Pic { name: format!("{} {side}", p.name), ..p });
                let both: Vec<Pic> = named.collect();
                let seen = both[1 - node.picked(0).min(1)].small();
                let outs = both.into_iter().map(|p| Some(Value::Picture(p))).collect();
                Worked { outs, ..told(Made::Picture(seen, None)) }
            }
            Kind::Tileset => {
                let (middle, edge) = (self.picture(0)?, self.picture(1)?);
                picture(middle.made(sprites::tileset(middle, edge, self.picture(2))))
            }
            Kind::Normals => {
                let p = self.picture(0)?;
                picture(p.made(sprites::normals(p, part(0))))
            }
            Kind::Index => {
                let p = self.picture(0)?;
                let (palette, own) = match self.slots(1) {
                    Some(c) => (c.clone(), None),
                    None => {
                        let own = self.own(p, node.picked(0).max(1));
                        (Arc::new(own.clone()), Some(own))
                    }
                };
                let mut img = p.img();
                colours::index(&mut img, &palette, part(1));
                let mut worked = picture(p.made(img));
                worked.outs.push(Some(Value::Colours(palette)));
                Worked { own, ..worked }
            }
            Kind::Check => told(check(self.picture(0)?.small(), LOOKS.get(node.picked(0)).copied().unwrap_or(LOOKS[0]))),
            Kind::ColourBlind => told(colour_blind(self.picture(0)?.small(), node.picked(0))),
            Kind::Info => told(info(self.picture(0)?)),
            Kind::Match => told(Made::Match(match_all(&self.pictures(0))?)),
            Kind::Compare => {
                let (mut both, after) = (self.picture(0)?.small(), self.picture(1)?.small());
                both.d.extend(ops::resize_nearest(&after, both.w, both.h).d);
                both.h *= 2;
                told(Made::Compare(both))
            }
            Kind::Repeat => {
                let p = self.picture(0)?;
                picture(p.made(shapes::repeat(&p.img(), [node.value(0), node.value(1)].map(|v| v.round() as i32))))
            }
            Kind::File => told(Made::Picture(self.picture(0)?.small(), None)),
            Kind::Print | Kind::Booklet => told(Made::Print(print_check(&self.pictures(0))?)),
            Kind::Variations
            | Kind::IfPicture
            | Kind::IfMask
            | Kind::IfColour
            | Kind::IfNumber
            | Kind::YesNo
            | Kind::Logic
            | Kind::CompareNumbers
            | Kind::Number
            | Kind::Maths
            | Kind::Random
            | Kind::Measure => self.decided(node)?,
            // `adjusted` does the first two; the others work nothing out.
            Kind::Filter | Kind::Correction | Kind::Layers | Kind::Note => return None,
        })
    }
}

fn told(made: Made) -> Worked {
    Worked { made: Some(made), ..Worked::default() }
}

pub(super) fn picture(p: Pic) -> Worked {
    Worked { outs: vec![Some(Value::Picture(p.clone()))], ..told(Made::Picture(p.small(), None)) }
}

pub(super) fn mask(m: Mask) -> Worked {
    Worked { made: shown_mask(&m), outs: vec![Some(Value::Mask(m))], ..Worked::default() }
}

fn shown_mask(m: &Mask) -> Option<Made> {
    let side = m.w.max(m.h).max(1) as f32;
    let small = (super::LOOKED_AT as f32 / side).min(1.0);
    let seen = m.fitted((m.w as f32 * small).ceil() as i32, (m.h as f32 * small).ceil() as i32);
    Some(Made::Picture(seen.seen(), None))
}
