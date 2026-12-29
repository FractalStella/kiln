//! The menu that adds a node: its groups, and a row for everything a node can do. Every filter, correction and pattern has
//! a row of its own though one kind of node does them all, so each is found by its name or by what other programs call it.
use super::adjust;
use super::specs::{Set, packed};
use super::{Kind, Node};

/// What is picked in the menu, and what the new node is set to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Make {
    Kind(Kind),
    /// A Filter or Correction node with this one in it.
    Adjust(Kind, adjust::Kind),
    /// A node whose first setting is choice so and so, which names it.
    Choice(Kind, usize),
}

pub struct Offer {
    make: Make,
    pub icon: &'static str,
    /// What it does, in a few words beside its name.
    pub what: &'static str,
    /// What else people call it, for the search.
    pub also: &'static str,
}

pub struct Group {
    pub name: &'static str,
    pub icon: &'static str,
    /// Some of what is in it.
    pub what: &'static str,
    pub offers: &'static [Offer],
}

impl Offer {
    pub fn kind(&self) -> Kind {
        match self.make {
            Make::Kind(k) | Make::Adjust(k, _) | Make::Choice(k, _) => k,
        }
    }
    pub fn name(&self) -> &'static str {
        match self.make {
            Make::Kind(k) => k.label(),
            Make::Adjust(_, a) => a.name(),
            Make::Choice(k, n) => match k.spec().sets.first() {
                Some(Set::Choice { of, .. }) => of.get(n).copied().unwrap_or(k.label()),
                _ => k.label(),
            },
        }
    }
    /// The whole explanation, for the tooltip.
    pub fn tip(&self) -> &'static str {
        match self.make {
            Make::Kind(k) => k.spec().tip,
            Make::Adjust(_, a) => a.tip(),
            Make::Choice(..) => self.what,
        }
    }
    /// Makes a new node of its kind the one that was picked. `brush` is the colour painted with.
    pub fn set_up(&self, node: &mut Node, brush: [u8; 3]) {
        match self.make {
            Make::Kind(Kind::Outline) => node.set(1, packed(brush)),
            Make::Kind(Kind::Solid) => node.set(0, packed(brush)),
            Make::Kind(_) => {}
            Make::Adjust(_, kind) => {
                if let Some(a) = &mut node.adjust {
                    a.kind = kind;
                    if kind == adjust::Kind::Halftone {
                        a.params.halftone.colour = brush;
                    }
                }
            }
            Make::Choice(_, n) => node.set(0, n as f32),
        }
    }
    #[cfg(test)]
    pub(super) fn adjusts(&self) -> Option<adjust::Kind> {
        if let Make::Adjust(_, a) = self.make { Some(a) } else { None }
    }
}

const fn node(kind: Kind, what: &'static str, icon: &'static str, also: &'static str) -> Offer {
    Offer { make: Make::Kind(kind), icon, what, also }
}
const fn filter(kind: adjust::Kind, what: &'static str, icon: &'static str, also: &'static str) -> Offer {
    Offer { make: Make::Adjust(Kind::Filter, kind), icon, what, also }
}
const fn correct(kind: adjust::Kind, what: &'static str, icon: &'static str, also: &'static str) -> Offer {
    Offer { make: Make::Adjust(Kind::Correction, kind), icon, what, also }
}
const fn pick(kind: Kind, choice: usize, what: &'static str, icon: &'static str, also: &'static str) -> Offer {
    Offer { make: Make::Choice(kind, choice), icon, what, also }
}

