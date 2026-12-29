//! The board's information nodes: what each kind takes and what it works out from the canvases joined to it. A node
//! never changes a canvas. The work runs beside the window (`Nodes::refresh`) and again only when its canvases or
//! settings change; links_ui.rs feeds it and nodes_ui.rs draws it.
use super::Img;
use super::ops;
use crate::gfx::booklet::pages::{self, Role};
use crate::ui::background::{self, Pending};
use crate::util::color::{apart, luma, main_colours_by_share};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Layers,
    Palette,
    Shades,
    Match,
    Recolour,
    Check,
    Print,
    Note,
}

impl Kind {
    pub const ALL: [Kind; 8] =
        [Kind::Layers, Kind::Palette, Kind::Shades, Kind::Match, Kind::Recolour, Kind::Check, Kind::Print, Kind::Note];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Layers => "Layers",
            Kind::Palette => "Palette",
            Kind::Shades => "Shades",
            Kind::Match => "Colour match",
            Kind::Recolour => "Recolour",
            Kind::Check => "Check view",
            Kind::Print => "Print check",
            Kind::Note => "Note",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Kind::Layers => "layers",
            Kind::Palette => "swatches",
            Kind::Shades => "opacity",
            Kind::Match => "blend",
            Kind::Recolour => "swap",
            Kind::Check => "filter",
            Kind::Print => "measure",
            Kind::Note => "note",
        }
    }
    pub fn used_for(self) -> crate::theme::NodeUse {
        match self {
            Kind::Layers => crate::theme::NodeUse::Canvas,
            Kind::Palette | Kind::Shades | Kind::Recolour => crate::theme::NodeUse::Colours,
            Kind::Match | Kind::Check | Kind::Print | Kind::Note => crate::theme::NodeUse::Check,
        }
    }
    /// What it does, for its row in the menu.
    pub fn tip(self) -> &'static str {
        match self {
            Kind::Layers => "A dot for every layer of a canvas, to wire them on one by one",
            Kind::Palette => "The main colours of the canvases joined to it",
            Kind::Shades => "Lighter and darker steps of each colour",
            Kind::Match => "How close the colours of each canvas are to the first one's",
            Kind::Recolour => "The canvas in the colours of a palette",
            Kind::Check => "The canvas in grey, in three tones, mirrored or blurred",
            Kind::Print => "What to put right before the booklet is printed",
            Kind::Note => "Words beside a canvas",
        }
    }
    /// What to join when it has nothing to show.
    pub fn wants(self) -> &'static str {
        match self {
            Kind::Match => "Join two canvases or more",
            Kind::Recolour => "Join a canvas and a palette",
            Kind::Shades => "Join a palette or a canvas",
            Kind::Note => "Double-click to write",
            Kind::Layers | Kind::Palette | Kind::Check | Kind::Print => "Join a canvas",
        }
    }
}

/// How a Check view node shows its canvas.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    #[default]
    Grey,
    Tones,
    Mirrored,
    Blurred,
}

