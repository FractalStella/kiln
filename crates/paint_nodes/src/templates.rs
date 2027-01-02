//! The templates that come with Paint: groups of nodes that are ready to use, each with its settings.

use std::sync::LazyLock;

use kiln_nodes::id::Id;
use kiln_nodes::templates::{At, Making, Ready};
use serde_json::{Value, json};

use crate::{PICTURE_DOT, kinds};

/// The steps from one node to the next, across and down. The picture of a tall page fits between two.
const ACROSS: i32 = 260;
const DOWN: i32 = 560;

/// A template being made.
struct Make(Making);

fn picture(node: Id) -> At {
    At { node, dot: PICTURE_DOT.into() }
}

impl Make {
    /// A node in this column and row.
    fn node(&mut self, kind: &str, [column, row]: [i32; 2], settings: &[(&str, Value)]) -> Id {
        self.0.node(kind, [column * ACROSS, row * DOWN], settings)
    }
    /// The picture of each goes into the next one.
    fn chain(&mut self, nodes: &[Id]) {
        nodes.windows(2).for_each(|pair| self.0.join(picture(pair[0]), picture(pair[1])));
    }
    /// The second picture of a Blend.
    fn over(&mut self, upper: Id, blend: Id) {
        self.0.join(picture(upper), At { node: blend, dot: "upper".into() });
    }
    /// The picture that the template is put on goes into this node.
    fn feed(&mut self, node: Id) {
        self.0.feed(picture(node));
    }
}

/// Name, icon, what it does, other words for the search, and how it is made.
type Row = (&'static str, &'static str, &'static str, &'static str, fn(&mut Make));

