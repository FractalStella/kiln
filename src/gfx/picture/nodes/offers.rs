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
    /// A node whose first setting is choice so and so, which names it, and its icon.
    Choice(Kind, usize, &'static str),
}

pub struct Offer {
    make: Make,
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
            Make::Kind(k) | Make::Adjust(k, _) | Make::Choice(k, ..) => k,
        }
    }
    pub fn name(&self) -> &'static str {
        match self.make {
            Make::Kind(k) => k.label(),
            Make::Adjust(_, a) => a.name(),
            Make::Choice(k, n, _) => match k.spec().sets.first() {
                Some(Set::Choice { of, .. }) => of.get(n).copied().unwrap_or(k.label()),
                _ => k.label(),
            },
        }
    }
    /// The same as on the node it makes.
    pub fn icon(&self) -> &'static str {
        match self.make {
            Make::Kind(k) => k.spec().glyph,
            Make::Adjust(_, a) => a.icon(),
            Make::Choice(_, _, icon) => icon,
        }
    }
    /// The whole explanation, for the tooltip. A choice has none: its row says it all.
    pub fn tip(&self) -> Option<&'static str> {
        match self.make {
            Make::Kind(k) => Some(k.spec().tip),
            Make::Adjust(_, a) => Some(a.tip()),
            Make::Choice(..) => None,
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
            Make::Choice(_, n, _) => node.set(0, n as f32),
        }
    }
    #[cfg(test)]
    pub(super) fn adjusts(&self) -> Option<adjust::Kind> {
        if let Make::Adjust(_, a) = self.make { Some(a) } else { None }
    }
}

/// The icon of a node named by its choice: that of the choice's row.
pub(super) fn icon_of_choice(kind: Kind, choice: usize) -> Option<&'static str> {
    let of = |o: &Offer| match o.make {
        Make::Choice(k, n, icon) if (k, n) == (kind, choice) => Some(icon),
        _ => None,
    };
    GROUPS.iter().flat_map(|g| g.offers).find_map(of)
}

const fn node(kind: Kind, what: &'static str, also: &'static str) -> Offer {
    Offer { make: Make::Kind(kind), what, also }
}
const fn filter(kind: adjust::Kind, what: &'static str, also: &'static str) -> Offer {
    Offer { make: Make::Adjust(Kind::Filter, kind), what, also }
}
const fn correct(kind: adjust::Kind, what: &'static str, also: &'static str) -> Offer {
    Offer { make: Make::Adjust(Kind::Correction, kind), what, also }
}
const fn pick(kind: Kind, choice: usize, what: &'static str, icon: &'static str, also: &'static str) -> Offer {
    Offer { make: Make::Choice(kind, choice, icon), what, also }
}

