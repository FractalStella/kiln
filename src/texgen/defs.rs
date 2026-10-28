//! Static definitions (generators, patterns, filters, palettes, stamps). The index of an entry is the `kind` used by the WGSL shaders.
#[derive(Clone, Copy)] pub struct ColorDef { pub key: &'static str, pub label: &'static str, pub def: &'static str }
#[derive(Clone, Copy)] pub struct ParamDef { pub key: &'static str, pub label: &'static str, pub min: f32, pub max: f32, pub step: f32, pub def: f32 }
#[derive(Clone, Copy, PartialEq, Eq)] pub enum Group { Noise, Foliage, Surfaces, Patterns, Motifs }
pub struct Def { pub id: &'static str, pub name: &'static str, pub group: Group, pub colors: &'static [ColorDef], pub params: &'static [ParamDef], pub alpha: bool, pub overlay: bool }

macro_rules! col { ($k:expr, $l:expr, $d:expr) => { ColorDef { key: $k, label: $l, def: $d } }; }
macro_rules! par { ($k:expr, $l:expr, $min:expr, $max:expr, $step:expr, $d:expr) => { ParamDef { key: $k, label: $l, min: $min as f32, max: $max as f32, step: $step as f32, def: $d as f32 } }; }
macro_rules! def { ($id:expr, $name:expr, $g:expr, [$($c:expr),*], [$($p:expr),*]) => { Def { id: $id, name: $name, group: $g, colors: &[$($c),*], params: &[$($p),*], alpha: false, overlay: false } }; }
macro_rules! defa { ($id:expr, $name:expr, $g:expr, [$($c:expr),*], [$($p:expr),*]) => { Def { id: $id, name: $name, group: $g, colors: &[$($c),*], params: &[$($p),*], alpha: true, overlay: false } }; }
macro_rules! defo { ($id:expr, $name:expr, $g:expr, [$($c:expr),*], [$($p:expr),*]) => { Def { id: $id, name: $name, group: $g, colors: &[$($c),*], params: &[$($p),*], alpha: false, overlay: true } }; }
use Group::*;