const ROWS: &[Row] = &[
    ("Quick recolour", "Bucket", "Flat colours, then swap each one", "palette swap flat colours redesign fill line art", |m| {
        let flats = m.node("flat_colours", [0, 0], &[]);
        let swap = m.node("palette_swap", [1, 0], &[]);
        m.chain(&[flats, swap]);
        m.feed(flats);
    }),
    ("Three colour versions", "Swap", "Three palettes, one switch", "variants team colours costume palette swap redesign", |m| {
        let switch = m.node("switch", [1, 1], &[]);
        for row in 0..3 {
            let swap = m.node("palette_swap", [0, row], &[]);
            m.feed(swap);
            m.chain(&[swap, switch]);
        }
    }),
    ("Night scene", "EffectLayer", "Blue shadows, glowing lights", "day for night moonlight dark", |m| {
        let dark = m.node("hue", [0, 0], &[("vivid", json!(-30)), ("bright", json!(-12)), ("contrast", json!(-10))]);
        let tints = [("shadows", json!([-10, -3, 22])), ("middle", json!([-12, 0, 22])), ("highlights", json!([0, 0, 8]))];
        let blue = m.node("balance", [1, 0], &tints);
        let glow = m.node("glow", [2, 0], &[("radius", json!(24)), ("amount", json!(70)), ("threshold", json!(55))]);
        let corners = m.node("vignette", [3, 0], &[("amount", json!(55)), ("reach", json!(60))]);
        m.chain(&[dark, blue, glow, corners]);
        m.feed(dark);
    }),
    ("Golden hour", "Light", "Warm light with sun beams", "sunset warm sunlight evening", |m| {
        let tones = [
            ("shadows", json!("#5a3c82")),
            ("shadow_strength", json!(35)),
            ("highlights", json!("#ffb450")),
            ("highlight_strength", json!(65)),
        ];
        let warm = m.node("split_tone", [0, 0], &tones);
        let beams =
            [("length", json!(50)), ("amount", json!(55)), ("threshold", json!(70)), ("from_left", json!(85)), ("from_top", json!(0))];
        let rays = m.node("light_rays", [1, 0], &beams);
        let glow = m.node("glow", [2, 0], &[("radius", json!(20)), ("amount", json!(35)), ("threshold", json!(65))]);
        m.chain(&[warm, rays, glow]);
        m.feed(warm);
    }),
    ("Soft dream", "Fog", "A blurred copy over it, as light", "orton haze bloom romantic", |m| {
        let soft = m.node("blur", [0, 1], &[("radius", json!(14))]);
        let over = m.node("blend", [1, 0], &[("mode", json!("screen")), ("strength", json!(45))]);
        let rich = m.node("hue", [2, 0], &[("vivid", json!(15)), ("bright", json!(-5))]);
        m.over(soft, over);
        m.chain(&[over, rich]);
        m.feed(over);
        m.feed(soft);
    }),
    ("Comic print", "Effect", "Few colours under ink dots", "halftone pop art manga retro print", |m| {
        let few = m.node("posterize", [0, 0], &[("steps", json!(6))]);
        let dots = m.node("halftone", [0, 1], &[("cell", json!(7)), ("ink", json!("black"))]);
        let print = m.node("blend", [1, 0], &[("mode", json!("multiply")), ("strength", json!(35))]);
        m.chain(&[few, print]);
        m.over(dots, print);
        m.feed(few);
        m.feed(dots);
    }),
    ("Old photo", "Image", "Brown tones, grain, dark corners", "sepia vintage film antique", |m| {
        let stops = json!([{ "at": 0, "colour": "#261810" }, { "at": 1, "colour": "#f6e6c8" }]);
        let brown = m.node("gradient_map", [0, 0], &[("stops", stops)]);
        let grain = m.node("noise", [1, 0], &[("amount", json!(10))]);
        let corners = m.node("vignette", [2, 0], &[("amount", json!(60)), ("reach", json!(55))]);
        m.chain(&[brown, grain, corners]);
        m.feed(brown);
    }),
    ("Old video", "Rows", "Colour fringes, noise, washed out", "vhs glitch crt tape retro", |m| {
        let washed = m.node("hue", [0, 0], &[("vivid", json!(-25)), ("bright", json!(5)), ("contrast", json!(-15))]);
        let fringe = m.node("colour_fringe", [1, 0], &[("amount", json!(7))]);
        let noise = m.node("noise", [2, 0], &[("amount", json!(14))]);
        m.chain(&[washed, fringe, noise]);
        m.feed(washed);
    }),
    ("Painted on paper", "Paper", "Brush patches on rough paper", "watercolour painterly canvas texture traditional", |m| {
        let paint = m.node("oil_paint", [0, 0], &[("patch", json!(5))]);
        let paper = m.node("paper", [1, 0], &[("mode", json!("multiply")), ("strength", json!(70))]);
        m.chain(&[paint, paper]);
        m.feed(paint);
    }),
    ("Sticker", "Outline", "White edge and a soft shadow", "cut out badge emote die cut", |m| {
        // Room for the edge and the shadow, which stay inside the picture.
        let room = m.node("trim", [0, 0], &[("space", json!(48))]);
        let edge = m.node("outline", [1, 0], &[("colour", json!("#ffffff")), ("width", json!(14))]);
        let soft = [("x", json!(6)), ("y", json!(10)), ("blur", json!(14)), ("strength", json!(45))];
        let shadow = m.node("shadow", [2, 0], &soft);
        m.chain(&[room, edge, shadow]);
        m.feed(room);
    }),
    ("Pixel sprite", "Pixels", "Small, few colours, dark outline", "pixel art game retro 8 bit 16 bit", |m| {
        let small = m.node("resize", [0, 0], &[("size", json!(25)), ("sharp", json!(true))]);
        let few = m.node("index", [1, 0], &[("count", json!(16))]);
        let clean = m.node("clean_pixels", [2, 0], &[]);
        let line = m.node("outline", [3, 0], &[("colour", json!("#18141c")), ("width", json!(1)), ("sharp", json!(true))]);
        m.chain(&[small, few, clean, line]);
        m.feed(small);
    }),
    ("Check a drawing", "Eye", "Values, silhouette, mirror view", "values silhouette flip mistakes review", |m| {
        for (column, look) in (0..).zip(["view_values", "view_silhouette", "view_mirror"]) {
            let check = m.node(look, [column, 0], &[]);
            m.feed(check);
        }
    }),
];

/// All of them, in the order of the menu.
pub(crate) fn ready() -> &'static [Ready] {
    static ALL: LazyLock<Vec<Ready>> = LazyLock::new(|| {
        let made = |&(name, icon, what, also, make): &Row| {
            let mut making = Make(Making::new(kinds()));
            make(&mut making);
            Some(Ready { template: making.0.done(name)?, icon, what, also })
        };
        ROWS.iter().filter_map(made).collect()
    });
    &ALL
}
