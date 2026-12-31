//! The templates that come with Kiln. Each is made with the board's own rules, so it is never one that could not be wired by
//! hand.
use super::super::adjust::{self, Params};
use super::super::dots::Dot;
use super::super::layers::MODES;
use super::super::links::{Arrow, End, Links};
use super::super::nodes::{Adjust, Kind, packed};
use super::super::ops::{Halftone, ToneInk};
use super::{At, Template, VERSION};
use crate::ui::nodekit;
use std::sync::LazyLock;

/// A node's width here, and the steps from one to the next across and down: a preview of a tall page fits between two.
const WIDTH: i32 = 256;
const ACROSS: i32 = 330;
const DOWN: i32 = 560;

pub struct Ready {
    pub icon: &'static str,
    /// What it does, in a few words beside its name.
    pub what: &'static str,
    /// What else people call it, for the search.
    pub also: &'static str,
    template: Template,
}

impl Ready {
    pub fn template(&self) -> &Template {
        &self.template
    }
    /// The template for a picture of this size.
    pub fn sized(&self, size: Option<[u32; 2]>) -> Template {
        let mut t = self.template.clone();
        if let Some(size) = size {
            t.sized(size);
        }
        t
    }
}

/// A template being made.
#[derive(Default)]
struct Make {
    links: Links,
    feeds: Vec<At>,
}

impl Make {
    /// A node in this column and row, with its settings by their places.
    fn node(&mut self, kind: Kind, [x, y]: [i32; 2], sets: &[(usize, f32)]) -> u32 {
        let id = self.links.add_node(kind, [x * ACROSS, y * DOWN], WIDTH);
        if let Some(n) = self.links.node_mut(id) {
            sets.iter().for_each(|(k, v)| n.set(*k, *v));
        }
        id
    }
    fn adjust(&mut self, node: Kind, kind: adjust::Kind, at: [i32; 2], set: impl FnOnce(&mut Params)) -> u32 {
        let id = self.node(node, at, &[]);
        let mut params = Params::default();
        set(&mut params);
        if let Some(n) = self.links.node_mut(id) {
            n.adjust = Some(Adjust { kind, params });
        }
        id
    }
    fn filter(&mut self, kind: adjust::Kind, at: [i32; 2], set: impl FnOnce(&mut Params)) -> u32 {
        self.adjust(Kind::Filter, kind, at, set)
    }
    fn correct(&mut self, kind: adjust::Kind, at: [i32; 2], set: impl FnOnce(&mut Params)) -> u32 {
        self.adjust(Kind::Correction, kind, at, set)
    }
    /// The picture of `from` goes into the dot `n` of `to`.
    fn wire(&mut self, from: u32, to: u32, n: usize) {
        let corrects = self.links.node(from).is_some_and(|x| x.kind == Kind::Correction);
        // The first dot of a Correction gives the correction itself.
        let out = Dot::nth(usize::from(corrects));
        let joined = self.links.join(Arrow { from: End::Node(from), out, to: End::Node(to), into: Dot::nth(n), guide: false });
        debug_assert!(joined.is_ok(), "{joined:?}");
    }
    fn chain(&mut self, nodes: &[u32]) {
        nodes.windows(2).for_each(|w| self.wire(w[0], w[1], 0));
    }
    /// The picture the template is put on goes into the dot `n` of `to`.
    fn feed(&mut self, to: u32, n: usize) {
        self.feeds.push((to, Dot::nth(n)));
    }
    fn done(mut self, name: &str) -> Template {
        let all = self.links.nodes.iter().map(|n| n.id).collect();
        if let Some(k) = nodekit::group(&mut self.links.groups, &all) {
            self.links.groups[k].name = name.into();
        }
        let Links { nodes, arrows, groups, .. } = self.links;
        Template { version: VERSION, name: name.into(), nodes, arrows, groups, feeds: vec![self.feeds], out: None }
    }
}

/// The place of a blend mode in Blend two pictures.
fn mode(name: &str) -> f32 {
    MODES.iter().position(|m| *m == name).unwrap_or(0) as f32
}

