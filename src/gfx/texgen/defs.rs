#[derive(Clone, Copy)]
pub struct ColorDef {
    pub key: &'static str,
    pub label: &'static str,
    pub def: &'static str,
}
#[derive(Clone, Copy)]
pub struct ParamDef {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub def: f32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Noise,
    Foliage,
    Surfaces,
    Patterns,
    Motifs,
}
pub struct Def {
    pub id: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub colors: &'static [ColorDef],
    pub params: &'static [ParamDef],
    pub alpha: bool,
    pub overlay: bool,
}

macro_rules! col {
    ($k:expr, $l:expr, $d:expr) => {
        ColorDef { key: $k, label: $l, def: $d }
    };
}
macro_rules! par {
    ($k:expr, $l:expr, $min:expr, $max:expr, $step:expr, $d:expr) => {
        ParamDef { key: $k, label: $l, min: $min as f32, max: $max as f32, step: $step as f32, def: $d as f32 }
    };
}
macro_rules! def { ($id:expr, $name:expr, $g:expr, [$($c:expr),*], [$($p:expr),*]) => { Def { id: $id, name: $name, group: $g, colors: &[$($c),*], params: &[$($p),*], alpha: false, overlay: false } }; }
macro_rules! defa { ($id:expr, $name:expr, $g:expr, [$($c:expr),*], [$($p:expr),*]) => { Def { id: $id, name: $name, group: $g, colors: &[$($c),*], params: &[$($p),*], alpha: true, overlay: false } }; }
macro_rules! defo { ($id:expr, $name:expr, $g:expr, [$($c:expr),*], [$($p:expr),*]) => { Def { id: $id, name: $name, group: $g, colors: &[$($c),*], params: &[$($p),*], alpha: false, overlay: true } }; }
use Group::*;

