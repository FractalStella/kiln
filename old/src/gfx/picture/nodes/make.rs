//! What each kind of node works out from what comes in, beside the window.
use super::super::adjust;
use super::super::dots::Dot;
use super::super::layers::Correction;
use super::super::ops::{self, Img};
use super::super::slots::Slots;
use super::colours::{self, WAYS};
use super::pictures::{self, PATTERNS};
use super::specs::PIECE_DOTS;
use super::sprites::{self, Layout, PIVOTS};
use super::telling::{LOOKS, MATCHED, TONES, check, colour_blind, info, match_all, print_check, ramp, together};
use super::{Inks, Job, Kind, Looked, Made, Mask, Node, Pic, Value, Worked, flats, masks, repair, shapes, specs};
use crate::util::color::{main_colours, main_colours_by_share, rgb_hex};
use std::sync::Arc;

/// How many colours Recolour takes from another picture, or shows of its own for Palette swap.
const OTHERS: usize = 8;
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
    fn slots(&self, n: usize) -> Option<&Arc<Slots>> {
        self.inputs_of(n).find_map(|v| if let Value::Colours(c) = v { Some(c) } else { None })
    }
    pub(super) fn truths(&self, n: usize) -> impl Iterator<Item = bool> {
        self.inputs_of(n).filter_map(|v| if let Value::Truth(yes) = v { Some(*yes) } else { None })
    }
    fn colours(&self, n: usize) -> Option<&Vec<[u8; 3]>> {
        self.slots(n).map(|s| &s.colours).filter(|c| !c.is_empty())
    }

    /// The node's own colours for `p`: the main ones of the picture, at most `most`, with the changes made to them.
    fn own(&self, p: &Pic, most: usize) -> Slots {
        let small = p.small();
        // Index colours needs as many as it is set to, also ones that look alike.
        let mut found: Vec<[u8; 3]> = match self.node.kind {
            Kind::Index => main_colours(&small.d, most),
            _ => main_colours_by_share(&small.d, most).into_iter().map(|c| c.0).collect(),
        };
        // A large plain area gives the same colour several times.
        let mut seen = std::collections::HashSet::new();
        found.retain(|c| seen.insert(*c));
        match &self.node.slots {
            Some(kept) => kept.with_found(&found),
            None => Slots::of(&found),
        }
    }

    pub fn run(&self) -> Worked {
        if matches!(self.node.kind, Kind::Filter | Kind::Correction) {
            return self.adjusted().unwrap_or_default();
        }
        self.made(self.driven().as_ref().unwrap_or(&self.node)).unwrap_or_default()
    }

    /// What it makes with `node` as it is set now. None while something it needs is missing.
    fn made(&self, node: &Node) -> Option<Worked> {
        // A setting as a part of the whole.
        let part = |n: usize| node.value(n) / 100.0;
        Some(match node.kind {
            Kind::Generate => {
                let pattern = PATTERNS.get(node.picked(0)).copied().unwrap_or(PATTERNS[0]);
                let size = (node.value(3) as i32, node.value(4) as i32);
                picture(Pic::new(pictures::generate(pattern, size, node.value(1), node.picked(2) as u32), node.label()))
            }
            Kind::CleanLines => {
                let p = self.picture(0)?;
                let mut img = p.img();
                pictures::clean_lines(&mut img, part(0), node.ticked(1));
                picture(p.made(img))
            }
            Kind::Warp => {
                let (p, by) = (self.picture(0)?, self.picture(1)?);
                picture(p.made(pictures::bend(&p.img(), &by.img(), node.value(0))))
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
            Kind::Switch => {
                let all = self.pictures(0);
                picture((*all.get(node.picked(0)).or(all.last())?).clone())
            }
            Kind::Recolour => {
                let p = self.picture(0)?;
                let way = WAYS.get(node.picked(0)).copied().unwrap_or(WAYS[0]);
                let mut img = p.img();
                if node.has_own() && self.inputs_of(1).next().is_none() {
                    let own = self.own(p, OTHERS);
                    colours::swap(&mut img, own.began(), &own.colours);
                    return Some(Worked { own: Some(own), ..picture(p.made(img)) });
                }
                match (self.colours(1), self.picture(1)) {
                    (Some(palette), _) => colours::recolour(&mut img, palette, way),
                    (None, Some(other)) if way == colours::Way::Mood => colours::mood(&mut img, &other.small()),
                    (None, other) => colours::recolour(&mut img, &main_colours(&other?.small().d, OTHERS), way),
                }
                picture(p.made(img))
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
            Kind::Split => {
                let p = self.picture(0)?;
                let count = node.picked(0).max(1);
                let own = || main_colours_by_share(&p.small().d, count).into_iter().map(|c| c.0).collect();
                let mut inks: Vec<[u8; 3]> = self.colours(1).map_or_else(own, |c| c.to_vec());
                let mut seen = std::collections::HashSet::new();
                inks.retain(|c| seen.insert(*c));
                inks.truncate(count);
                let img = p.img();
                let mut seen = p.small();
                ops::quantize_palette(&mut seen, &inks);
                let outs = colours::split(&img, &inks).into_iter().map(|m| Some(Value::Mask(m))).collect();
                Worked { outs, ..told(Made::Picture(seen, None)) }
            }
            Kind::Palette => {
                if let Some(held) = node.slots.as_ref().filter(|_| node.holds()) {
                    // No longer of a picture, so each counts the same.
                    let found = held.colours.iter().map(|c| (*c, 1.0 / held.colours.len() as f32)).collect();
                    return Some(Worked { outs: vec![Some(Value::Colours(Arc::new(held.clone())))], ..told(Made::Colours(found)) });
                }
                let found = {
                    let seen: Vec<Img> = self.pictures(0).into_iter().map(Pic::small).collect();
                    together(&seen, specs::COUNT.get(node.picked(0)).copied().unwrap_or(specs::COUNT[0]))?
                };
                let colours: Vec<[u8; 3]> = found.iter().map(|c| c.0).collect();
                Worked { outs: vec![Some(Value::Colours(Arc::new(Slots::of(&colours))))], ..told(Made::Colours(found)) }
            }
            Kind::Shades => {
                let from = match self.colours(0) {
                    Some(c) => c.to_vec(),
                    None => main_colours_by_share(&self.picture(0)?.small().d, MATCHED).into_iter().map(|c| c.0).collect(),
                };
                let ramps: Vec<Vec<[u8; 3]>> = from.into_iter().map(ramp).collect();
                Worked { outs: vec![Some(Value::Colours(Arc::new(Slots::of(&ramps.concat()))))], ..told(Made::Ramps(ramps)) }
            }
            Kind::ColourMask => mask(masks::of_colour(&self.picture(0)?.img(), node.ink(0), part(1), part(2))),
            Kind::LightMask => {
                let all = masks::of_light(&self.picture(0)?.img(), [part(0), part(1)], part(2));
                // The three as three greys, as the Three-tone check has them.
                let grey = |i: usize| all.iter().zip(TONES).map(|(m, tone)| f32::from(m.d[i]) / 255.0 * f32::from(tone)).sum::<f32>();
                let seen = Mask { d: Arc::new((0..all[0].d.len()).map(|i| grey(i).min(255.0) as u8).collect()), ..all[0] };
                Worked { made: shown_mask(&seen), outs: all.into_iter().map(|m| Some(Value::Mask(m))).collect(), ..Worked::default() }
            }
            Kind::Grow => {
                let m = self.mask(0)?.grown(node.value(0), node.value(1));
                mask(if node.ticked(2) { m.inside_out() } else { m })
            }
            Kind::Combine => {
                let all = self.masks(0);
                let how = masks::JOINS.get(node.picked(0)).copied().unwrap_or(masks::Join::Add);
                mask(all.first()?.joined(&all[1..], how))
            }
            Kind::Fade => mask(self.mask(0)?.faded_to(&self.mask(1)?, node.picked(0) == 0)),
            Kind::CutOut => {
                let (p, m) = (self.picture(0)?, self.mask(1)?);
                let m = if node.ticked(0) { m.inside_out() } else { m };
                picture(p.made(masks::cut_out(p.img(), &m)))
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
            Kind::Blend => {
                let (lower, upper) = (self.picture(0)?, self.picture(1)?);
                picture(lower.made(shapes::blend(lower.img(), &upper.img(), self.mask(2), node.picked(0) as u8, part(1))))
            }
            Kind::Transform => {
                let p = self.picture(0)?;
                let how = shapes::Moved {
                    by: [node.value(0), node.value(1)],
                    scale: part(2),
                    turn: node.value(3),
                    flip: [node.ticked(4), node.ticked(5)],
                    smooth: !node.ticked(6),
                };
                picture(p.made(shapes::transform(&p.img(), &how)))
            }
            Kind::Resize => {
                let p = self.picture(0)?;
                picture(p.made(shapes::resize(&p.img(), part(0), !node.ticked(1))))
            }
            Kind::Trim => {
                let p = self.picture(0)?;
                let kept = if node.ticked(0) { sprites::seen(p) } else { [0, 0, p.w, p.h] };
                picture(p.made(shapes::framed(&p.img(), kept, node.value(1) as i32)))
            }
            Kind::Repeat => {
                let p = self.picture(0)?;
                picture(p.made(shapes::repeat(&p.img(), [node.value(0), node.value(1)].map(|v| v.round() as i32))))
            }
            Kind::Outline => {
                let p = self.picture(0)?;
                picture(p.made(shapes::outline(&p.img(), node.picked(0) == 1, node.ink(1), node.value(2), node.ticked(3))))
            }
            Kind::Shadow => {
                let p = self.picture(0)?;
                let by = [node.value(1) as i32, node.value(2) as i32];
                picture(p.made(shapes::shadow(&p.img(), node.ink(0), by, node.picked(3) as u32, part(4), node.ticked(5))))
            }
            Kind::RimLight => {
                let p = self.picture(0)?;
                picture(p.made(shapes::rim_light(&p.img(), node.ink(0), node.value(1), [node.value(2), node.value(3)], part(4))))
            }
            Kind::ShapeMask => {
                let m = masks::of_shape(&self.picture(0)?.img());
                mask(if node.ticked(0) { m.inside_out() } else { m })
            }
            Kind::Channels => {
                let p = self.picture(0)?;
                let outs = shapes::channels(&p.img()).into_iter().map(|m| Some(Value::Mask(m))).collect();
                Worked { outs, ..told(Made::Picture(p.small(), None)) }
            }
            Kind::JoinChannels => picture(Pic::new(shapes::joined([0, 1, 2, 3].map(|n| self.mask(n)))?, node.label())),
            Kind::Solid => {
                let [r, g, b] = node.ink(0);
                picture(Pic::new(shapes::pattern(None, [[r, g, b, 255]; 2], 1, [node.value(1), node.value(2)]), node.label()))
            }
            Kind::Gradient => {
                let ends = [node.ink(1), node.ink(2)];
                picture(Pic::new(shapes::gradient(node.picked(0), ends, node.value(3), [node.value(4), node.value(5)]), node.label()))
            }
            Kind::Pattern => {
                let ([r, g, b], [x, y, z]) = (node.ink(1), node.ink(2));
                let inks = [[r, g, b, 255], [x, y, z, if node.ticked(3) { 0 } else { 255 }]];
                let size = [node.value(5), node.value(6)];
                picture(Pic::new(shapes::pattern(Some(node.picked(0)), inks, node.picked(4) as u32, size), node.label()))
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

    /// The Filter and the Correction node. The correction is there without a picture too.
    fn adjusted(&self) -> Option<Worked> {
        let a = self.node.adjust.as_ref()?;
        let p = self.picture(0);
        let out = p.map(|p| {
            let before = p.img();
            let after = adjust::run(a.kind, &a.params, before.clone(), GRAIN, [0, 0]);
            let mask = self.mask(1).map(|m| m.fitted(before.w, before.h));
            p.made(match mask {
                Some(m) => adjust::masked(&before, after, |i| m.d.get(i).copied().unwrap_or(0)),
                None => after,
            })
        });
        let looked = p.map(|p| {
            let seen = p.small();
            Box::new(Looked { hist: [0, 1, 2, 3].map(|c| adjust::histogram(&seen, c)), size: [p.w as f32, p.h as f32] })
        });
        let mut worked = Worked { looked, ..out.map(picture).unwrap_or_default() };
        if self.node.kind == Kind::Correction {
            worked.outs.resize_with(1, || None);
            worked.outs.insert(0, Correction::new(a.kind, &a.params).map(Value::Correction));
        }
        Some(worked)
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