/// The way of recolouring whose colours are changed in the node, among those of Recolour.
const SWAP: (usize, f32) = (0, 2.0);
const WHITE: [u8; 3] = [255, 255, 255];
const INK: [u8; 3] = [24, 20, 28];

type Row = (&'static str, &'static str, &'static str, &'static str, fn(&mut Make));

/// Name, icon, what it does, other words, and how it is made.
const ROWS: &[Row] = &[
    ("Quick recolour", "bucket", "Flat colours, then swap each one", "palette swap flat colours redesign fill line art", |m| {
        let flats = m.node(Kind::Flats, [0, 0], &[]);
        let swap = m.node(Kind::Recolour, [1, 0], &[SWAP]);
        m.chain(&[flats, swap]);
        m.feed(flats, 0);
    }),
    ("Three colour versions", "swap", "Three palettes, one switch", "variants team colours costume palette swap redesign", |m| {
        let switch = m.node(Kind::Switch, [1, 1], &[]);
        for row in 0..3 {
            let swap = m.node(Kind::Recolour, [0, row], &[SWAP]);
            m.feed(swap, 0);
            m.wire(swap, switch, 0);
        }
    }),
    ("Night scene", "fxlayer", "Blue shadows, glowing lights", "day for night moonlight dark", |m| {
        let dark = m.correct(adjust::Kind::HueSat, [0, 0], |p| p.hsbc = [0.0, -30.0, -12.0, -10.0]);
        let blue = m.correct(adjust::Kind::Balance, [1, 0], |p| p.balance = [[-10.0, -3.0, 22.0], [-12.0, 0.0, 22.0], [0.0, 0.0, 8.0]]);
        let glow = m.filter(adjust::Kind::Glow, [2, 0], |p| p.glow = [24.0, 70.0, 55.0]);
        let corners = m.filter(adjust::Kind::Vignette, [3, 0], |p| p.vignette = [55.0, 60.0]);
        m.chain(&[dark, blue, glow, corners]);
        m.feed(dark, 0);
    }),
    ("Golden hour", "light", "Warm light with sun beams", "sunset warm sunlight evening", |m| {
        let warm = m.correct(adjust::Kind::SplitTone, [0, 0], |p| {
            p.split = [[90, 60, 130], [255, 180, 80]];
            p.split_amt = [35.0, 65.0];
        });
        let rays = m.filter(adjust::Kind::Rays, [1, 0], |p| {
            p.rays = [50.0, 55.0, 70.0];
            p.rays_from = [85.0, 0.0];
        });
        let glow = m.filter(adjust::Kind::Glow, [2, 0], |p| p.glow = [20.0, 35.0, 65.0]);
        m.chain(&[warm, rays, glow]);
        m.feed(warm, 0);
    }),
    ("Soft dream", "fog", "A blurred copy over it, as light", "orton haze bloom romantic", |m| {
        let soft = m.filter(adjust::Kind::Blur, [0, 1], |p| p.blur_px = 14.0);
        let over = m.node(Kind::Blend, [1, 0], &[(0, mode("Screen")), (1, 45.0)]);
        let rich = m.correct(adjust::Kind::HueSat, [2, 0], |p| p.hsbc = [0.0, 15.0, -5.0, 0.0]);
        m.wire(soft, over, 1);
        m.wire(over, rich, 0);
        m.feed(over, 0);
        m.feed(soft, 0);
    }),
    ("Comic print", "effect", "Few colours under ink dots", "halftone pop art manga retro print", |m| {
        let few = m.correct(adjust::Kind::Posterize, [0, 0], |p| p.steps = 6);
        let dots = m.filter(adjust::Kind::Halftone, [0, 1], |p| {
            p.halftone = Halftone { cell: 7.0, ink: ToneInk::Mono, ..Halftone::default() };
        });
        let print = m.node(Kind::Blend, [1, 0], &[(0, mode("Multiply")), (1, 35.0)]);
        m.wire(few, print, 0);
        m.wire(dots, print, 1);
        m.feed(few, 0);
        m.feed(dots, 0);
    }),
    ("Old photo", "image", "Brown tones, grain, dark corners", "sepia vintage film antique", |m| {
        let brown = m.correct(adjust::Kind::GradientMap, [0, 0], |p| p.gmap = crate::ui::gradient::two([38, 24, 16], [246, 230, 200]));
        let grain = m.filter(adjust::Kind::Noise, [1, 0], |p| p.noise_amt = 10.0);
        let corners = m.filter(adjust::Kind::Vignette, [2, 0], |p| p.vignette = [60.0, 55.0]);
        m.chain(&[brown, grain, corners]);
        m.feed(brown, 0);
    }),
    ("Old video", "rows", "Colour fringes, noise, washed out", "vhs glitch crt tape retro", |m| {
        let washed = m.correct(adjust::Kind::HueSat, [0, 0], |p| p.hsbc = [0.0, -25.0, 5.0, -15.0]);
        let fringe = m.filter(adjust::Kind::Chromatic, [1, 0], |p| p.fringe = 7.0);
        let noise = m.filter(adjust::Kind::Noise, [2, 0], |p| p.noise_amt = 14.0);
        m.chain(&[washed, fringe, noise]);
        m.feed(washed, 0);
    }),
    ("Painted on paper", "paper", "Brush patches on rough paper", "watercolour painterly canvas texture traditional", |m| {
        let paint = m.filter(adjust::Kind::Smooth, [0, 0], |p| p.smooth_px = 5.0);
        let paper = m.node(Kind::Generate, [0, 1], &[(0, 1.0)]);
        let both = m.node(Kind::Blend, [1, 0], &[(0, mode("Multiply")), (1, 70.0)]);
        m.wire(paint, both, 0);
        m.wire(paper, both, 1);
        m.feed(paint, 0);
    }),
    ("Sticker", "outline", "White edge and a soft shadow", "cut out badge emote die cut", |m| {
        // Room for the edge and the shadow, which stay inside the picture.
        let room = m.node(Kind::Trim, [0, 0], &[(1, 48.0)]);
        let edge = m.node(Kind::Outline, [1, 0], &[(1, packed(WHITE)), (2, 14.0)]);
        let shadow = m.node(Kind::Shadow, [2, 0], &[(1, 6.0), (2, 10.0), (3, 14.0), (4, 45.0)]);
        m.chain(&[room, edge, shadow]);
        m.feed(room, 0);
    }),
    ("Pixel sprite", "pixels", "Small, few colours, dark outline", "pixel art game retro 8 bit 16 bit", |m| {
        let small = m.node(Kind::Resize, [0, 0], &[(0, 25.0), (1, 1.0)]);
        let few = m.node(Kind::Index, [1, 0], &[(0, 16.0)]);
        let clean = m.node(Kind::Tidy, [2, 0], &[]);
        let line = m.node(Kind::Outline, [3, 0], &[(1, packed(INK)), (2, 1.0), (3, 1.0)]);
        m.chain(&[small, few, clean, line]);
        m.feed(small, 0);
    }),
    ("Check a drawing", "eye", "Values, silhouette, mirror view", "values silhouette flip mistakes review", |m| {
        // Three of the ways of Check view: value, silhouette and mirror.
        for (column, look) in [0.0, 4.0, 2.0].into_iter().enumerate() {
            let check = m.node(Kind::Check, [column as i32, 0], &[(0, look)]);
            m.feed(check, 0);
        }
    }),
];

/// The ready-made templates, in the order of the menu.
pub fn ready() -> &'static [Ready] {
    static ALL: LazyLock<Vec<Ready>> = LazyLock::new(|| {
        let made = |&(name, icon, what, also, make): &Row| {
            let mut m = Make::default();
            make(&mut m);
            Ready { icon, what, also, template: m.done(name) }
        };
        ROWS.iter().map(made).collect()
    });
    &ALL
}