pub static GENS: &[Def] = &[
    def!(
        "n_clouds",
        "Clouds / fbm",
        Noise,
        [col!("a", "Dark", "#2b2f3a"), col!("b", "Mid", "#6b7a8f"), col!("c", "Light", "#d8e2ee")],
        [
            par!("scale", "Scale", 1, 16, 1, 4),
            par!("oct", "Octaves", 1, 7, 1, 5),
            par!("gain", "Roughness", 0.25, 0.85, 0.01, 0.5),
            par!("contrast", "Contrast", 0.4, 4, 0.05, 1.4),
            par!("bias", "Bias", -0.4, 0.4, 0.01, 0),
            par!("bands", "Color bands (0=smooth)", 0, 10, 1, 0)
        ]
    ),
    def!(
        "n_marble",
        "Marble",
        Noise,
        [col!("a", "Stone", "#e4e0d6"), col!("b", "Vein", "#4a4a58")],
        [
            par!("scale", "Warp scale", 1, 12, 1, 3),
            par!("veins", "Veins", 1, 12, 1, 3),
            par!("warp", "Warp", 0, 4, 0.05, 1.6),
            par!("sharp", "Vein sharpness", 1, 12, 0.1, 4),
            par!("oct", "Octaves", 1, 6, 1, 4),
            par!("cloud", "Cloudiness", 0, 1, 0.05, 0.25)
        ]
    ),
    def!(
        "n_cells",
        "Cells / voronoi",
        Noise,
        [col!("a", "Cell", "#7a9c4a"), col!("b", "Edge", "#1f2a14")],
        [
            par!("cells", "Cells", 2, 24, 1, 7),
            par!("edge", "Edge width", 0, 0.5, 0.01, 0.1),
            par!("vary", "Color variation", 0, 1, 0.05, 0.6),
            par!("grad", "Cell shading", 0, 1, 0.05, 0.5),
            par!("style", "Style 0 cells | 1 cracks | 2 facets", 0, 2, 1, 0),
            par!("rough", "Edge roughness", 0, 1, 0.05, 0.2)
        ]
    ),
    def!(
        "n_lava",
        "Lava / magma",
        Noise,
        [col!("a", "Crust", "#1c0e0a"), col!("b", "Hot", "#e8460f"), col!("c", "Glow", "#ffe27a")],
        [
            par!("scale", "Scale", 1, 12, 1, 4),
            par!("warp", "Warp", 0, 2, 0.05, 0.7),
            par!("oct", "Octaves", 1, 6, 1, 4),
            par!("heat", "Heat", 0.2, 3, 0.05, 1.3),
            par!("crust", "Crust amount", 0, 1, 0.02, 0.45)
        ]
    ),
    def!(
        "n_wood",
        "Wood grain",
        Noise,
        [col!("a", "Light", "#b98a52"), col!("b", "Dark", "#6b4423")],
        [
            par!("rings", "Rings", 1, 20, 1, 6),
            par!("wobble", "Wobble", 0, 2, 0.05, 0.5),
            par!("grain", "Fine grain", 0, 1, 0.05, 0.45),
            par!("sharp", "Ring contrast", 0.3, 4, 0.05, 1.2),
            par!("knots", "Knots", 0, 1, 0.05, 0.3)
        ]
    ),
    def!(
        "n_camo",
        "Camouflage",
        Noise,
        [col!("a", "Base", "#4b5a34"), col!("b", "Blotch 1", "#2f3a22"), col!("c", "Blotch 2", "#8a7a4a")],
        [
            par!("scale", "Scale", 1, 10, 1, 3),
            par!("t1", "Blotch 1 amount", 0.1, 0.9, 0.01, 0.5),
            par!("t2", "Blotch 2 amount", 0.1, 0.9, 0.01, 0.62),
            par!("oct", "Detail", 1, 6, 1, 3),
            par!("soft", "Edge softness", 0, 0.2, 0.005, 0)
        ]
    ),
    def!(
        "n_static",
        "Static / grain",
        Noise,
        [col!("a", "Base", "#808080"), col!("b", "Tint", "#a0c0ff")],
        [
            par!("amount", "Amount", 0, 1, 0.02, 0.6),
            par!("size", "Grain size", 1, 6, 1, 1),
            par!("mono", "Mono (1) / color (0)", 0, 1, 1, 1),
            par!("tint", "Tint mix", 0, 1, 0.05, 0.2),
            par!("bands", "Scanlines", 0, 1, 0.05, 0)
        ]
    ),
    def!(
        "n_plasma",
        "Plasma / swirl",
        Noise,
        [col!("a", "A", "#1b0b3a"), col!("b", "B", "#d6338a"), col!("c", "C", "#ffd35a")],
        [
            par!("freq", "Frequency", 1, 8, 1, 3),
            par!("warp", "Warp", 0, 3, 0.05, 1.2),
            par!("scale", "Warp scale", 1, 8, 1, 2),
            par!("phase", "Phase", 0, 6.28, 0.05, 0),
            par!("bands", "Color bands (0=smooth)", 0, 12, 1, 0)
        ]
    ),
    def!(
        "n_contour",
        "Terrain contours",
        Noise,
        [col!("a", "Low", "#2f5d62"), col!("b", "High", "#dfd6a0"), col!("c", "Line", "#1a2a2c")],
        [
            par!("scale", "Scale", 1, 10, 1, 3),
            par!("oct", "Octaves", 1, 6, 1, 4),
            par!("bands", "Levels", 2, 24, 1, 10),
            par!("line", "Line width", 0, 0.5, 0.01, 0.12),
            par!("flat", "Flat color (0/1)", 0, 1, 1, 0)
        ]
    ),
    def!(
        "n_rock",
        "Cracked rock",
        Noise,
        [col!("a", "Rock", "#7d786f"), col!("b", "Dark", "#2d2a26"), col!("c", "Crack", "#0e0d0b")],
        [
            par!("cells", "Crack cells", 2, 16, 1, 5),
            par!("crack", "Crack width", 0, 0.4, 0.01, 0.08),
            par!("rough", "Roughness", 0, 1, 0.05, 0.55),
            par!("oct", "Surface detail", 1, 6, 1, 5),
            par!("vary", "Slab variation", 0, 1, 0.05, 0.5)
        ]
    ),
    def!(
        "n_dirt",
        "Dirt / speckle",
        Noise,
        [col!("a", "Soil", "#5a4630"), col!("b", "Dark", "#2e2418"), col!("c", "Speckle", "#a59878")],
        [
            par!("scale", "Patch scale", 1, 12, 1, 4),
            par!("speck", "Speckle", 0, 0.6, 0.01, 0.12),
            par!("size", "Speckle size", 1, 3, 1, 1),
            par!("contrast", "Contrast", 0.4, 3, 0.05, 1.2),
            par!("oct", "Octaves", 1, 6, 1, 5)
        ]
    ),
    def!(
        "n_psx",
        "PSX dithered",
        Noise,
        [col!("a", "Dark", "#2a2a36"), col!("b", "Light", "#9aa0b8")],
        [
            par!("scale", "Scale", 1, 12, 1, 4),
            par!("oct", "Octaves", 1, 6, 1, 3),
            par!("bias", "Threshold", -0.4, 0.4, 0.01, 0),
            par!("dither", "Dither strength", 0, 1, 0.05, 0.8),
            par!("pat", "Pattern 0 bayer | 1 noise", 0, 1, 1, 0)
        ]
    ),
    defa!(
        "f_grass",
        "Grass tuft",
        Foliage,
        [col!("a", "Base", "#2f5d1e"), col!("b", "Tip", "#9bd04a")],
        [
            par!("blades", "Blades", 3, 70, 1, 22),
            par!("width", "Blade width", 1, 6, 0.5, 2),
            par!("lean", "Lean", 0, 1, 0.02, 0.35),
            par!("hvar", "Height variation", 0, 1, 0.02, 0.5),
            par!("bright", "Color variation", 0, 1, 0.05, 0.4)
        ]
    ),
    defa!(
        "f_leaves",
        "Leaf cluster (bush / canopy)",
        Foliage,
        [col!("a", "Dark leaf", "#2a5a22"), col!("b", "Light leaf", "#74b43c")],
        [
            par!("count", "Leaves", 20, 400, 5, 150),
            par!("size", "Leaf size", 2, 14, 0.5, 6),
            par!("elong", "Leaf shape (round > long)", 0.25, 1, 0.01, 0.55),
            par!("vary", "Color variation", 0, 1, 0.05, 0.6),
            par!("vein", "Leaf vein", 0, 1, 1, 1)
        ]
    ),
    defa!(
        "f_fern",
        "Fern",
        Foliage,
        [col!("a", "Stem / dark", "#2d5a20"), col!("b", "Leaflets", "#7cc24a")],
        [
            par!("pairs", "Leaflet pairs", 4, 22, 1, 12),
            par!("curve", "Curve", -1, 1, 0.05, 0.4),
            par!("leaflet", "Leaflet length", 2, 16, 0.5, 8),
            par!("spread", "Spread angle", 0.3, 1.4, 0.05, 0.95),
            par!("stem", "Stem width", 1, 4, 0.5, 1.5)
        ]
    ),
    defa!(
        "f_flowers",
        "Flowers",
        Foliage,
        [col!("a", "Stem", "#3a6e26"), col!("b", "Petals", "#f2c230"), col!("c", "Center", "#7a3b12")],
        [
            par!("count", "Flowers", 1, 8, 1, 3),
            par!("petals", "Petals", 4, 9, 1, 6),
            par!("size", "Head size", 3, 14, 0.5, 7),
            par!("stem", "Stem width", 1, 3, 0.5, 1.5),
            par!("leaves", "Leaves", 0, 1, 1, 1)
        ]
    ),
    defa!(
        "f_vine",
        "Hanging vines / ivy",
        Foliage,
        [col!("a", "Vine", "#2e4a1f"), col!("b", "Leaf", "#5fa03a")],
        [
            par!("strands", "Strands", 1, 9, 1, 4),
            par!("leaves", "Leaves / strand", 3, 24, 1, 11),
            par!("size", "Leaf size", 2, 10, 0.5, 4.5),
            par!("wiggle", "Wiggle", 0, 1, 0.02, 0.4),
            par!("len", "Length", 0.3, 1, 0.02, 0.85)
        ]
    ),
    def!(
        "f_bark",
        "Bark",
        Foliage,
        [col!("a", "Dark", "#2e2118"), col!("b", "Mid", "#5a4230"), col!("c", "Light", "#8a6c4e")],
        [
            par!("ridges", "Ridges", 3, 24, 1, 10),
            par!("contrast", "Contrast", 0.5, 3, 0.05, 1.5),
            par!("rough", "Roughness", 0, 1, 0.05, 0.5),
            par!("moss", "Moss", 0, 1, 0.05, 0)
        ]
    ),
    def!(
        "brick",
        "Brick wall",
        Surfaces,
        [col!("a", "Brick", "#9a4a32"), col!("b", "Mortar", "#5a554c")],
        [
            par!("rows", "Rows", 2, 16, 2, 8),
            par!("cols", "Per row", 1, 8, 1, 4),
            par!("mortar", "Mortar", 1, 4, 1, 1),
            par!("vary", "Variation", 0, 1, 0.05, 0.4),
            par!("grain", "Grain", 0, 1, 0.05, 0.5)
        ]
    ),
    def!(
        "stone",
        "Stone blocks",
        Surfaces,
        [col!("a", "Stone", "#8b8b82"), col!("b", "Mortar", "#3a3833")],
        [par!("rows", "Rows", 2, 10, 1, 5), par!("mortar", "Mortar", 1, 4, 1, 2), par!("vary", "Variation", 0, 1, 0.05, 0.5)]
    ),
    def!(
        "cobble",
        "Cobblestone",
        Surfaces,
        [col!("a", "Stone", "#85796a"), col!("b", "Gaps", "#26221d")],
        [par!("cells", "Cells", 3, 12, 1, 6), par!("gap", "Gap", 0, 0.4, 0.02, 0.12), par!("vary", "Variation", 0, 1, 0.05, 0.6)]
    ),
    def!(
        "planks",
        "Wood planks",
        Surfaces,
        [col!("a", "Light", "#a8793f"), col!("b", "Dark", "#5c3a1c")],
        [
            par!("n", "Planks", 2, 8, 1, 4),
            par!("vert", "Vertical", 0, 1, 1, 1),
            par!("gap", "Gap", 1, 3, 1, 1),
            par!("grain", "Grain", 0.2, 1, 0.05, 0.7)
        ]
    ),
    def!(
        "concrete",
        "Concrete",
        Surfaces,
        [col!("a", "Light", "#9a9a94"), col!("b", "Dark", "#66665f")],
        [par!("scale", "Scale", 2, 32, 1, 8), par!("speck", "Specks", 0, 0.3, 0.01, 0.06), par!("stain", "Stains", 0, 1, 0.05, 0.4)]
    ),
    def!(
        "dirt",
        "Dirt / ground",
        Surfaces,
        [col!("a", "Soil", "#6b4c30"), col!("b", "Dark", "#3b2a1a")],
        [par!("scale", "Scale", 2, 24, 1, 6), par!("pebbles", "Pebbles", 0, 0.1, 0.005, 0.03)]
    ),
    def!(
        "grating",
        "Metal grating",
        Surfaces,
        [col!("a", "Metal", "#7d8186"), col!("b", "Void", "#0c0d0f")],
        [par!("cells", "Holes", 2, 16, 1, 6), par!("bar", "Bar", 1, 6, 1, 2)]
    ),
    def!(
        "plate",
        "Riveted plate",
        Surfaces,
        [col!("a", "Metal", "#6f757a"), col!("b", "Edge", "#2b2e31")],
        [par!("rivets", "Rivets/side", 1, 8, 1, 3), par!("r", "Rivet size", 1, 4, 0.5, 2), par!("brush", "Brushed", 0, 1, 0.05, 0.5)]
    ),
    def!("checker", "Checker", Surfaces, [col!("a", "A", "#d9d4c2"), col!("b", "B", "#3a3630")], [par!("cells", "Cells", 2, 32, 2, 8)]),
    def!(
        "tiles",
        "Floor tiles",
        Surfaces,
        [col!("a", "Tile", "#8d9aa0"), col!("b", "Grout", "#33393c")],
        [par!("cells", "Tiles", 2, 16, 1, 4), par!("grout", "Grout", 1, 3, 1, 1), par!("vary", "Variation", 0, 1, 0.05, 0.35)]
    ),
    defo!(
        "moss",
        "Moss / grunge (overlay)",
        Surfaces,
        [col!("a", "Moss", "#4d6b2a"), col!("b", "Dark", "#20301a")],
        [par!("scale", "Scale", 2, 16, 1, 6), par!("amount", "Amount", 0, 1, 0.02, 0.45), par!("soft", "Softness", 0.01, 0.5, 0.01, 0.15)]
    ),
    defo!(
        "rust",
        "Rust (overlay)",
        Surfaces,
        [col!("a", "Rust", "#a8501f"), col!("b", "Dark", "#4a2210")],
        [par!("scale", "Scale", 2, 16, 1, 5), par!("amount", "Amount", 0, 1, 0.02, 0.5), par!("speck", "Specks", 0, 0.3, 0.01, 0.08)]
    ),
    def!(
        "caustic",
        "Water caustics",
        Surfaces,
        [col!("a", "Deep", "#1b4f86"), col!("b", "Light", "#9be8ff")],
        [par!("cells", "Cells", 3, 12, 1, 6), par!("sharp", "Sharpness", 0.05, 0.4, 0.01, 0.16)]
    ),
    def!(
        "lava",
        "Lava cells",
        Surfaces,
        [col!("a", "Crust", "#2a1410"), col!("b", "Glow", "#ffb020")],
        [par!("cells", "Cells", 3, 12, 1, 5), par!("crack", "Crack width", 0.05, 0.5, 0.01, 0.2)]
    ),
    def!(
        "scifi",
        "Sci-fi panels",
        Surfaces,
        [col!("a", "Panel", "#505a64"), col!("b", "Light", "#3ae0ff")],
        [par!("cols", "Columns", 1, 8, 1, 3), par!("rows", "Rows", 1, 8, 1, 3), par!("lights", "Lights", 0, 1, 0.05, 0.35)]
    ),
];