/// Generators (gen.wgsl `kind` = index).
pub static GENS: &[Def] = &[
    def!("n_clouds", "Clouds / fbm", Noise, [col!("a", "Dark", "#2b2f3a"), col!("b", "Mid", "#6b7a8f"), col!("c", "Light", "#d8e2ee")], [par!("scale", "Scale", 1, 16, 1, 4), par!("oct", "Octaves", 1, 7, 1, 5), par!("gain", "Roughness", 0.25, 0.85, 0.01, 0.5), par!("contrast", "Contrast", 0.4, 4, 0.05, 1.4), par!("bias", "Bias", -0.4, 0.4, 0.01, 0), par!("bands", "Color bands (0=smooth)", 0, 10, 1, 0)]),
    def!("n_marble", "Marble", Noise, [col!("a", "Stone", "#e4e0d6"), col!("b", "Vein", "#4a4a58")], [par!("scale", "Warp scale", 1, 12, 1, 3), par!("veins", "Veins", 1, 12, 1, 3), par!("warp", "Warp", 0, 4, 0.05, 1.6), par!("sharp", "Vein sharpness", 1, 12, 0.1, 4), par!("oct", "Octaves", 1, 6, 1, 4), par!("cloud", "Cloudiness", 0, 1, 0.05, 0.25)]),
    def!("n_cells", "Cells / voronoi", Noise, [col!("a", "Cell", "#7a9c4a"), col!("b", "Edge", "#1f2a14")], [par!("cells", "Cells", 2, 24, 1, 7), par!("edge", "Edge width", 0, 0.5, 0.01, 0.1), par!("vary", "Color variation", 0, 1, 0.05, 0.6), par!("grad", "Cell shading", 0, 1, 0.05, 0.5), par!("style", "Style 0 cells | 1 cracks | 2 facets", 0, 2, 1, 0), par!("rough", "Edge roughness", 0, 1, 0.05, 0.2)]),
    def!("n_lava", "Lava / magma", Noise, [col!("a", "Crust", "#1c0e0a"), col!("b", "Hot", "#e8460f"), col!("c", "Glow", "#ffe27a")], [par!("scale", "Scale", 1, 12, 1, 4), par!("warp", "Warp", 0, 2, 0.05, 0.7), par!("oct", "Octaves", 1, 6, 1, 4), par!("heat", "Heat", 0.2, 3, 0.05, 1.3), par!("crust", "Crust amount", 0, 1, 0.02, 0.45)]),
    def!("n_wood", "Wood grain", Noise, [col!("a", "Light", "#b98a52"), col!("b", "Dark", "#6b4423")], [par!("rings", "Rings", 1, 20, 1, 6), par!("wobble", "Wobble", 0, 2, 0.05, 0.5), par!("grain", "Fine grain", 0, 1, 0.05, 0.45), par!("sharp", "Ring contrast", 0.3, 4, 0.05, 1.2), par!("knots", "Knots", 0, 1, 0.05, 0.3)]),
    def!("n_camo", "Camouflage", Noise, [col!("a", "Base", "#4b5a34"), col!("b", "Blotch 1", "#2f3a22"), col!("c", "Blotch 2", "#8a7a4a")], [par!("scale", "Scale", 1, 10, 1, 3), par!("t1", "Blotch 1 amount", 0.1, 0.9, 0.01, 0.5), par!("t2", "Blotch 2 amount", 0.1, 0.9, 0.01, 0.62), par!("oct", "Detail", 1, 6, 1, 3), par!("soft", "Edge softness", 0, 0.2, 0.005, 0)]),
    def!("n_static", "Static / grain", Noise, [col!("a", "Base", "#808080"), col!("b", "Tint", "#a0c0ff")], [par!("amount", "Amount", 0, 1, 0.02, 0.6), par!("size", "Grain size", 1, 6, 1, 1), par!("mono", "Mono (1) / color (0)", 0, 1, 1, 1), par!("tint", "Tint mix", 0, 1, 0.05, 0.2), par!("bands", "Scanlines", 0, 1, 0.05, 0)]),
    def!("n_plasma", "Plasma / swirl", Noise, [col!("a", "A", "#1b0b3a"), col!("b", "B", "#d6338a"), col!("c", "C", "#ffd35a")], [par!("freq", "Frequency", 1, 8, 1, 3), par!("warp", "Warp", 0, 3, 0.05, 1.2), par!("scale", "Warp scale", 1, 8, 1, 2), par!("phase", "Phase", 0, 6.28, 0.05, 0), par!("bands", "Color bands (0=smooth)", 0, 12, 1, 0)]),
    def!("n_contour", "Terrain contours", Noise, [col!("a", "Low", "#2f5d62"), col!("b", "High", "#dfd6a0"), col!("c", "Line", "#1a2a2c")], [par!("scale", "Scale", 1, 10, 1, 3), par!("oct", "Octaves", 1, 6, 1, 4), par!("bands", "Levels", 2, 24, 1, 10), par!("line", "Line width", 0, 0.5, 0.01, 0.12), par!("flat", "Flat color (0/1)", 0, 1, 1, 0)]),
    def!("n_rock", "Cracked rock", Noise, [col!("a", "Rock", "#7d786f"), col!("b", "Dark", "#2d2a26"), col!("c", "Crack", "#0e0d0b")], [par!("cells", "Crack cells", 2, 16, 1, 5), par!("crack", "Crack width", 0, 0.4, 0.01, 0.08), par!("rough", "Roughness", 0, 1, 0.05, 0.55), par!("oct", "Surface detail", 1, 6, 1, 5), par!("vary", "Slab variation", 0, 1, 0.05, 0.5)]),
    def!("n_dirt", "Dirt / speckle", Noise, [col!("a", "Soil", "#5a4630"), col!("b", "Dark", "#2e2418"), col!("c", "Speckle", "#a59878")], [par!("scale", "Patch scale", 1, 12, 1, 4), par!("speck", "Speckle", 0, 0.6, 0.01, 0.12), par!("size", "Speckle size", 1, 3, 1, 1), par!("contrast", "Contrast", 0.4, 3, 0.05, 1.2), par!("oct", "Octaves", 1, 6, 1, 5)]),
    def!("n_psx", "PSX dithered", Noise, [col!("a", "Dark", "#2a2a36"), col!("b", "Light", "#9aa0b8")], [par!("scale", "Scale", 1, 12, 1, 4), par!("oct", "Octaves", 1, 6, 1, 3), par!("bias", "Threshold", -0.4, 0.4, 0.01, 0), par!("dither", "Dither strength", 0, 1, 0.05, 0.8), par!("pat", "Pattern 0 bayer | 1 noise", 0, 1, 1, 0)]),
    defa!("f_grass", "Grass tuft", Foliage, [col!("a", "Base", "#2f5d1e"), col!("b", "Tip", "#9bd04a")], [par!("blades", "Blades", 3, 70, 1, 22), par!("width", "Blade width", 1, 6, 0.5, 2), par!("lean", "Lean", 0, 1, 0.02, 0.35), par!("hvar", "Height variation", 0, 1, 0.02, 0.5), par!("bright", "Color variation", 0, 1, 0.05, 0.4)]),
    defa!("f_leaves", "Leaf cluster (bush / canopy)", Foliage, [col!("a", "Dark leaf", "#2a5a22"), col!("b", "Light leaf", "#74b43c")], [par!("count", "Leaves", 20, 400, 5, 150), par!("size", "Leaf size", 2, 14, 0.5, 6), par!("elong", "Leaf shape (round > long)", 0.25, 1, 0.01, 0.55), par!("vary", "Color variation", 0, 1, 0.05, 0.6), par!("vein", "Leaf vein", 0, 1, 1, 1)]),
    defa!("f_fern", "Fern", Foliage, [col!("a", "Stem / dark", "#2d5a20"), col!("b", "Leaflets", "#7cc24a")], [par!("pairs", "Leaflet pairs", 4, 22, 1, 12), par!("curve", "Curve", -1, 1, 0.05, 0.4), par!("leaflet", "Leaflet length", 2, 16, 0.5, 8), par!("spread", "Spread angle", 0.3, 1.4, 0.05, 0.95), par!("stem", "Stem width", 1, 4, 0.5, 1.5)]),
    defa!("f_flowers", "Flowers", Foliage, [col!("a", "Stem", "#3a6e26"), col!("b", "Petals", "#f2c230"), col!("c", "Center", "#7a3b12")], [par!("count", "Flowers", 1, 8, 1, 3), par!("petals", "Petals", 4, 9, 1, 6), par!("size", "Head size", 3, 14, 0.5, 7), par!("stem", "Stem width", 1, 3, 0.5, 1.5), par!("leaves", "Leaves", 0, 1, 1, 1)]),
    defa!("f_vine", "Hanging vines / ivy", Foliage, [col!("a", "Vine", "#2e4a1f"), col!("b", "Leaf", "#5fa03a")], [par!("strands", "Strands", 1, 9, 1, 4), par!("leaves", "Leaves / strand", 3, 24, 1, 11), par!("size", "Leaf size", 2, 10, 0.5, 4.5), par!("wiggle", "Wiggle", 0, 1, 0.02, 0.4), par!("len", "Length", 0.3, 1, 0.02, 0.85)]),
    def!("f_bark", "Bark", Foliage, [col!("a", "Dark", "#2e2118"), col!("b", "Mid", "#5a4230"), col!("c", "Light", "#8a6c4e")], [par!("ridges", "Ridges", 3, 24, 1, 10), par!("contrast", "Contrast", 0.5, 3, 0.05, 1.5), par!("rough", "Roughness", 0, 1, 0.05, 0.5), par!("moss", "Moss", 0, 1, 0.05, 0)]),
    def!("brick", "Brick wall", Surfaces, [col!("a", "Brick", "#9a4a32"), col!("b", "Mortar", "#5a554c")], [par!("rows", "Rows", 2, 16, 2, 8), par!("cols", "Per row", 1, 8, 1, 4), par!("mortar", "Mortar", 1, 4, 1, 1), par!("vary", "Variation", 0, 1, 0.05, 0.4), par!("grain", "Grain", 0, 1, 0.05, 0.5)]),
    def!("stone", "Stone blocks", Surfaces, [col!("a", "Stone", "#8b8b82"), col!("b", "Mortar", "#3a3833")], [par!("rows", "Rows", 2, 10, 1, 5), par!("mortar", "Mortar", 1, 4, 1, 2), par!("vary", "Variation", 0, 1, 0.05, 0.5)]),
    def!("cobble", "Cobblestone", Surfaces, [col!("a", "Stone", "#85796a"), col!("b", "Gaps", "#26221d")], [par!("cells", "Cells", 3, 12, 1, 6), par!("gap", "Gap", 0, 0.4, 0.02, 0.12), par!("vary", "Variation", 0, 1, 0.05, 0.6)]),
    def!("planks", "Wood planks", Surfaces, [col!("a", "Light", "#a8793f"), col!("b", "Dark", "#5c3a1c")], [par!("n", "Planks", 2, 8, 1, 4), par!("vert", "Vertical", 0, 1, 1, 1), par!("gap", "Gap", 1, 3, 1, 1), par!("grain", "Grain", 0.2, 1, 0.05, 0.7)]),
    def!("concrete", "Concrete", Surfaces, [col!("a", "Light", "#9a9a94"), col!("b", "Dark", "#66665f")], [par!("scale", "Scale", 2, 32, 1, 8), par!("speck", "Specks", 0, 0.3, 0.01, 0.06), par!("stain", "Stains", 0, 1, 0.05, 0.4)]),
    def!("dirt", "Dirt / ground", Surfaces, [col!("a", "Soil", "#6b4c30"), col!("b", "Dark", "#3b2a1a")], [par!("scale", "Scale", 2, 24, 1, 6), par!("pebbles", "Pebbles", 0, 0.1, 0.005, 0.03)]),
    def!("grating", "Metal grating", Surfaces, [col!("a", "Metal", "#7d8186"), col!("b", "Void", "#0c0d0f")], [par!("cells", "Holes", 2, 16, 1, 6), par!("bar", "Bar", 1, 6, 1, 2)]),
    def!("plate", "Riveted plate", Surfaces, [col!("a", "Metal", "#6f757a"), col!("b", "Edge", "#2b2e31")], [par!("rivets", "Rivets/side", 1, 8, 1, 3), par!("r", "Rivet size", 1, 4, 0.5, 2), par!("brush", "Brushed", 0, 1, 0.05, 0.5)]),
    def!("checker", "Checker", Surfaces, [col!("a", "A", "#d9d4c2"), col!("b", "B", "#3a3630")], [par!("cells", "Cells", 2, 32, 2, 8)]),
    def!("tiles", "Floor tiles", Surfaces, [col!("a", "Tile", "#8d9aa0"), col!("b", "Grout", "#33393c")], [par!("cells", "Tiles", 2, 16, 1, 4), par!("grout", "Grout", 1, 3, 1, 1), par!("vary", "Variation", 0, 1, 0.05, 0.35)]),
    defo!("moss", "Moss / grunge (overlay)", Surfaces, [col!("a", "Moss", "#4d6b2a"), col!("b", "Dark", "#20301a")], [par!("scale", "Scale", 2, 16, 1, 6), par!("amount", "Amount", 0, 1, 0.02, 0.45), par!("soft", "Softness", 0.01, 0.5, 0.01, 0.15)]),
    defo!("rust", "Rust (overlay)", Surfaces, [col!("a", "Rust", "#a8501f"), col!("b", "Dark", "#4a2210")], [par!("scale", "Scale", 2, 16, 1, 5), par!("amount", "Amount", 0, 1, 0.02, 0.5), par!("speck", "Specks", 0, 0.3, 0.01, 0.08)]),
    def!("caustic", "Water caustics", Surfaces, [col!("a", "Deep", "#1b4f86"), col!("b", "Light", "#9be8ff")], [par!("cells", "Cells", 3, 12, 1, 6), par!("sharp", "Sharpness", 0.05, 0.4, 0.01, 0.16)]),
    def!("lava", "Lava cells", Surfaces, [col!("a", "Crust", "#2a1410"), col!("b", "Glow", "#ffb020")], [par!("cells", "Cells", 3, 12, 1, 5), par!("crack", "Crack width", 0.05, 0.5, 0.01, 0.2)]),
    def!("scifi", "Sci-fi panels", Surfaces, [col!("a", "Panel", "#505a64"), col!("b", "Light", "#3ae0ff")], [par!("cols", "Columns", 1, 8, 1, 3), par!("rows", "Rows", 1, 8, 1, 3), par!("lights", "Lights", 0, 1, 0.05, 0.35)]),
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
/// 0 empty, 1 primary, 2 accent
pub fn stamp_cell(s: usize, x: usize, y: usize) -> u8 { STAMPS[s].1.get(y).and_then(|r| r.as_bytes().get(x)).map_or(0, |c| match c { b'#' => 1, b'2' => 2, _ => 0 }) }
pub fn stamp_dims(s: usize) -> (usize, usize) { let r = STAMPS[s].1; (r.iter().map(|x| x.len()).max().unwrap_or(0), r.len()) }
/// WGSL constants for the stamps: 2 bits per cell, one u32 per row (9 rows per stamp).
pub fn stamp_wgsl() -> String {
    let mut rows = vec![]; let mut dims = vec![];
    for s in 0..STAMPS.len() { let (w, h) = stamp_dims(s); dims.push(format!("vec2<u32>({w}u,{h}u)")); for y in 0..9 { let mut m = 0u32; for x in 0..9 { m |= (stamp_cell(s, x, y) as u32) << (x * 2); } rows.push(format!("{m}u")); } }
    format!("const NSTAMP: i32 = {};\nconst STAMP_WH = array<vec2<u32>, {}>({});\nconst STAMP_ROWS = array<u32, {}>({});\n", STAMPS.len(), STAMPS.len(), dims.join(","), rows.len(), rows.join(","))
}
fn bits(rows: &[&str]) -> (usize, String) { let m: Vec<String> = rows.iter().map(|r| format!("{}u", r.bytes().enumerate().fold(0u32, |a, (i, c)| a | (((c == b'1') as u32) << i)))).collect(); (rows.len(), m.join(",")) }
pub fn bitmaps_wgsl() -> String {
    let (n1, a) = bits(&["111111", "000001", "011101", "010001", "010111", "000000"]); let (n2, b) = bits(&["11111111", "10000001", "10111101", "10100101", "10101101", "10100001", "10111111", "10000000"]);
    format!("const MEANDER = array<u32, {n1}>({a});\nconst MAZE = array<u32, {n2}>({b});\n")
}

/// Patterns (pat.wgsl `kind` = index). Motif scatter entries are the last two.
pub static PATTERNS: &[Def] = &[
    def!("stripes", "Stripes", Patterns, [col!("a", "Color A", "#e8dec4"), col!("b", "Color B", "#2b3a55")], [par!("n", "Repeats", 1, 24, 1, 6), par!("dir", "Direction (0-7)", 0, 7, 1, 2), par!("duty", "Stripe width", 0.05, 0.95, 0.01, 0.5)]),
    def!("checker", "Checker", Patterns, [col!("a", "Color A", "#e8dec4"), col!("b", "Color B", "#3a2f26")], [par!("n", "Squares", 2, 64, 2, 8)]),
    def!("plaid", "Plaid / tartan", Patterns, [col!("a", "Base", "#1f3a2e"), col!("b", "Band", "#a02a2a"), col!("c", "Accent", "#e8dec4"), col!("d", "Thin line", "#d9b34a")], [par!("n", "Repeats", 1, 8, 1, 3), par!("thin", "Thin line", 0.02, 0.12, 0.01, 0.06)]),
    def!("houndstooth", "Houndstooth", Patterns, [col!("a", "Light", "#e8dec4"), col!("b", "Dark", "#22201e")], [par!("n", "Repeats", 1, 16, 1, 4)]),
    def!("chevron", "Chevron / zigzag", Patterns, [col!("a", "Color A", "#c7a45a"), col!("b", "Color B", "#2d2a3e")], [par!("n", "Rows", 1, 16, 1, 5), par!("zig", "Zigs", 1, 16, 1, 3), par!("amp", "Depth", 0, 4, 0.05, 0.6), par!("duty", "Band width", 0.1, 0.9, 0.01, 0.5)]),
    def!("herringbone", "Herringbone", Patterns, [col!("a", "Brick", "#9a6a3a"), col!("b", "Brick 2", "#b98650"), col!("c", "Mortar", "#3a2c20")], [par!("n", "Rows", 2, 24, 2, 8), par!("zig", "Zigs", 1, 12, 1, 2), par!("len", "Bricks per zig", 2, 8, 1, 3), par!("mortar", "Mortar", 0.03, 0.3, 0.01, 0.12), par!("amp", "Depth", 0.5, 5, 0.1, 1.2)]),
    def!("basket", "Basket weave", Patterns, [col!("a", "Thread A", "#b98650"), col!("b", "Thread B", "#8a5e34"), col!("c", "Gap", "#2a1f16")], [par!("n", "Blocks", 2, 16, 2, 4), par!("t", "Threads / block", 2, 6, 1, 3), par!("gap", "Gap", 0.05, 0.4, 0.01, 0.15)]),
    def!("argyle", "Diamonds / argyle", Patterns, [col!("a", "Background", "#2a2f4a"), col!("b", "Diamond", "#7a2a3a"), col!("c", "Diamond 2", "#c7a45a"), col!("d", "Line", "#e8dec4")], [par!("n", "Repeats", 1, 12, 1, 4), par!("r", "Diamond size", 0.2, 1, 0.01, 0.8), par!("alt", "Alternate colors (even n)", 0, 1, 1, 1), par!("line", "Line width", 0, 0.12, 0.005, 0.03)]),
    def!("hex", "Hex grid", Patterns, [col!("a", "Fill", "#2b3a55"), col!("b", "Edge", "#e8dec4"), col!("c", "Fill 2", "#3f5278")], [par!("n", "Columns", 2, 20, 2, 6), par!("edge", "Edge width", 0.02, 0.3, 0.005, 0.12), par!("vary", "Fill variation", 0, 1, 0.05, 0.3)]),
    def!("scales", "Fish scales", Patterns, [col!("a", "Scale", "#2f7a8a"), col!("b", "Outline", "#0d2a33"), col!("c", "Highlight", "#7ac4d0")], [par!("n", "Columns", 2, 20, 2, 6), par!("rows", "Rows (even)", 4, 40, 2, 12), par!("outline", "Outline", 0.03, 0.3, 0.005, 0.1), par!("flip", "Flip direction", 0, 1, 1, 0), par!("vary", "Color variation", 0, 1, 0.05, 0.4)]),
    def!("waves", "Waves", Patterns, [col!("a", "Color A", "#1f5a7a"), col!("b", "Color B", "#7ac4d0")], [par!("n", "Stripes", 1, 16, 1, 6), par!("freq", "Wave count", 1, 8, 1, 3), par!("amp", "Amplitude", 0, 2, 0.02, 0.6), par!("duty", "Width", 0.1, 0.9, 0.01, 0.5)]),
    def!("polka", "Polka dots", Patterns, [col!("a", "Background", "#e8dec4"), col!("b", "Dot", "#a02a2a"), col!("c", "Dot 2", "#2a3a6a")], [par!("n", "Columns", 2, 16, 1, 6), par!("r", "Dot size", 0.1, 0.5, 0.01, 0.3), par!("jitter", "Jitter", 0, 0.5, 0.01, 0), par!("off", "Offset rows (even n)", 0, 1, 1, 1), par!("vary", "Dot 2 chance", 0, 1, 0.05, 0.3)]),
    def!("triangles", "Triangles", Patterns, [col!("a", "Color A", "#2a3a55"), col!("b", "Color B", "#c7a45a"), col!("c", "Color C", "#7a2a3a"), col!("d", "Color D", "#e8dec4")], [par!("n", "Cells", 2, 24, 2, 6)]),
    def!("meander", "Greek key", Patterns, [col!("a", "Background", "#e8dec4"), col!("b", "Line", "#1f3a5a")], [par!("n", "Repeats", 1, 8, 1, 3), par!("style", "Style 0 key | 1 maze", 0, 1, 1, 0)]),
    def!("bricks", "Brick offsets", Patterns, [col!("a", "Brick", "#9a4a32"), col!("b", "Brick 2", "#b8623f"), col!("c", "Mortar", "#5a554c")], [par!("n", "Per row", 1, 12, 1, 2), par!("rows", "Rows (even)", 2, 24, 2, 6), par!("mortar", "Mortar", 0.02, 0.3, 0.005, 0.14), par!("vary", "Variation", 0, 1, 0.05, 0.5)]),
    def!("circuit", "Circuit board", Patterns, [col!("a", "Board", "#12322a"), col!("b", "Trace", "#c7a45a"), col!("c", "Pad", "#e8dec4")], [par!("n", "Cells", 4, 24, 1, 8), par!("w", "Trace width", 0.03, 0.2, 0.005, 0.1), par!("pads", "Pads", 0, 1, 0.05, 0.35), par!("seed", "Seed", 1, 999, 1, 7)]),
    def!("truchet", "Truchet tiles", Patterns, [col!("a", "Background", "#e8dec4"), col!("b", "Line", "#1f3a5a")], [par!("n", "Cells", 2, 24, 1, 6), par!("w", "Line width", 0.04, 0.5, 0.005, 0.24), par!("fill", "Filled (0/1)", 0, 1, 1, 0), par!("seed", "Seed", 1, 999, 1, 3)]),
    def!("dither", "Dithered noise", Patterns, [col!("a", "Dark", "#1c2230"), col!("b", "Mid", "#4a6a8a"), col!("c", "Light", "#c4d4e4")], [par!("n", "Scale", 1, 8, 1, 3), par!("oct", "Octaves", 1, 4, 1, 3), par!("dither", "Dither", 0, 1, 0.05, 0.8), par!("seed", "Seed", 1, 999, 1, 5)]),
    def!("scatter", "Motif scatter", Motifs, [col!("a", "Background", "#2a3a2a"), col!("b", "Motif", "#e8dec4"), col!("c", "Accent", "#c7a45a"), col!("d", "Motif 2", "#8a9a5a")], [par!("n", "Cells", 2, 16, 1, 5), par!("size", "Motif size (cells)", 0.3, 3, 0.05, 0.9), par!("density", "Density", 0.1, 1, 0.05, 0.8), par!("jitter", "Jitter", 0, 0.5, 0.01, 0.3), par!("rot", "Rotation 0 none | 1 90deg | 2 free", 0, 2, 1, 1), par!("stamp", "Motif (0 = mix)", 0, 12, 1, 1), par!("seed", "Seed", 1, 999, 1, 4)]),
    def!("stars", "Stars scatter", Motifs, [col!("a", "Sky", "#14182e"), col!("b", "Star", "#fff3b0"), col!("c", "Accent", "#c7a45a"), col!("d", "Star 2", "#8aa4e0")], [par!("n", "Cells", 2, 16, 1, 5), par!("size", "Star size (cells)", 0.3, 2, 0.05, 0.8), par!("density", "Density", 0.1, 1, 0.05, 0.55), par!("jitter", "Jitter", 0, 0.5, 0.01, 0.4), par!("rot", "Rotation", 0, 2, 1, 0), par!("stamp", "Motif", 0, 12, 1, 1), par!("seed", "Seed", 1, 999, 1, 9)]),
];

/// Filters (filt.wgsl `kind`). `params`/`colors` as for generators.
pub struct FilterDef { pub id: &'static str, pub name: &'static str, pub kind: u32, pub colors: &'static [ColorDef], pub params: &'static [ParamDef] }
pub const F_SEAMLESS: u32 = 0; pub const F_MIRROR: u32 = 1; pub const F_COLORIZE: u32 = 2; pub const F_PIXELATE: u32 = 3; pub const F_BLUR_H: u32 = 4; pub const F_BLUR_V: u32 = 5; pub const F_SHARPEN: u32 = 6; pub const F_HSB: u32 = 7;
pub const F_INVERT: u32 = 8; pub const F_POSTERIZE: u32 = 9; pub const F_DITHER: u32 = 10; pub const F_PSX15: u32 = 11; pub const F_PALETTE: u32 = 12; pub const F_NOISE: u32 = 13; pub const F_LEVELS: u32 = 14; pub const F_TRANSFORM: u32 = 15;
pub static FILTERS: &[FilterDef] = &[
    FilterDef { id: "seamless", name: "Make seamless (offset blend)", kind: F_SEAMLESS, colors: &[], params: &[par!("blend", "Blend width", 0.05, 1, 0.01, 0.35)] },
    FilterDef { id: "mirror", name: "Make seamless (mirror 2x)", kind: F_MIRROR, colors: &[], params: &[] },
    FilterDef { id: "colorize", name: "Colorize (palette map)", kind: F_COLORIZE, colors: &[col!("a", "Shadow", "#1c2230"), col!("b", "Mid", "#4a6a8a"), col!("c", "Light", "#c4d4e4")], params: &[par!("levels", "Posterize (0 off)", 0, 8, 1, 0), par!("dither", "Dither", 0, 1, 0.05, 0)] },
    FilterDef { id: "pixelate", name: "Pixelate / dither", kind: F_PIXELATE, colors: &[], params: &[par!("block", "Block size", 1, 16, 1, 2), par!("levels", "Color levels (0 off)", 0, 16, 1, 6), par!("dither", "Dither", 0, 1, 0.05, 0.6)] },
    FilterDef { id: "blur", name: "Blur (wrapping)", kind: F_BLUR_H, colors: &[], params: &[par!("radius", "Radius", 1, 16, 1, 3)] },
    FilterDef { id: "sharpen", name: "Sharpen", kind: F_SHARPEN, colors: &[], params: &[par!("amount", "Amount", 0, 2, 0.05, 1)] },
    FilterDef { id: "hsb", name: "Hue / saturation / brightness", kind: F_HSB, colors: &[], params: &[par!("hue", "Hue", -180, 180, 1, 0), par!("sat", "Saturation", -100, 100, 1, 0), par!("bri", "Brightness", -100, 100, 1, 0), par!("con", "Contrast", -100, 100, 1, 0)] },
    FilterDef { id: "levels", name: "Levels", kind: F_LEVELS, colors: &[], params: &[par!("black", "Input black", 0, 0.95, 0.01, 0), par!("white", "Input white", 0.05, 1, 0.01, 1), par!("gamma", "Gamma", 0.2, 4, 0.01, 1)] },
    FilterDef { id: "posterize", name: "Posterize", kind: F_POSTERIZE, colors: &[], params: &[par!("levels", "Levels", 2, 16, 1, 4)] },
    FilterDef { id: "dither", name: "Ordered dither", kind: F_DITHER, colors: &[], params: &[par!("levels", "Levels", 2, 16, 1, 4)] },
    FilterDef { id: "psx15", name: "PSX 15-bit color", kind: F_PSX15, colors: &[], params: &[] },
    FilterDef { id: "invert", name: "Invert", kind: F_INVERT, colors: &[], params: &[] },
    FilterDef { id: "noise", name: "Add noise", kind: F_NOISE, colors: &[], params: &[par!("amount", "Amount", 0, 100, 1, 12), par!("seed", "Seed", 1, 999, 1, 1)] },
    FilterDef { id: "palette", name: "Map to palette", kind: F_PALETTE, colors: &[], params: &[par!("pal", "Palette index", 0, 3, 1, 0)] },
    FilterDef { id: "transform", name: "Flip / rotate / offset", kind: F_TRANSFORM, colors: &[], params: &[par!("mode", "0 flip H | 1 flip V | 2 rot 90 | 3 offset", 0, 3, 1, 3), par!("dx", "Offset X", 0, 1, 0.01, 0.5), par!("dy", "Offset Y", 0, 1, 0.01, 0.5)] },
];

pub static PALETTES: &[(&str, &[&str])] = &[
    ("PS1 16", &["#000000", "#1c1c1c", "#3b3b3b", "#5e5e5e", "#8a8a8a", "#c4c4c4", "#ffffff", "#5a2d12", "#8c4a1e", "#c47a3a", "#e8b86a", "#2e4a1e", "#5a8a2e", "#2a3a6a", "#4a6ac4", "#c42e2e"]),
    ("DB32", &["#000000", "#222034", "#45283c", "#663931", "#8f563b", "#df7126", "#d9a066", "#eec39a", "#fbf236", "#99e550", "#6abe30", "#37946e", "#4b692f", "#524b24", "#323c39", "#3f3f74", "#306082", "#5b6ee1", "#639bff", "#5fcde4", "#cbdbfc", "#ffffff", "#9badb7", "#847e87", "#696a6a", "#595652", "#76428a", "#ac3232", "#d95763", "#d77bba", "#8f974a", "#8a6f30"]),
    ("Grayscale", &["#000000", "#111111", "#222222", "#333333", "#444444", "#555555", "#666666", "#777777", "#888888", "#999999", "#aaaaaa", "#bbbbbb", "#cccccc", "#dddddd", "#eeeeee", "#ffffff"]),
    ("Earthy dungeon", &["#0d0b09", "#241c15", "#3b2d20", "#5a4631", "#7d6547", "#a58c66", "#c9b78c", "#3a3d36", "#5c6256", "#80876f", "#4b2a22", "#7e3b2c", "#b25a3d", "#2c3a2a", "#46633a", "#a8a090"]),
];

pub fn hex_rgb(h: &str) -> [u8; 3] { let h = h.trim_start_matches('#'); let n = u32::from_str_radix(h, 16).unwrap_or(0); [(n >> 16) as u8, (n >> 8) as u8, n as u8] }
pub fn rgb_hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