impl Look {
    pub const ALL: [(Look, &'static str); 4] =
        [(Look::Grey, "Grey"), (Look::Tones, "Three tones"), (Look::Mirrored, "Mirrored"), (Look::Blurred, "Blurred")];
}

/// How many colours a palette may show.
pub const COUNTS: [u8; 5] = [4, 6, 8, 12, 16];
const COUNT: u8 = 8;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Node {
    pub id: u32,
    pub kind: Kind,
    /// Its upper left corner and width in board pixels; its height follows from what it shows.
    pub at: [i32; 2],
    pub width: i32,
    #[serde(default = "count")]
    pub count: u8,
    #[serde(default)]
    pub look: Look,
    /// Recolour by how light a colour is, not by the nearest colour.
    #[serde(default)]
    pub by_light: bool,
    #[serde(default)]
    pub text: String,
    /// The folders whose contents a Layers node lists, by their numbers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<u32>,
}

fn count() -> u8 {
    COUNT
}

impl Node {
    pub fn new(id: u32, kind: Kind, at: [i32; 2], width: i32) -> Node {
        Node { id, kind, at, width, count: COUNT, look: Look::default(), by_light: false, text: String::new(), open: vec![] }
    }
}

/// A canvas as a node reads it.
#[derive(Clone)]
pub struct Pic {
    pub id: u32,
    pub rev: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub dpi: u32,
    pub role: Role,
    pub rgba: Arc<Vec<u8>>,
}

/// What a node is asked to work out.
pub struct Job {
    pub node: Node,
    /// The canvases joined to it; for Print check the whole booklet, in order.
    pub pictures: Vec<Pic>,
    pub colours: Vec<[u8; 3]>,
}

pub type Shares = Vec<([u8; 3], f32)>;

/// A canvas's main colours, and how close they are to those of the first canvas, from 0 to 1.
#[derive(Clone, PartialEq, Debug)]
pub struct Matched {
    pub name: String,
    pub colours: Shares,
    pub close: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Finding {
    pub good: bool,
    pub text: String,
}

pub enum Made {
    Colours(Shares),
    Ramps(Vec<Vec<[u8; 3]>>),
    Match(Vec<Matched>),
    /// A picture, and for three tones how much of it each tone takes, the darkest first.
    Picture(Img, Option<[f32; 3]>),
    Print(Vec<Finding>),
}

/// Pictures are looked at no larger than this: enough for their colours and for a node on screen.
const LOOKED_AT: usize = 512;
/// The colours compared between canvases.
const MATCHED: usize = 6;
/// Colours further apart than this do not match at all.
const FAR: f32 = 0.35;
/// How far towards white and black the outer steps of a ramp go.
const RAMP: [f32; 5] = [0.6, 0.3, 0.0, -0.3, -0.6];
/// The edges between the three tones, as grey from 0 to 255.
const TONE_EDGES: [u8; 2] = [85, 170];
const TONES: [u8; 3] = [40, 128, 225];
/// The blur of a picture seen through half-closed eyes, as a part of its longer side.
const BLUR: f32 = 0.02;
/// What a print shop asks for as a rule.
const PRINT_DPI: u32 = 300;
/// A page counts as blank when no pixel is further than this from the first one.
const BLANK_WITHIN: u8 = 3;

impl Job {
    fn key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let n = &self.node;
        (n.kind, n.count, n.look, n.by_light, &self.colours).hash(&mut h);
        for p in &self.pictures {
            (p.id, p.rev, &p.name, p.w, p.h, p.dpi, p.role as u8).hash(&mut h);
        }
        h.finish()
    }

    pub fn run(&self) -> Option<Made> {
        let small = |p: &Pic| {
            let (w, h, d) = ops::thumb(p.w as usize, p.h as usize, &p.rgba, LOOKED_AT);
            Img { w: w as i32, h: h as i32, d }
        };
        Some(match self.node.kind {
            Kind::Palette => Made::Colours(together(&self.pictures.iter().map(small).collect::<Vec<_>>(), usize::from(self.node.count))?),
            Kind::Shades => {
                let mut from = self.colours.clone();
                if from.is_empty() {
                    let seen = self.pictures.first().map(small)?;
                    from = main_colours_by_share(&seen.d, MATCHED).into_iter().map(|c| c.0).collect();
                }
                Made::Ramps(from.into_iter().map(ramp).collect())
            }
            Kind::Match => {
                let all: Vec<(String, Shares)> =
                    self.pictures.iter().map(|p| (p.name.clone(), main_colours_by_share(&small(p).d, MATCHED))).collect();
                let first = all.first().filter(|_| all.len() > 1)?.1.clone();
                Made::Match(all.into_iter().map(|(name, colours)| Matched { name, close: closeness(&first, &colours), colours }).collect())
            }
            Kind::Recolour => {
                let mut seen = self.pictures.first().map(small)?;
                if self.colours.is_empty() {
                    return None;
                }
                recolour(&mut seen, &self.colours, self.node.by_light);
                Made::Picture(seen, None)
            }
            Kind::Check => check(self.pictures.first().map(small)?, self.node.look),
            Kind::Print => Made::Print(print_check(&self.pictures)?),
            Kind::Layers | Kind::Note => return None,
        })
    }
}

/// The main colours of several pictures, each picture counting the same whatever its size.
fn together(pictures: &[Img], n: usize) -> Option<Shares> {
    if pictures.is_empty() {
        return None;
    }
    if let [one] = pictures {
        return Some(main_colours_by_share(&one.d, n));
    }
    let least = pictures.iter().map(|p| p.d.len() / 4).min().unwrap_or(1).max(1);
    let mut all = Vec::with_capacity(least * 4 * pictures.len());
    for p in pictures {
        let count = p.d.len() / 4;
        for k in 0..least {
            all.extend_from_slice(&p.d[k * count / least * 4..][..4]);
        }
    }
    Some(main_colours_by_share(&all, n))
}

/// A colour's steps, light to dark, with the colour itself in the middle.
fn ramp(c: [u8; 3]) -> Vec<[u8; 3]> {
    RAMP.iter()
        .map(|by| {
            let end = if *by > 0.0 { 255.0 } else { 0.0 };
            c.map(|v| (f32::from(v) + (end - f32::from(v)) * by.abs()).round() as u8)
        })
        .collect()
}

/// How close two canvases' colours are, from 0 to 1: every colour looks for its nearest on the other side, and counts for as
/// much of the picture as it takes.
fn closeness(a: &Shares, b: &Shares) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let one_way = |from: &Shares, to: &Shares| -> f32 {
        let far = |c: [u8; 3]| to.iter().map(|t| apart(t.0, c)).fold(f32::MAX, f32::min);
        from.iter().map(|(c, share)| share * (1.0 - (far(*c) / FAR).min(1.0))).sum::<f32>()
            / from.iter().map(|c| c.1).sum::<f32>().max(f32::EPSILON)
    };
    (one_way(a, b) + one_way(b, a)) * 0.5
}

fn light([r, g, b]: [u8; 3]) -> f32 {
    luma([r, g, b].map(|v| f32::from(v) / 255.0))
}

/// Gives every pixel a colour of `palette`: the nearest, or the one at its lightness with the palette ordered from dark
/// to light.
pub fn recolour(img: &mut Img, palette: &[[u8; 3]], by_light: bool) {
    use rayon::prelude::*;
    if !by_light || palette.is_empty() {
        return ops::quantize_palette(img, palette);
    }
    let mut ordered = palette.to_vec();
    ordered.sort_by(|a, b| light(*a).total_cmp(&light(*b)));
    img.d.par_chunks_mut(4).with_min_len(4096).for_each(|p| {
        let at = (light([p[0], p[1], p[2]]) * ordered.len() as f32) as usize;
        p[..3].copy_from_slice(&ordered[at.min(ordered.len() - 1)]);
    });
}

fn check(mut seen: Img, look: Look) -> Made {
    let mut shares = None;
    match look {
        Look::Grey | Look::Tones => {
            let mut counts = [0usize; 3];
            for p in seen.d.chunks_exact_mut(4) {
                let mut v = (light([p[0], p[1], p[2]]) * 255.0).round() as u8;
                if look == Look::Tones {
                    let tone = TONE_EDGES.iter().filter(|e| v >= **e).count();
                    counts[tone] += usize::from(p[3] > 0);
                    v = TONES[tone];
                }
                p[..3].fill(v);
            }
            let all = counts.iter().sum::<usize>().max(1) as f32;
            shares = (look == Look::Tones).then(|| counts.map(|c| c as f32 / all));
        }
        Look::Mirrored => {
            for row in seen.d.chunks_exact_mut(seen.w.max(1) as usize * 4) {
                let (pixels, _) = row.as_chunks_mut::<4>();
                pixels.reverse();
            }
        }
        Look::Blurred => {
            let radius = seen.w.max(seen.h) as f32 * BLUR;
            ops::blur(&mut seen, radius);
        }
    }
    Made::Picture(seen, shares)
}

fn blank(p: &Pic) -> bool {
    let Some(first) = p.rgba.first_chunk::<4>() else { return true };
    p.rgba.chunks_exact(4).all(|q| q.iter().zip(first).all(|(a, b)| a.abs_diff(*b) <= BLANK_WITHIN))
}

fn print_check(book: &[Pic]) -> Option<Vec<Finding>> {
    use crate::util::text::pl;
    let first = book.iter().find(|p| p.role != Role::Double).or(book.first())?;
    let mut out = vec![];
    let mut say = |good: bool, text: String| out.push(Finding { good, text });
    let roles: Vec<Role> = book.iter().map(|p| p.role).collect();
    let (faces, blanks) = (pages::faces(&roles).len(), pages::blanks_added(&roles));
    match blanks {
        0 => say(true, pl(format!("{faces} page(s) on {} sheet(s)", faces / 4))),
        n => say(false, pl(format!("{n} blank page(s) added to fill {faces}"))),
    }
    let single = |p: &Pic| (if p.role == Role::Double { p.w / 2 } else { p.w }, p.h);
    match book.iter().filter(|p| single(p) != single(first)).count() {
        0 => say(true, format!("All pages are {} × {}", single(first).0, first.h)),
        n => say(false, pl(format!("{n} canvas(es) differ in size from {}", first.name))),
    }
    let low = book.iter().map(|p| p.dpi).min().unwrap_or(PRINT_DPI);
    say(low >= PRINT_DPI, if low >= PRINT_DPI { format!("{low} dpi") } else { format!("{low} dpi, print asks for {PRINT_DPI}") });
    for (role, name) in [(Role::Cover, "cover"), (Role::BackCover, "back cover")] {
        if !roles.contains(&role) {
            say(false, format!("No {name}"));
        }
    }
    let empty: Vec<&str> = book.iter().filter(|p| blank(p)).map(|p| p.name.as_str()).collect();
    match empty.as_slice() {
        [] => {}
        [one] => say(false, format!("{one} is blank")),
        [one, more @ ..] => say(false, format!("{one} and {} more are blank", more.len())),
    }
    Some(out)
}

/// What a node shows now, and the texture of its picture.
struct Shown {
    key: u64,
    made: Option<Made>,
    texture: Option<egui::TextureHandle>,
    /// The work broke off, so it has nothing to show though all it needs is there.
    failed: bool,
}

/// What the nodes have worked out.
#[derive(Default)]
pub struct Nodes {
    shown: HashMap<u32, Shown>,
    working: HashMap<u32, (u64, Option<Pending<Option<Made>>>)>,
}

impl Nodes {
    pub fn made(&self, node: u32) -> Option<&Made> {
        self.shown.get(&node)?.made.as_ref()
    }
    pub fn texture(&self, node: u32) -> Option<&egui::TextureHandle> {
        self.shown.get(&node)?.texture.as_ref()
    }
    /// What a node with nothing to show says.
    pub fn says(&self, node: &Node) -> &'static str {
        match self.shown.get(&node.id) {
            Some(s) if s.failed => "This could not be worked out",
            _ if self.working.contains_key(&node.id) => "Working…",
            _ => node.kind.wants(),
        }
    }
    /// The colours a node passes on.
    pub fn colours(&self, node: u32) -> Vec<[u8; 3]> {
        match self.made(node) {
            Some(Made::Colours(c)) => c.iter().map(|c| c.0).collect(),
            Some(Made::Ramps(r)) => r.concat(),
            _ => vec![],
        }
    }
    /// Works the node out again when what it reads has changed. What it showed stays until the answer is there.
    pub fn refresh(&mut self, ctx: &egui::Context, job: Job) {
        let id = job.node.id;
        let key = job.key();
        if let Some((for_key, slot)) = self.working.get_mut(&id) {
            let Some(made) = background::done(slot) else { return };
            let failed = made.is_none();
            let made = made.flatten();
            let texture = match &made {
                Some(Made::Picture(img, _)) => {
                    let pixels = egui::ColorImage::from_rgba_unmultiplied([img.w as usize, img.h as usize], &img.d);
                    Some(ctx.load_texture(format!("paint_node_{id}"), pixels, egui::TextureOptions::LINEAR))
                }
                _ => None,
            };
            self.shown.insert(id, Shown { key: *for_key, made, texture, failed });
            self.working.remove(&id);
        }
        if self.shown.get(&id).is_none_or(|s| s.key != key) {
            self.working.insert(id, (key, Some(background::start(move || job.run()))));
        }
    }
    /// Lets go of what nodes that are gone showed.
    pub fn keep(&mut self, there: impl Fn(u32) -> bool) {
        self.shown.retain(|id, _| there(*id));
        self.working.retain(|id, _| there(*id));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/nodes/tests.rs"]
mod tests;