pub static STAMPS: &[(&str, &[&str])] = &[
    ("Star", &["....#....", "....#....", "...###...", "#########", ".#######.", "..#####..", "..##.##..", ".##...##.", ".#.....#."]),
    ("Heart", &[".##...##.", "####.####", "#########", "#########", ".#######.", "..#####..", "...###...", "....#...."]),
    ("Cross", &["..###..", "..###..", "#######", "#######", "#######", "..###..", "..###.."]),
    ("Diamond", &["....#....", "...###...", "..#####..", ".#######.", "#########", ".#######.", "..#####..", "...###...", "....#...."]),
    ("Leaf", &["......##.", "....####.", "...#####.", "..######.", ".#####.#.", ".####.#..", ".###.#...", ".#..#....", "#........"]),
    ("Skull", &["..#####..", ".#######.", "##.###.##", "##.###.##", ".#######.", "..#####..", "..#.#.#..", "..#.#.#.."]),
    ("Gear", &["...###...", ".#.###.#.", "#########", ".###.###.", "###...###", ".###.###.", "#########", ".#.###.#.", "...###..."]),
    ("Arrow", &["....#....", "...###...", "..#####..", ".#######.", "...###...", "...###...", "...###...", "...###...", "...###..."]),
    ("Rune", &["...#...", "...##..", "...#.#.", "...#..#", "...#.#.", "...##..", "...#...", "...#...", "...#..."]),
    ("Dot", &[".###.", "#####", "#####", "#####", ".###."]),
    ("Triangle", &["....#....", "...###...", "...###...", "..#####..", "..#####..", ".#######.", "#########"]),
    ("Flower", &["..#...#..", ".###.###.", "..#####..", "#.##2##.#", "###222###", "#.##2##.#", "..#####..", ".###.###.", "..#...#.."]),
];
pub fn stamp_cell(s: usize, x: usize, y: usize) -> u8 {
    STAMPS[s].1.get(y).and_then(|r| r.as_bytes().get(x)).map_or(0, |c| match c {
        b'#' => 1,
        b'2' => 2,
        _ => 0,
    })
}
pub fn stamp_dims(s: usize) -> (usize, usize) {
    let r = STAMPS[s].1;
    (r.iter().map(|x| x.len()).max().unwrap_or(0), r.len())
}
pub fn stamp_wgsl() -> String {
    let mut rows = vec![];
    let mut dims = vec![];
    for s in 0..STAMPS.len() {
        let (w, h) = stamp_dims(s);
        dims.push(format!("vec2<u32>({w}u,{h}u)"));
        for y in 0..9 {
            let mut m = 0u32;
            for x in 0..9 {
                m |= (stamp_cell(s, x, y) as u32) << (x * 2);
            }
            rows.push(format!("{m}u"));
        }
    }
    format!(
        "const NSTAMP: i32 = {};\nconst STAMP_WH = array<vec2<u32>, {}>({});\nconst STAMP_ROWS = array<u32, {}>({});\n",
        STAMPS.len(),
        STAMPS.len(),
        dims.join(","),
        rows.len(),
        rows.join(",")
    )
}
fn bits(rows: &[&str]) -> (usize, String) {
    let m: Vec<String> =
        rows.iter().map(|r| format!("{}u", r.bytes().enumerate().fold(0u32, |a, (i, c)| a | (((c == b'1') as u32) << i)))).collect();
    (rows.len(), m.join(","))
}
pub fn bitmaps_wgsl() -> String {
    let (n1, a) = bits(&["111111", "000001", "011101", "010001", "010111", "000000"]);
    let (n2, b) = bits(&["11111111", "10000001", "10111101", "10100101", "10101101", "10100001", "10111111", "10000000"]);
    format!("const MEANDER = array<u32, {n1}>({a});\nconst MAZE = array<u32, {n2}>({b});\n")
}