/// The menu, the most used first.
pub static GROUPS: &[Group] = &[
    Group {
        name: "Colour and light",
        icon: "sliders",
        what: "Curves, levels, hue, gradient map",
        offers: &[
            correct(adjust::Kind::Curves, "Lighten or darken along a curve", "curve", "tones contrast brightness"),
            correct(adjust::Kind::Levels, "Set black, white and middle grey", "chart", "contrast brightness exposure gamma"),
            correct(
                adjust::Kind::HueSat,
                "Shift all colours, make them vivid or grey",
                "sparkle",
                "contrast hsv hsl hsb desaturate black and white greyscale colourise vibrance",
            ),
            correct(adjust::Kind::Balance, "Tint shadows, middle tones and lights", "blend", "grading temperature tint"),
            correct(
                adjust::Kind::HueMix,
                "Change only the reds, the blues and so on",
                "swatches",
                "selective colour hue correct hsl colour by hue",
            ),
            correct(adjust::Kind::SplitTone, "One colour in shadows, another in lights", "swap", "duotone grading toning"),
            correct(adjust::Kind::GradientMap, "Greys become a ramp of colours", "fxlayer", "colour ramp gradient ramp duotone tint"),
            pick(Kind::Recolour, 3, "Take the mood of another picture", "eyedropper", "transfer same mood grading recolour"),
            correct(adjust::Kind::Posterize, "Only a few steps, like cel shading", "layers", "toon steps bands"),
            correct(adjust::Kind::Threshold, "Only pure black and white", "mask", "binary one bit black and white"),
            correct(adjust::Kind::Invert, "Every colour becomes its opposite", "invert", "negative"),
        ],
    },
    Group {
        name: "Blur and sharpen",
        icon: "fog",
        what: "Soft, motion and lens blur, oil paint",
        offers: &[
            filter(adjust::Kind::Blur, "Soften evenly", "fog", "soft smooth gaussian"),
            filter(adjust::Kind::Motion, "Streaks in one direction", "move", "directional speed movement"),
            filter(adjust::Kind::Radial, "Spin or zoom round the middle", "rotate", "zoom spin circular"),
            filter(adjust::Kind::Lens, "Out of focus, with bright spots", "scatter", "bokeh depth of field defocus iris"),
            filter(adjust::Kind::Smooth, "Flat patches, as if painted", "brush", "kuwahara paint smoothing painterly median"),
            filter(adjust::Kind::Sharpen, "Crisper edges", "nib", "unsharp mask"),
            filter(adjust::Kind::HighPass, "Only the fine detail, on grey", "curve", "detail sharpen texture"),
            filter(adjust::Kind::Noise, "Film grain", "sparkle", "grain film"),
        ],
    },
    Group {
        name: "Effects",
        icon: "effect",
        what: "Glow, outline, shadow, screentone",
        offers: &[
            node(Kind::Outline, "A line round a shape, or inside it", "outline", "stroke border contour pixel outline sticker"),
            node(Kind::Shadow, "A soft shadow under a shape", "duplicate", "shade cast"),
            node(Kind::RimLight, "Lit edge on the side of the light", "light", "edge light backlight inner glow bevel"),
            filter(adjust::Kind::Glow, "Bright parts shine softly", "sparkle", "bloom glare shine"),
            filter(adjust::Kind::Rays, "Beams from the bright parts", "tilt", "sun beams god rays volumetric glare"),
            filter(adjust::Kind::Stars, "A star on each bright spot", "star", "star glints glare streaks flare twinkle"),
            filter(adjust::Kind::Halftone, "Greys become dots or lines", "scatter", "manga comic print dots tone"),
            filter(adjust::Kind::Vignette, "Darker corners", "radial", "corners lens"),
            filter(adjust::Kind::Chromatic, "Red and blue edges, like a cheap lens", "separate", "colour fringes rgb split shift glitch"),
            filter(adjust::Kind::Emboss, "Grey relief, lit from one side", "layers", "relief bump bevel"),
            filter(adjust::Kind::Edges, "Dark lines where colours change", "edge", "sobel edge detect line art"),
        ],
    },
    Group {
        name: "Combine and move",
        icon: "merge",
        what: "Blend two pictures, transform, crop",
        offers: &[
            node(
                Kind::Blend,
                "One over the other, with blend modes",
                "blend",
                "merge mix composite alpha over multiply screen overlay add",
            ),
            node(Kind::Transform, "Move, scale, turn or flip", "move", "rotate mirror position"),
            node(Kind::Resize, "Larger or smaller, also pixel art", "scale", "scale upscale downscale image size"),
            node(Kind::Trim, "Cut clear edges, add space round it", "crop", "crop margin padding border"),
            node(Kind::Switch, "Choose which picture goes on", "switch", "variant choose toggle"),
            node(Kind::Layers, "A dot for each layer of a canvas", "layers", "separate layers list"),
            filter(adjust::Kind::Bend, "Bulge out or pull in", "fit", "lens bend fisheye barrel pincushion warp"),
            node(Kind::Warp, "One picture bends another", "wind", "displace warp distort ripple heat"),
        ],
    },
    Group {
        name: "Line art and repair",
        icon: "nib",
        what: "Extract lines, flat colours, fill holes",
        offers: &[
            node(
                Kind::CleanLines,
                "Lines of a scan, without the paper",
                "nib",
                "clean lines extract lines from paper scan sketch blue pencil",
            ),
            node(Kind::Flats, "Colour line art from rough strokes", "bucket", "flatting scribble flats colourise fill bucket"),
            node(Kind::Repair, "Fill a masked part from round it", "hole", "inpaint repair content aware heal smart patch remove"),
            filter(adjust::Kind::Despeckle, "Remove dust and specks", "eraser", "dust scratches denoise noise median clean"),
        ],
    },
    Group {
        name: "Make a picture",
        icon: "generate",
        what: "Solid colour, gradient, clouds, speed lines",
        offers: &[
            node(Kind::Solid, "One plain colour", "bucket", "flat fill background constant"),
            node(Kind::Gradient, "One colour into another", "opacity", "ramp fade linear radial"),
            node(Kind::Pattern, "Checks, dots, stripes or a grid", "patterns", "checker checkerboard polka tile generate"),
            pick(Kind::Generate, 0, "Soft random clouds", "fog", "noise perlin fractal smoke generate"),
            pick(Kind::Generate, 1, "Grain of drawing paper", "paper", "canvas grain generate"),
            pick(Kind::Generate, 2, "Cells, stones or scales", "scatter", "voronoi worley cellular cracks generate"),
            pick(Kind::Generate, 3, "Wavy bands, like water or wood", "wind", "water ripple wood generate"),
            pick(Kind::Generate, 4, "Manga lines to one side", "align_justify", "manga motion action generate"),
            pick(Kind::Generate, 5, "Manga lines towards the middle", "center", "manga burst radial action generate"),
        ],
    },
    Group {
        name: "Masks",
        icon: "mask",
        what: "Pick a part by colour, light or shape",
        offers: &[
            node(Kind::ColourMask, "Where a picture has one colour", "eyedropper", "colour to mask select colour range colour key chroma"),
            node(Kind::LightMask, "Shadows, middle and highlights", "light", "light to mask luminosity luma key split"),
            node(Kind::ShapeMask, "Where there is paint", "mask", "alpha transparency silhouette"),
            node(Kind::CutOut, "Show a picture only in the mask", "clip", "cut out clip set alpha stencil"),
            node(Kind::Grow, "Wider, tighter, softer or inverted", "grow", "expand contract feather blur invert dilate erode"),
            node(Kind::Combine, "Add, take away or overlap masks", "merge", "mask maths math add subtract intersect union"),
            node(Kind::Fade, "Smooth fade from shape to shape", "blend", "double edge mask fade between gradient soft shading"),
            node(Kind::Channels, "Red, green, blue and alpha apart", "separate", "separate rgb rgba colour"),
            node(Kind::JoinChannels, "Four masks into one picture", "layers", "combine rgb rgba pack colour orm"),
        ],
    },
    Group {
        name: "Palettes",
        icon: "swatches",
        what: "Palette, palette swap, fewer colours",
        offers: &[
            node(Kind::Palette, "The main colours of a picture", "swatches", "swatches colours extract"),
            node(Kind::Shades, "Steps from light to dark", "rows", "shades tints ramp"),
            node(Kind::Index, "Only a few colours, with dither", "grid", "limit palette quantise reduce colours indexed colour"),
            pick(Kind::Recolour, 2, "Each colour into one of a palette", "swap", "team colours variant swap in order recolour"),
            pick(Kind::Recolour, 0, "The nearest colour of a palette", "snap", "nearest colour limit palette recolour"),
            pick(Kind::Recolour, 1, "Dark to light, in a palette's colours", "fxlayer", "gradient map by lightness recolour"),
            filter(adjust::Kind::Dither, "A dot raster in place of smooth tones", "pixels", "bayer ordered retro"),
            node(Kind::Split, "A mask for each ink, for printing", "separate", "split inks spot riso print plates"),
        ],
    },
    Group {
        name: "Pixel art and game sprites",
        icon: "pixels",
        what: "Pixelate, sprite sheet, tiles, normal map",
        offers: &[
            filter(adjust::Kind::Pixelate, "Big square pixels", "pixels", "mosaic pixel art"),
            node(Kind::Tidy, "Remove stray pixels and corners", "tidy", "clean up jaggies pixel perfect"),
            node(Kind::Sheet, "Pack sprites on one picture", "grid", "atlas spritesheet pack frames"),
            node(Kind::Slice, "Cut a sheet into its sprites", "knife", "cut split frames unpack"),
            node(Kind::Directions, "Both ways from one drawing", "mirror_h", "directions flip mirror walk"),
            node(Kind::Tileset, "47 ground tiles from two or three", "table", "autotile blob terrain"),
            filter(adjust::Kind::Seamless, "Edges that meet when repeated", "patterns", "tile tileable seamless wrap"),
            filter(adjust::Kind::Offset, "Slide round, to see the seams", "own_pivot", "wrap scroll seam"),
            node(Kind::Repeat, "Side by side many times", "wrap_grid", "tile preview pattern"),
            node(Kind::Normals, "Lets game lights fall on a drawing", "axes", "bump height relief"),
        ],
    },
    Group {
        name: "Check and note",
        icon: "eye",
        what: "Greyscale, mirror, before and after",
        offers: &[
            node(Kind::Compare, "Two pictures with a line to drag", "columns", "compare split viewer difference"),
            pick(Kind::Check, 0, "See only light and dark", "eye", "values black and white viewer check view"),
            pick(Kind::Check, 1, "Dark, middle and light, and how much", "rows", "values notan three tones viewer check view"),
            pick(Kind::Check, 2, "Find mistakes with fresh eyes", "mirror_h", "flip mirrored viewer check view"),
            pick(Kind::Check, 3, "Squint: does it still read?", "fog", "squint blurred viewer check view"),
            node(Kind::Match, "How close the colours of pages are", "chart", "colour match consistency"),
            node(Kind::Print, "What to fix before printing", "measure", "booklet dpi bleed"),
            node(Kind::Note, "Words beside a canvas", "note", "comment text sticky"),
        ],
    },
    Group {
        name: "Export",
        icon: "export",
        what: "A picture or booklet as a file",
        offers: &[
            node(Kind::File, "Save as a file, in several sizes", "export", "save output png icon 2x"),
            node(Kind::Booklet, "All pages in one file", "booklet", "save output pdf cbz book comic"),
        ],
    },
];

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/paint/tabs/paint/nodes/offers/tests.rs"]
mod tests;