/// The menu, the most used first.
pub static GROUPS: &[Group] = &[
    Group {
        name: "Colour and light",
        icon: "sliders",
        what: "Curves, levels, gradient map",
        offers: &[
            correct(adjust::Kind::Curves, "Lighten or darken along a curve", "tones contrast brightness"),
            correct(adjust::Kind::Levels, "Set black, white and middle grey", "contrast brightness exposure gamma"),
            correct(
                adjust::Kind::HueSat,
                "Shift colours, more vivid or grey",
                "contrast hsv hsl hsb desaturate black and white greyscale colourise vibrance",
            ),
            correct(adjust::Kind::Balance, "Tint shadows, middle, highlights", "grading temperature tint"),
            correct(adjust::Kind::HueMix, "Change only the reds, blues, etc.", "selective colour hue correct hsl colour by hue"),
            correct(adjust::Kind::SplitTone, "Tint shadows and highlights apart", "duotone grading toning"),
            correct(adjust::Kind::GradientMap, "Greys become a ramp of colours", "colour ramp gradient ramp duotone tint"),
            pick(Kind::Recolour, 3, "Take the mood of another picture", "eyedropper", "transfer same mood grading recolour"),
            correct(adjust::Kind::Posterize, "Only a few steps, like cel shading", "toon steps bands"),
            correct(adjust::Kind::Threshold, "Only pure black and white", "binary one bit black and white"),
            correct(adjust::Kind::Invert, "Each colour becomes its opposite", "negative"),
        ],
    },
    Group {
        name: "Blur and sharpen",
        icon: "fog",
        what: "Soft, motion, lens blur, grain",
        offers: &[
            filter(adjust::Kind::Blur, "Soften evenly", "soft smooth gaussian"),
            filter(adjust::Kind::Motion, "Streaks in one direction", "directional speed movement"),
            filter(adjust::Kind::Radial, "Spin or zoom round the middle", "zoom spin circular"),
            filter(adjust::Kind::Lens, "Out of focus, with bright spots", "bokeh depth of field defocus iris"),
            filter(adjust::Kind::Smooth, "Flat patches, as if painted", "kuwahara paint smoothing painterly median"),
            filter(adjust::Kind::Sharpen, "Crisper edges", "unsharp mask"),
            filter(adjust::Kind::HighPass, "Only the fine detail, on grey", "detail sharpen texture"),
            filter(adjust::Kind::Noise, "Film grain", "grain film"),
        ],
    },
    Group {
        name: "Effects",
        icon: "effect",
        what: "Glow, outline, screentone",
        offers: &[
            node(Kind::Outline, "A line round a shape, or inside it", "stroke border contour pixel outline sticker"),
            node(Kind::Shadow, "A soft shadow under a shape", "shade cast"),
            node(Kind::RimLight, "Lit edge on the side of the light", "edge light backlight inner glow bevel"),
            filter(adjust::Kind::Glow, "Bright parts shine softly", "bloom glare shine"),
            filter(adjust::Kind::Rays, "Beams from the bright parts", "sun beams god rays volumetric glare"),
            filter(adjust::Kind::Stars, "A star on each bright spot", "star glints glare streaks flare twinkle"),
            filter(adjust::Kind::Halftone, "Greys become dots or lines", "manga comic print dots tone"),
            filter(adjust::Kind::Vignette, "Darker corners", "corners lens"),
            filter(adjust::Kind::Chromatic, "Red and blue edges, cheap lens", "colour fringes rgb split shift glitch"),
            filter(adjust::Kind::Emboss, "Grey relief, lit from one side", "relief bump bevel"),
            filter(adjust::Kind::Edges, "Dark lines where colours change", "sobel edge detect line art"),
        ],
    },
    Group {
        name: "Combine and move",
        icon: "merge",
        what: "Blend, transform, resize, crop",
        offers: &[
            node(Kind::Blend, "One over another, blend modes", "merge mix composite alpha over multiply screen overlay add"),
            node(Kind::Transform, "Move, scale, turn or flip", "rotate mirror position"),
            node(Kind::Resize, "Larger or smaller, also pixel art", "scale upscale downscale image size"),
            node(Kind::Trim, "Cut clear edges, or add space", "crop margin padding border"),
            node(Kind::Switch, "Choose which picture goes on", "variant choose toggle"),
            node(Kind::Layers, "A dot for each layer of a canvas", "separate layers list"),
            filter(adjust::Kind::Bend, "Bulge out or pull in", "lens bend fisheye barrel pincushion warp"),
            node(Kind::Warp, "One picture bends another", "displace warp distort ripple heat"),
        ],
    },
    Group {
        name: "Variations and logic",
        icon: "fork",
        what: "Day or night, if, numbers",
        offers: &[
            node(
                Kind::Variations,
                "Name them, and pick the one to show",
                "variants versions options enum select layer comp composition master",
            ),
            node(
                Kind::IfPicture,
                "One picture or another, or none",
                "condition conditional branch switch boolean show hide visible toggle",
            ),
            node(Kind::IfColour, "One colour or palette, or another", "condition conditional branch switch boolean if colour then red"),
            node(Kind::IfMask, "One mask or another, or none", "condition conditional branch switch boolean"),
            node(Kind::IfNumber, "One number or another", "condition conditional branch switch boolean value"),
            node(Kind::YesNo, "A tick that many nodes follow", "boolean bool true false toggle flag"),
            node(Kind::Logic, "One yes or no from several", "logic boolean all any none xor nand nor invert"),
            node(Kind::CompareNumbers, "The same, more or less", "equal greater less than condition math maths"),
            node(Kind::Number, "One number many sliders follow", "value float integer constant slider"),
            node(Kind::Maths, "Add, multiply, round and more", "math add subtract multiply divide modulo power minimum maximum average"),
            node(Kind::Random, "By chance, but it stays", "random seed noise dice variation"),
            node(Kind::Measure, "Its size, light and paint as numbers", "width height brightness average coverage statistics"),
        ],
    },
    Group {
        name: "Line art and repair",
        icon: "nib",
        what: "Extract lines, flats, fill holes",
        offers: &[
            node(Kind::CleanLines, "Lines of a scan, without paper", "clean lines extract lines from paper scan sketch blue pencil"),
            node(Kind::Flats, "Colour line art from rough strokes", "flatting scribble flats colourise fill bucket"),
            node(Kind::Repair, "Fill a masked part from round it", "inpaint repair content aware heal smart patch remove"),
            filter(adjust::Kind::Despeckle, "Remove dust and specks", "dust scratches denoise noise median clean"),
        ],
    },
    Group {
        name: "Make a picture",
        icon: "generate",
        what: "Gradient, clouds, speed lines",
        offers: &[
            node(Kind::Solid, "One plain colour", "flat fill background constant"),
            node(Kind::Gradient, "One colour into another", "ramp fade linear radial"),
            node(Kind::Pattern, "Checks, dots, stripes or a grid", "checker checkerboard polka tile generate"),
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
        what: "By colour, brightness, shape",
        offers: &[
            node(Kind::ColourMask, "Where a picture has one colour", "colour to mask select colour range colour key chroma"),
            node(Kind::LightMask, "Shadows, middle and highlights", "light to mask luminosity luma key split"),
            node(Kind::ShapeMask, "Where there is paint", "alpha transparency silhouette"),
            node(Kind::CutOut, "Show a picture only in the mask", "cut out clip set alpha stencil"),
            node(Kind::Grow, "Wider, tighter, softer or inverted", "expand contract feather blur invert dilate erode"),
            node(Kind::Combine, "Add, take away or overlap masks", "mask maths math add subtract intersect union"),
            node(Kind::Fade, "Smooth fade between two shapes", "double edge mask fade between gradient soft shading"),
            node(Kind::Channels, "Red, green, blue and alpha apart", "separate rgb rgba colour"),
            node(Kind::JoinChannels, "Four masks into one picture", "combine rgb rgba pack colour orm"),
        ],
    },
    Group {
        name: "Palettes",
        icon: "swatches",
        what: "Palette swap, fewer colours",
        offers: &[
            node(Kind::Palette, "Colours canvases and nodes share", "swatches colours extract"),
            node(Kind::Shades, "Steps from light to dark", "shades tints ramp"),
            node(Kind::Index, "Only a few colours, with dither", "limit palette quantise reduce colours indexed colour"),
            pick(Kind::Recolour, 2, "Change the colours of a picture", "swap", "team colours variant swap in order recolour"),
            pick(Kind::Recolour, 0, "The nearest colour of a palette", "snap", "nearest colour limit palette recolour"),
            pick(Kind::Recolour, 1, "Dark to light, palette colours", "fxlayer", "gradient map by lightness recolour"),
            filter(adjust::Kind::Dither, "Dots in place of smooth tones", "bayer ordered retro"),
            node(Kind::Split, "A mask for each ink, for printing", "split inks spot riso print plates"),
        ],
    },
    Group {
        name: "Pixel art and game sprites",
        icon: "pixels",
        what: "Pixelate, sheets, normal map",
        offers: &[
            filter(adjust::Kind::Pixelate, "Big square pixels", "mosaic pixel art"),
            node(Kind::Tidy, "Remove stray pixels and corners", "clean up jaggies pixel perfect"),
            node(Kind::Sheet, "Pack sprites on one picture", "atlas spritesheet pack frames"),
            node(Kind::Slice, "Cut a sheet into its sprites", "cut split frames unpack"),
            node(Kind::Directions, "Both ways from one drawing", "directions flip mirror walk"),
            node(Kind::Tileset, "47 ground tiles from two or three", "autotile blob terrain"),
            filter(adjust::Kind::Seamless, "Edges that meet when repeated", "tile tileable seamless wrap"),
            filter(adjust::Kind::Offset, "Slide round, to see the seams", "wrap scroll seam"),
            node(Kind::Repeat, "Side by side many times", "tile preview pattern"),
            node(Kind::Normals, "Lets game lights fall on a drawing", "bump height relief"),
        ],
    },
    Group {
        name: "Check and note",
        icon: "eye",
        what: "Values, silhouette, colours, info",
        offers: &[
            node(Kind::Compare, "Two pictures with a line to drag", "compare split viewer difference"),
            pick(Kind::Check, 0, "How light each colour looks", "eye", "values greyscale black and white luminance viewer check view"),
            pick(Kind::Check, 1, "How much dark, middle and light", "rows", "values notan three tones viewer check view"),
            pick(Kind::Check, 2, "Find mistakes with fresh eyes", "mirror_h", "flip mirrored viewer check view"),
            pick(Kind::Check, 3, "Squint: does it still read?", "fog", "squint blurred viewer check view"),
            pick(Kind::Check, 4, "Is the shape clear in black?", "silhouette", "shape outline readability viewer check view"),
            pick(Kind::Check, 5, "Where the colour is strongest", "saturation", "chroma vivid viewer check view"),
            node(
                Kind::ColourBlind,
                "See it as colour-blind people do",
                "colour blindness deuteranopia protanopia tritanopia accessibility",
            ),
            node(Kind::Info, "Size, print size and colours", "information dimensions resolution dpi count power of two"),
            node(Kind::Match, "How alike the colours of pages are", "colour match consistency"),
            node(Kind::Print, "What to fix before printing", "booklet dpi bleed"),
            node(Kind::Note, "Words beside a canvas", "comment text sticky"),
        ],
    },
    Group {
        name: "Export",
        icon: "export",
        what: "A picture or booklet as a file",
        offers: &[
            node(Kind::File, "Save as a file, in several sizes", "save output png icon 2x"),
            node(Kind::Booklet, "All pages in one file", "save output pdf cbz book comic"),
        ],
    },
];

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/nodes/offers/tests.rs"]
mod tests;