pub static PATTERNS: &[Def] = &[
    def!(
        "stripes",
        "Stripes",
        Patterns,
        [col!("a", "Color A", "#e8dec4"), col!("b", "Color B", "#2b3a55")],
        [
            par!("n", "Repeats", 1, 24, 1, 6),
            par!("dir", "Direction (0-7)", 0, 7, 1, 2),
            par!("duty", "Stripe width", 0.05, 0.95, 0.01, 0.5)
        ]
    ),
    def!(
        "checker",
        "Checker",
        Patterns,
        [col!("a", "Color A", "#e8dec4"), col!("b", "Color B", "#3a2f26")],
        [par!("n", "Squares", 2, 64, 2, 8)]
    ),
    def!(
        "plaid",
        "Plaid / tartan",
        Patterns,
        [col!("a", "Base", "#1f3a2e"), col!("b", "Band", "#a02a2a"), col!("c", "Accent", "#e8dec4"), col!("d", "Thin line", "#d9b34a")],
        [par!("n", "Repeats", 1, 8, 1, 3), par!("thin", "Thin line", 0.02, 0.12, 0.01, 0.06)]
    ),
    def!(
        "houndstooth",
        "Houndstooth",
        Patterns,
        [col!("a", "Light", "#e8dec4"), col!("b", "Dark", "#22201e")],
        [par!("n", "Repeats", 1, 16, 1, 4)]
    ),
    def!(
        "chevron",
        "Chevron / zigzag",
        Patterns,
        [col!("a", "Color A", "#c7a45a"), col!("b", "Color B", "#2d2a3e")],
        [
            par!("n", "Rows", 1, 16, 1, 5),
            par!("zig", "Zigs", 1, 16, 1, 3),
            par!("amp", "Depth", 0, 4, 0.05, 0.6),
            par!("duty", "Band width", 0.1, 0.9, 0.01, 0.5)
        ]
    ),
    def!(
        "herringbone",
        "Herringbone",
        Patterns,
        [col!("a", "Brick", "#9a6a3a"), col!("b", "Brick 2", "#b98650"), col!("c", "Mortar", "#3a2c20")],
        [
            par!("n", "Rows", 2, 24, 2, 8),
            par!("zig", "Zigs", 1, 12, 1, 2),
            par!("len", "Bricks per zig", 2, 8, 1, 3),
            par!("mortar", "Mortar", 0.03, 0.3, 0.01, 0.12),
            par!("amp", "Depth", 0.5, 5, 0.1, 1.2)
        ]
    ),
    def!(
        "basket",
        "Basket weave",
        Patterns,
        [col!("a", "Thread A", "#b98650"), col!("b", "Thread B", "#8a5e34"), col!("c", "Gap", "#2a1f16")],
        [par!("n", "Blocks", 2, 16, 2, 4), par!("t", "Threads / block", 2, 6, 1, 3), par!("gap", "Gap", 0.05, 0.4, 0.01, 0.15)]
    ),
    def!(
        "argyle",
        "Diamonds / argyle",
        Patterns,
        [
            col!("a", "Background", "#2a2f4a"),
            col!("b", "Diamond", "#7a2a3a"),
            col!("c", "Diamond 2", "#c7a45a"),
            col!("d", "Line", "#e8dec4")
        ],
        [
            par!("n", "Repeats", 1, 12, 1, 4),
            par!("r", "Diamond size", 0.2, 1, 0.01, 0.8),
            par!("alt", "Alternate colors (even n)", 0, 1, 1, 1),
            par!("line", "Line width", 0, 0.12, 0.005, 0.03)
        ]
    ),
    def!(
        "hex",
        "Hex grid",
        Patterns,
        [col!("a", "Fill", "#2b3a55"), col!("b", "Edge", "#e8dec4"), col!("c", "Fill 2", "#3f5278")],
        [
            par!("n", "Columns", 2, 20, 2, 6),
            par!("edge", "Edge width", 0.02, 0.3, 0.005, 0.12),
            par!("vary", "Fill variation", 0, 1, 0.05, 0.3)
        ]
    ),
    def!(
        "scales",
        "Fish scales",
        Patterns,
        [col!("a", "Scale", "#2f7a8a"), col!("b", "Outline", "#0d2a33"), col!("c", "Highlight", "#7ac4d0")],
        [
            par!("n", "Columns", 2, 20, 2, 6),
            par!("rows", "Rows (even)", 4, 40, 2, 12),
            par!("outline", "Outline", 0.03, 0.3, 0.005, 0.1),
            par!("flip", "Flip direction", 0, 1, 1, 0),
            par!("vary", "Color variation", 0, 1, 0.05, 0.4)
        ]
    ),
    def!(
        "waves",
        "Waves",
        Patterns,
        [col!("a", "Color A", "#1f5a7a"), col!("b", "Color B", "#7ac4d0")],
        [
            par!("n", "Stripes", 1, 16, 1, 6),
            par!("freq", "Wave count", 1, 8, 1, 3),
            par!("amp", "Amplitude", 0, 2, 0.02, 0.6),
            par!("duty", "Width", 0.1, 0.9, 0.01, 0.5)
        ]
    ),
    def!(
        "polka",
        "Polka dots",
        Patterns,
        [col!("a", "Background", "#e8dec4"), col!("b", "Dot", "#a02a2a"), col!("c", "Dot 2", "#2a3a6a")],
        [
            par!("n", "Columns", 2, 16, 1, 6),
            par!("r", "Dot size", 0.1, 0.5, 0.01, 0.3),
            par!("jitter", "Jitter", 0, 0.5, 0.01, 0),
            par!("off", "Offset rows (even n)", 0, 1, 1, 1),
            par!("vary", "Dot 2 chance", 0, 1, 0.05, 0.3)
        ]
    ),
    def!(
        "triangles",
        "Triangles",
        Patterns,
        [
            col!("a", "Color A", "#2a3a55"),
            col!("b", "Color B", "#c7a45a"),
            col!("c", "Color C", "#7a2a3a"),
            col!("d", "Color D", "#e8dec4")
        ],
        [par!("n", "Cells", 2, 24, 2, 6)]
    ),
    def!(
        "meander",
        "Greek key",
        Patterns,
        [col!("a", "Background", "#e8dec4"), col!("b", "Line", "#1f3a5a")],
        [par!("n", "Repeats", 1, 8, 1, 3), par!("style", "Style 0 key | 1 maze", 0, 1, 1, 0)]
    ),
    def!(
        "bricks",
        "Brick offsets",
        Patterns,
        [col!("a", "Brick", "#9a4a32"), col!("b", "Brick 2", "#b8623f"), col!("c", "Mortar", "#5a554c")],
        [
            par!("n", "Per row", 1, 12, 1, 2),
            par!("rows", "Rows (even)", 2, 24, 2, 6),
            par!("mortar", "Mortar", 0.02, 0.3, 0.005, 0.14),
            par!("vary", "Variation", 0, 1, 0.05, 0.5)
        ]
    ),
    def!(
        "circuit",
        "Circuit board",
        Patterns,
        [col!("a", "Board", "#12322a"), col!("b", "Trace", "#c7a45a"), col!("c", "Pad", "#e8dec4")],
        [
            par!("n", "Cells", 4, 24, 1, 8),
            par!("w", "Trace width", 0.03, 0.2, 0.005, 0.1),
            par!("pads", "Pads", 0, 1, 0.05, 0.35),
            par!("seed", "Seed", 1, 999, 1, 7)
        ]
    ),
    def!(
        "truchet",
        "Truchet tiles",
        Patterns,
        [col!("a", "Background", "#e8dec4"), col!("b", "Line", "#1f3a5a")],
        [
            par!("n", "Cells", 2, 24, 1, 6),
            par!("w", "Line width", 0.04, 0.5, 0.005, 0.24),
            par!("fill", "Filled (0/1)", 0, 1, 1, 0),
            par!("seed", "Seed", 1, 999, 1, 3)
        ]
    ),
    def!(
        "dither",
        "Dithered noise",
        Patterns,
        [col!("a", "Dark", "#1c2230"), col!("b", "Mid", "#4a6a8a"), col!("c", "Light", "#c4d4e4")],
        [
            par!("n", "Scale", 1, 8, 1, 3),
            par!("oct", "Octaves", 1, 4, 1, 3),
            par!("dither", "Dither", 0, 1, 0.05, 0.8),
            par!("seed", "Seed", 1, 999, 1, 5)
        ]
    ),
    def!(
        "scatter",
        "Motif scatter",
        Motifs,
        [
            col!("a", "Background", "#2a3a2a"),
            col!("b", "Motif", "#e8dec4"),
            col!("c", "Accent", "#c7a45a"),
            col!("d", "Motif 2", "#8a9a5a")
        ],
        [
            par!("n", "Cells", 2, 16, 1, 5),
            par!("size", "Motif size (cells)", 0.3, 3, 0.05, 0.9),
            par!("density", "Density", 0.1, 1, 0.05, 0.8),
            par!("jitter", "Jitter", 0, 0.5, 0.01, 0.3),
            par!("rot", "Rotation 0 none | 1 90deg | 2 free", 0, 2, 1, 1),
            par!("stamp", "Motif (0 = mix)", 0, 12, 1, 1),
            par!("seed", "Seed", 1, 999, 1, 4)
        ]
    ),
    def!(
        "stars",
        "Stars scatter",
        Motifs,
        [col!("a", "Sky", "#14182e"), col!("b", "Star", "#fff3b0"), col!("c", "Accent", "#c7a45a"), col!("d", "Star 2", "#8aa4e0")],
        [
            par!("n", "Cells", 2, 16, 1, 5),
            par!("size", "Star size (cells)", 0.3, 2, 0.05, 0.8),
            par!("density", "Density", 0.1, 1, 0.05, 0.55),
            par!("jitter", "Jitter", 0, 0.5, 0.01, 0.4),
            par!("rot", "Rotation", 0, 2, 1, 0),
            par!("stamp", "Motif", 0, 12, 1, 1),
            par!("seed", "Seed", 1, 999, 1, 9)
        ]
    ),
];

pub struct FilterDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: u32,
    pub colors: &'static [ColorDef],
    pub params: &'static [ParamDef],
}
pub const F_SEAMLESS: u32 = 0;
pub const F_MIRROR: u32 = 1;
pub const F_COLORIZE: u32 = 2;
pub const F_PIXELATE: u32 = 3;
pub const F_BLUR_H: u32 = 4;
pub const F_BLUR_V: u32 = 5;
pub const F_SHARPEN: u32 = 6;
pub const F_HSB: u32 = 7;
pub const F_INVERT: u32 = 8;
pub const F_POSTERIZE: u32 = 9;
pub const F_DITHER: u32 = 10;
pub const F_PSX15: u32 = 11;
pub const F_PALETTE: u32 = 12;
pub const F_NOISE: u32 = 13;
pub const F_LEVELS: u32 = 14;
pub const F_TRANSFORM: u32 = 15;
pub static FILTERS: &[FilterDef] = &[
    FilterDef {
        id: "seamless",
        name: "Make seamless (offset blend)",
        kind: F_SEAMLESS,
        colors: &[],
        params: &[par!("blend", "Blend width", 0.05, 1, 0.01, 0.35)],
    },
    FilterDef { id: "mirror", name: "Make seamless (mirror 2x)", kind: F_MIRROR, colors: &[], params: &[] },
    FilterDef {
        id: "colorize",
        name: "Colorize (palette map)",
        kind: F_COLORIZE,
        colors: &[col!("a", "Shadow", "#1c2230"), col!("b", "Mid", "#4a6a8a"), col!("c", "Light", "#c4d4e4")],
        params: &[par!("levels", "Posterize (0 off)", 0, 8, 1, 0), par!("dither", "Dither", 0, 1, 0.05, 0)],
    },
    FilterDef {
        id: "pixelate",
        name: "Pixelate / dither",
        kind: F_PIXELATE,
        colors: &[],
        params: &[
            par!("block", "Block size", 1, 16, 1, 2),
            par!("levels", "Color levels (0 off)", 0, 16, 1, 6),
            par!("dither", "Dither", 0, 1, 0.05, 0.6),
        ],
    },
    FilterDef { id: "blur", name: "Blur (wrapping)", kind: F_BLUR_H, colors: &[], params: &[par!("radius", "Radius", 1, 16, 1, 3)] },
    FilterDef { id: "sharpen", name: "Sharpen", kind: F_SHARPEN, colors: &[], params: &[par!("amount", "Amount", 0, 2, 0.05, 1)] },
    FilterDef {
        id: "hsb",
        name: "Hue / saturation / brightness",
        kind: F_HSB,
        colors: &[],
        params: &[
            par!("hue", "Hue", -180, 180, 1, 0),
            par!("sat", "Saturation", -100, 100, 1, 0),
            par!("bri", "Brightness", -100, 100, 1, 0),
            par!("con", "Contrast", -100, 100, 1, 0),
        ],
    },
    FilterDef {
        id: "levels",
        name: "Levels",
        kind: F_LEVELS,
        colors: &[],
        params: &[
            par!("black", "Input black", 0, 0.95, 0.01, 0),
            par!("white", "Input white", 0.05, 1, 0.01, 1),
            par!("gamma", "Gamma", 0.2, 4, 0.01, 1),
        ],
    },
    FilterDef { id: "posterize", name: "Posterize", kind: F_POSTERIZE, colors: &[], params: &[par!("levels", "Levels", 2, 16, 1, 4)] },
    FilterDef { id: "dither", name: "Ordered dither", kind: F_DITHER, colors: &[], params: &[par!("levels", "Levels", 2, 16, 1, 4)] },
    FilterDef { id: "psx15", name: "PSX 15-bit color", kind: F_PSX15, colors: &[], params: &[] },
    FilterDef { id: "invert", name: "Invert", kind: F_INVERT, colors: &[], params: &[] },
    FilterDef {
        id: "noise",
        name: "Add noise",
        kind: F_NOISE,
        colors: &[],
        params: &[par!("amount", "Amount", 0, 100, 1, 12), par!("seed", "Seed", 1, 999, 1, 1)],
    },
    FilterDef { id: "palette", name: "Map to palette", kind: F_PALETTE, colors: &[], params: &[par!("pal", "Palette index", 0, 3, 1, 0)] },
    FilterDef {
        id: "transform",
        name: "Flip / rotate / offset",
        kind: F_TRANSFORM,
        colors: &[],
        params: &[
            par!("mode", "0 flip H | 1 flip V | 2 rot 90 | 3 offset", 0, 3, 1, 3),
            par!("dx", "Offset X", 0, 1, 0.01, 0.5),
            par!("dy", "Offset Y", 0, 1, 0.01, 0.5),
        ],
    },
];

pub static PALETTES: &[(&str, &[&str])] = &[
    (
        "PS1 16",
        &[
            "#000000", "#1c1c1c", "#3b3b3b", "#5e5e5e", "#8a8a8a", "#c4c4c4", "#ffffff", "#5a2d12", "#8c4a1e", "#c47a3a", "#e8b86a",
            "#2e4a1e", "#5a8a2e", "#2a3a6a", "#4a6ac4", "#c42e2e",
        ],
    ),
    (
        "DB32",
        &[
            "#000000", "#222034", "#45283c", "#663931", "#8f563b", "#df7126", "#d9a066", "#eec39a", "#fbf236", "#99e550", "#6abe30",
            "#37946e", "#4b692f", "#524b24", "#323c39", "#3f3f74", "#306082", "#5b6ee1", "#639bff", "#5fcde4", "#cbdbfc", "#ffffff",
            "#9badb7", "#847e87", "#696a6a", "#595652", "#76428a", "#ac3232", "#d95763", "#d77bba", "#8f974a", "#8a6f30",
        ],
    ),
    (
        "Grayscale",
        &[
            "#000000", "#111111", "#222222", "#333333", "#444444", "#555555", "#666666", "#777777", "#888888", "#999999", "#aaaaaa",
            "#bbbbbb", "#cccccc", "#dddddd", "#eeeeee", "#ffffff",
        ],
    ),
    (
        "Earthy dungeon",
        &[
            "#0d0b09", "#241c15", "#3b2d20", "#5a4631", "#7d6547", "#a58c66", "#c9b78c", "#3a3d36", "#5c6256", "#80876f", "#4b2a22",
            "#7e3b2c", "#b25a3d", "#2c3a2a", "#46633a", "#a8a090",
        ],
    ),
    (
        "PICO-8",
        &[
            "#000000", "#1d2b53", "#7e2553", "#008751", "#ab5236", "#5f574f", "#c2c3c7", "#fff1e8", "#ff004d", "#ffa300", "#ffec27",
            "#00e436", "#29adff", "#83769c", "#ff77a8", "#ffccaa",
        ],
    ),
    (
        "Sweetie 16",
        &[
            "#1a1c2c", "#5d275d", "#b13e53", "#ef7d57", "#ffcd75", "#a7f070", "#38b764", "#257179", "#29366f", "#3b5dc9", "#41a6f6",
            "#73eff7", "#f4f4f4", "#94b0c2", "#566c86", "#333c57",
        ],
    ),
    (
        "Endesga 32",
        &[
            "#be4a2f", "#d77643", "#ead4aa", "#e4a672", "#b86f50", "#733e39", "#3e2731", "#a22633", "#e43b44", "#f77622", "#feae34",
            "#fee761", "#63c74d", "#3e8948", "#265c42", "#193c3e", "#124e89", "#0099db", "#2ce8f5", "#ffffff", "#c0cbdc", "#8b9bb4",
            "#5a6988", "#3a4466", "#262b44", "#181425", "#ff0044", "#68386c", "#b55088", "#f6757a", "#e8b796", "#c28569",
        ],
    ),
    ("Game Boy", &["#0f380f", "#306230", "#8bac0f", "#9bbc0f"]),
    (
        "CGA 16",
        &[
            "#000000", "#0000aa", "#00aa00", "#00aaaa", "#aa0000", "#aa00aa", "#aa5500", "#aaaaaa", "#555555", "#5555ff", "#55ff55",
            "#55ffff", "#ff5555", "#ff55ff", "#ffff55", "#ffffff",
        ],
    ),
    (
        "C64",
        &[
            "#000000", "#ffffff", "#68372b", "#70a4b2", "#6f3d86", "#588d43", "#352879", "#b8c76f", "#6f4f25", "#433900", "#9a6759",
            "#444444", "#6c6c6c", "#9ad284", "#6c5eb5", "#959595",
        ],
    ),
    (
        "Nord",
        &[
            "#2e3440", "#3b4252", "#434c5e", "#4c566a", "#d8dee9", "#e5e9f0", "#eceff4", "#8fbcbb", "#88c0d0", "#81a1c1", "#5e81ac",
            "#bf616a", "#d08770", "#ebcb8b", "#a3be8c", "#b48ead",
        ],
    ),
    (
        "Solarized",
        &[
            "#002b36", "#073642", "#586e75", "#657b83", "#839496", "#93a1a1", "#eee8d5", "#fdf6e3", "#b58900", "#cb4b16", "#dc322f",
            "#d33682", "#6c71c4", "#268bd2", "#2aa198", "#859900",
        ],
    ),
    (
        "Halloween",
        &[
            "#0b0710", "#1d1024", "#3a1a3e", "#5e2a5c", "#2a3b1f", "#4f6b2a", "#8ab84a", "#c4f06a", "#6b2a0e", "#b8470f", "#f07a1a",
            "#ffb347", "#ffe08a", "#f4f0e6", "#7a7a8c", "#2b2b36",
        ],
    ),
    (
        "Spooky purple",
        &[
            "#0e0a14", "#1f1430", "#352052", "#4f2d78", "#6d3fa3", "#9259c7", "#b88ae0", "#dcc2f2", "#1c2b2a", "#2e4f48", "#4f8a74",
            "#8fd1a6", "#c94f6d", "#ff8fa3", "#f2e8cf", "#5c5470",
        ],
    ),
    (
        "Candy pastel",
        &[
            "#ffd1dc", "#ffb3c6", "#ff8fab", "#fb6f92", "#ffe5b4", "#ffd6a5", "#fdffb6", "#caffbf", "#9bf6ff", "#a0c4ff", "#bdb2ff",
            "#ffc6ff", "#fffffc", "#e4e4f0", "#b8b8d1", "#6e6e8f",
        ],
    ),
    (
        "Soft pastel",
        &[
            "#f8edeb", "#fae1dd", "#fcd5ce", "#fec5bb", "#e8e8e4", "#d8e2dc", "#ece4db", "#ffe5d9", "#ffd7ba", "#fec89a", "#c9e4de",
            "#c6def1", "#dbcdf0", "#f2c6de", "#f7d9c4", "#faedcb",
        ],
    ),
    (
        "Skin tones",
        &[
            "#2d1b14", "#4a2c20", "#6b3e2b", "#8d5524", "#a86b3c", "#c68642", "#d9a066", "#e0ac69", "#eac086", "#f1c27d", "#f6d7b0",
            "#ffdbac", "#ffe7d1", "#fff1e6", "#b0695a", "#d98c7a",
        ],
    ),
    (
        "Autumn",
        &[
            "#2b1a0f", "#4a2511", "#7a3412", "#a8471a", "#d2691e", "#e8913a", "#f2b450", "#f7d488", "#8c2f1d", "#b33a26", "#5e4a1c",
            "#8a7a2a", "#b5a642", "#6b4b2a", "#9c7a54", "#e8dcc0",
        ],
    ),
    (
        "Ocean",
        &[
            "#03071e", "#023047", "#03045e", "#0077b6", "#0096c7", "#00b4d8", "#48cae4", "#90e0ef", "#ade8f4", "#caf0f8", "#f1faee",
            "#2a9d8f", "#264653", "#e9c46a", "#1d3557", "#457b9d",
        ],
    ),
    (
        "Forest",
        &[
            "#0b1a0f", "#142b18", "#1e3d22", "#2d5a2f", "#3f7a3c", "#5c9a4a", "#86b85c", "#b5d67a", "#e3f0a3", "#3b2a1a", "#5e4127",
            "#87603a", "#b08a57", "#6b6f5a", "#9aa38a", "#d4d8c2",
        ],
    ),
    (
        "Desert",
        &[
            "#3b2417", "#5c3a22", "#7f5233", "#a36d45", "#c48d5a", "#dbab72", "#ebc68d", "#f5dfb0", "#fbf0d9", "#8c4a2f", "#b8653f",
            "#d98a4e", "#6e7a5a", "#9aa576", "#4a5d6e", "#87a3b5",
        ],
    ),
    (
        "Snow & ice",
        &[
            "#0d1b2a", "#1b263b", "#2b3a55", "#415a77", "#5a7d9a", "#778da9", "#a3bfd9", "#c6dbef", "#e0e1dd", "#f5f7fa", "#ffffff",
            "#9fd8e8", "#6cc1d9", "#3a8fb7", "#cde7f0", "#b0c4de",
        ],
    ),
    (
        "Lava",
        &[
            "#0a0000", "#1f0303", "#3d0606", "#610b0b", "#8c1010", "#b81d0e", "#e0350c", "#ff5a0a", "#ff8c1a", "#ffb82e", "#ffe066",
            "#fff5c2", "#2b2522", "#4a3f3a", "#6e625c", "#99908a",
        ],
    ),
    (
        "Neon",
        &[
            "#0d0221", "#1b0838", "#261447", "#2e2157", "#541388", "#8f00ff", "#d100d1", "#ff00a0", "#ff2a6d", "#ff6b35", "#f9f871",
            "#05d9e8", "#01ffc3", "#39ff14", "#ffffff", "#1a1a2e",
        ],
    ),
    (
        "Vaporwave",
        &[
            "#2d0a4e", "#4b1d6e", "#7b2d8e", "#ad4ac9", "#ff71ce", "#ff9de2", "#fdc5f5", "#b967ff", "#01cdfe", "#05ffa1", "#fffb96",
            "#f7f7ff", "#1e3264", "#3b5998", "#8be9fd", "#ffb86c",
        ],
    ),
    (
        "Cyberpunk",
        &[
            "#000000", "#0d0d1a", "#1a1a33", "#26264d", "#00ff9f", "#00b8ff", "#001eff", "#bd00ff", "#d600ff", "#ff00c1", "#ff003c",
            "#fcee0c", "#fafafa", "#5a5a7a", "#8a8aa8", "#2a1b3d",
        ],
    ),
    (
        "Retro sunset",
        &[
            "#1a1423", "#372549", "#5c3c72", "#8e4f8a", "#c0679a", "#f283a0", "#ff9e7a", "#ffbd6b", "#ffdc7a", "#fff3b0", "#3d5a80",
            "#98c1d9", "#e0fbfc", "#ee6c4d", "#293241", "#f4a261",
        ],
    ),
    (
        "Jewel tones",
        &[
            "#0b0b1a", "#1a1040", "#2c0e5e", "#4a0e8f", "#0f4c75", "#0a7e8c", "#0b9a6d", "#117a37", "#7b1e3a", "#a3123a", "#d1495b",
            "#e8a33d", "#f2d06b", "#6b2d5c", "#3d1f3d", "#e6e6f0",
        ],
    ),
    (
        "Earth & clay",
        &[
            "#1e1410", "#3a2a20", "#5a3e2c", "#7a5236", "#9c6b46", "#bf8a5e", "#d9ab80", "#ecd2b0", "#6a2e1f", "#8e3b26", "#b5533a",
            "#4d5a3a", "#6e7d4f", "#93a56b", "#5b6670", "#a5adb3",
        ],
    ),
    (
        "Sepia",
        &[
            "#1a120b", "#2e2116", "#45321f", "#5e452b", "#785a39", "#937149", "#ad8a5c", "#c6a372", "#dbbd8e", "#ead3ab", "#f5e8cf",
            "#fffaf0",
        ],
    ),
    (
        "Wood",
        &[
            "#1f120a", "#33200f", "#4a2e16", "#63401f", "#7d5228", "#976633", "#b07c43", "#c59559", "#d9ae74", "#e8c795", "#f2ddb6",
            "#fbf0dc",
        ],
    ),
    (
        "Stone & metal",
        &[
            "#0e0f12", "#1c1e23", "#2b2e35", "#3c4049", "#4f545f", "#646a77", "#7c8390", "#979eaa", "#b3b9c3", "#cdd2da", "#e6e9ee",
            "#ffffff", "#6b5b4b", "#8f7f6a", "#c9a227", "#b87333",
        ],
    ),
    (
        "Blood & bone",
        &[
            "#0a0505", "#1c0808", "#360c0c", "#520f0f", "#731212", "#961818", "#b82020", "#d93030", "#4a3f35", "#7a6e5f", "#a89d8a",
            "#d6cfbf", "#f2ede3", "#ffffff", "#2b2420", "#5e2129",
        ],
    ),
    (
        "Toxic slime",
        &[
            "#07130a", "#0f2614", "#173d1c", "#1f5c24", "#2a7d2c", "#3aa635", "#5fcf3a", "#8ef23d", "#c4ff6e", "#efffb8", "#3b1a4a",
            "#6b2d82", "#a64dcc", "#1a1a1a", "#4d4d4d", "#f2f2f2",
        ],
    ),
    (
        "Mint & berry",
        &[
            "#1b1b2f", "#2e2e4f", "#3e5c76", "#6aa39a", "#9ad1b5", "#cdeac0", "#f5f7dc", "#ffe3e3", "#ff9aa2", "#e05780", "#a3195b",
            "#5c0f3a", "#f7c59f", "#ffd97d", "#70a1d7", "#1e555c",
        ],
    ),
    (
        "Monochrome blue",
        &[
            "#000814", "#001233", "#001d4a", "#002a66", "#003882", "#00479e", "#0a58b5", "#2a72c7", "#4f8dd6", "#79abe3", "#a6c8ef",
            "#d3e4f8", "#ffffff",
        ],
    ),
    (
        "Monochrome red",
        &[
            "#120000", "#2b0505", "#450a0a", "#600f0f", "#7d1414", "#9b1c1c", "#b82a2a", "#d14040", "#e36262", "#ef8c8c", "#f7b8b8",
            "#fde3e3", "#ffffff",
        ],
    ),
    (
        "Monochrome green",
        &[
            "#001207", "#00260f", "#003a17", "#00521f", "#006b28", "#128537", "#2e9e4d", "#52b56a", "#7ccb8e", "#a9dfb4", "#d4f0da",
            "#ffffff",
        ],
    ),
    ("1-bit", &["#000000", "#ffffff"]),
    ("2-bit warm", &["#2b2118", "#7a5c43", "#c9a77c", "#f5ecd9"]),
    ("Ink & paper", &["#111111", "#2b2b2b", "#4d4d4d", "#7a7a7a", "#f4ecd8", "#e8dcc0", "#c9b991", "#a6956e", "#8a1c1c", "#1c3a8a"]),
];

pub fn hex_rgb(h: &str) -> [u8; 3] {
    let h = h.trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).unwrap_or(0);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}
#[cfg(test)]
pub fn rgb_hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
