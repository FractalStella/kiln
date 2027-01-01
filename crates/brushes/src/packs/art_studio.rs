//! Brushes like Krita's own defaults (Krita 5). Their sizes, pressure curves and spacing follow the settings of Krita's
//! default brushes, which are public domain (CC0, see crates/kiln/assets/credits.txt), and each stroke was compared with one
//! drawn in Krita. The tips and grains are Kiln's own. Left out: its erasers (Paint's Eraser has a brush of its own), Clone
//! (Kiln's Clone stamp) and Shapes Fill (Lasso fill).
use super::*;
use crate::deform::{GROW, MOVE, SHRINK};
use crate::engines;

/// Krita's usual size curve: hardly any width below a third of the pressure.
const WIDTH: (f32, f32) = (0.02, 2.0);

/// The brushes of this pack.
pub fn brushes() -> Vec<Make> {
    let mut all = basics();
    all.extend(lines());
    all.extend(dry());
    all.extend(wet());
    all.extend(water());
    all.extend(blenders());
    all.extend(thick());
    all.extend(shapes());
    all.extend(textures());
    all.extend(stamps());
    all
}

/// The plain ones.
fn basics() -> Vec<Make> {
    vec![
        round("Airbrush soft", AIR, 600.0, 0.0)
            .spacing(5.0)
            .flow(22.0)
            .fades(0.0, 1.4)
            .narrows()
            .note("A very wide, soft spray: pressure sets how strong"),
        round("Basic round", PAINT, 40.0, 100.0).note("Plain round marker that pressure does not change"),
        round("Basic opacity", PAINT, 40.0, 92.0).fades(0.0, 1.0).note("Press for a more solid stroke"),
        round("Basic flow", PAINT, 40.0, 80.0).spacing(6.0).flow(80.0).thins(0.01, 2.2).note("Press for more paint; it builds up"),
        round("Basic flow opacity", PAINT, 40.0, 80.0)
            .spacing(6.0)
            .fades(0.0, 1.9)
            .thins(0.1, 1.0)
            .note("Pressure sets both how much and how solid"),
        round("Basic size", PAINT, 40.0, 100.0).sized(WIDTH.0, WIDTH.1).note("Press for a wider stroke"),
        round("Basic size opacity", PAINT, 40.0, 100.0).sized(0.07, 1.2).fades(0.0, 1.0).note("Press for a wider, more solid stroke"),
        round("Basic details", PAINT, 6.0, 90.0).sized(0.05, 1.0).fades(0.0, 1.0).note("A small tip for details"),
    ]
}

/// Pencils, inks and markers.
fn lines() -> Vec<Make> {
    let pencil = |name: &str, size: f32, hard: f32| round(name, SKETCH, size, hard).spacing(10.0);
    vec![
        pencil("Pencil hard", 8.0, 15.0).opacity(48.0).flow(40.0).sized(0.5, 1.0).fades(0.02, 1.1).note("A light, soft-edged lead"),
        pencil("Pencil medium", 8.0, 30.0)
            .grain("Paper", 25.0, 60.0, TEX_SUBTRACT)
            .tooth(0.2, 1.0)
            .sized(0.35, 1.0)
            .fades(0.05, 1.0)
            .scatter(9.0)
            .by(key::SCATTER_BY, light(0.1, 1.0))
            .note("An everyday pencil that darkens with pressure"),
        pencil("Pencil large 4B", 10.0, 90.0)
            .opacity(85.0)
            .grain("Charcoal paper", 60.0, 60.0, TEX_SUBTRACT)
            .by(key::GRAIN_DEPTH_BY, light(0.7, 1.0))
            .sized(0.5, 1.0)
            .fades(0.45, 1.0)
            .note("A soft, wide lead that keeps the grain of the paper"),
        stamp("Pencil soft", SKETCH, "Graphite", 11.0)
            .spacing(10.0)
            .grain("Noise", 22.0, 80.0, TEX_SUBTRACT)
            .sized(0.12, 1.3)
            .fades(0.3, 1.0)
            .turned()
            .note("Crumbly graphite: thin when light, broad when pressed"),
        stamp("Pencil tilted", LEAN, "Graphite", 16.0)
            .spacing(6.0)
            .flat(45.0, 0.0)
            .grain("Paper", 55.0, 70.0, TEX_SUBTRACT)
            .by(key::SIZE_BY, lean(0.35, 1.0))
            .by(key::ANGLE_BY, dy(TILT, 0.0, 1.0, false))
            .fades(0.05, 1.3)
            .note("Lean the pen to shade with the side of the lead"),
        stamp("Pencil quick shade", SKETCH, "Scratches", 40.0)
            .spacing(12.0)
            .grain("Paper", 45.0, 90.0, TEX_SUBTRACT)
            .opacity(80.0)
            .fades(0.05, 1.4)
            .by(key::ANGLE_BY, Follow { jitter: 0.12, ..dy(DIR | RAND, 0.0, 1.0, false) })
            .note("Fills large areas with loose graphite"),
        round("Ink precision", INK, 3.0, 100.0)
            .spacing(6.0)
            .by(key::SIZE_BY, slow(0.5, 1.0))
            .steady(40.0)
            .note("A technical pen: one thin width, a touch thinner when quick"),
        round("Ink fineliner", INK, 5.0, 100.0)
            .spacing(6.0)
            .by(key::SIZE_BY, press_speed(0.6, 1.0))
            .steady(35.0)
            .note("A fine felt tip whose width barely moves"),
        round("Ink G pen", INK, 5.5, 100.0).spacing(5.0).sized(0.07, 1.4).steady(35.0).note("A comic nib: press for a thicker line"),
        round("Ink pen rough", INK, 8.0, 100.0)
            .spacing(9.0)
            .flat(55.0, 0.0)
            .turned()
            .set(key::ROUGH_EDGE, 45.0)
            .sized(0.1, 1.1)
            .steady(25.0)
            .note("A scratchy nib with a restless edge"),
        round("Ink brush rough", INK, 25.0, 100.0)
            .spacing(10.0)
            .set(key::ROUGH_EDGE, 55.0)
            .set(key::SPECKLE, 35.0)
            .sized(0.08, 1.2)
            .steady(25.0)
            .note("An ink brush with a dry, ragged edge"),
        stamp("Ink sumi-e", INK, "Ripples", 64.0)
            .spacing(13.0)
            .follow()
            .scatter(12.0)
            .sized(0.08, 1.8)
            .steady(20.0)
            .note("Loose hairs that break into dashes as you press"),
        round("Marker chisel smooth", LEAN, 14.0, 93.0)
            .spacing(4.0)
            .flat(40.0, 0.0)
            .by(key::ANGLE_BY, dy(TILT, 0.0, 1.0, false))
            .by(key::ROUNDNESS_BY, lean(0.6, 1.0))
            .fades(0.0, 1.0)
            .note("A chisel tip that turns with the way the pen leans"),
        round("Marker details", MARKER, 17.0, 80.0).sized(0.4, 0.8).fades(0.0, 1.0).note("A small marker: pressure for width and strength"),
        round("Marker dry", MARKER, 35.0, 90.0)
            .spacing(4.0)
            .flat(50.0, 90.0)
            .set(key::TIP_DENSITY, 80.0)
            .grain("Noise", 20.0, 100.0, TEX_SUBTRACT)
            .tooth(0.4, 1.0)
            .fades(0.0, 2.2)
            .note("A flat marker that is running out"),
    ]
}

/// Bristles, dry brushes, chalk and charcoal.
fn dry() -> Vec<Make> {
    let charcoal = |name: &str, size: f32| {
        round(name, CHALK, size, 75.0)
            .flat(80.0, -50.0)
            .grain("Charcoal paper", 100.0, 100.0, TEX_SUBTRACT)
            .set(key::GRAIN_CONTRAST, 35.0)
            .tooth(0.05, 0.9)
            .set(key::SPECKLE, 15.0)
            .sized(0.5, 1.0)
            .fades(0.15, 1.0)
    };
    vec![
        round("Bristles details", PAINT, 16.0, 100.0)
            .hairs(18.0, 34.0, 60.0)
            .flat(30.0, 90.0)
            .sized(0.12, 1.2)
            .fades(0.45, 0.8)
            .follow()
            .note("A few stiff hairs for small streaky marks"),
        round("Bristles flat rough", PAINT, 34.0, 100.0)
            .hairs(22.0, 18.0, 90.0)
            .spacing(3.0)
            .flat(12.0, 90.0)
            .sized(0.05, 1.0)
            .fades(0.05, 1.3)
            .follow()
            .note("A worn flat brush with gaps between its hairs"),
        round("Bristles large smooth", PAINT, 80.0, 100.0)
            .hairs(170.0, 12.0, 22.0)
            .sized(0.77, 1.0)
            .fades(0.02, 1.4)
            .follow()
            .note("A big soft brush that covers smoothly, frayed at the ends"),
        round("Bristles glaze", PAINT, 38.0, 100.0)
            .hairs(110.0, 13.0, 25.0)
            .fades(0.0, 1.8)
            .follow()
            .note("Thin layers of colour with the marks of the hairs"),
        round("Bristles flat", PAINT, 40.0, 25.0)
            .flat(35.0, 90.0)
            .spacing(6.0)
            .sized(0.35, 0.8)
            .fades(0.1, 0.8)
            .follow()
            .note("A soft flat brush that blurs at the sides"),
        stamp("Charcoal rock soft", CHALK, "Broken chalk", 62.0)
            .spacing(9.0)
            .by(key::SIZE_BY, press_random(0.78, 1.0, 0.1))
            .by(key::ANGLE_BY, random(0.2))
            .fades(0.02, 1.2)
            .note("The side of a rock of charcoal, broken at the edges"),
        stamp("Dry roller", PAINT, "Worn square", 76.0)
            .spacing(10.0)
            .grain("Watercolour paper", 35.0, 120.0, TEX_SUBTRACT)
            .opacity(92.0)
            .sized(0.5, 1.0)
            .fades(0.05, 1.0)
            .follow()
            .note("A paint roller with an even, spongy texture"),
        stamp("Dry bristles", PAINT, "Scratches", 110.0)
            .spacing(9.0)
            .grain("Charcoal paper", 55.0, 130.0, TEX_SUBTRACT)
            .tooth(0.6, 1.0)
            .sized(0.71, 1.0)
            .fades(0.15, 1.0)
            .flow(85.0)
            .follow()
            .note("A big dry brush dragged over canvas"),
        stamp("Dry bristles eroded", PAINT, "Broken chalk", 84.0)
            .spacing(9.0)
            .grain("Stipple", 100.0, 230.0, TEX_SUBTRACT)
            .on(key::GRAIN_INVERT)
            .set(key::GRAIN_CONTRAST, 100.0)
            .tooth(0.0, 0.9)
            .by(key::ANGLE_BY, Follow { jitter: 0.15, ..dy(DIR | RAND, 0.0, 1.0, false) })
            .fades(0.02, 1.4)
            .note("Dry paint with holes torn through it"),
        round("Dry brushing", PAINT, 38.0, 100.0)
            .hairs(70.0, 6.0, 60.0)
            .grain("Rough", 90.0, 60.0, TEX_SUBTRACT)
            .tooth(0.02, 0.7)
            .fades(0.0, 1.8)
            .follow()
            .note("Almost no paint: only a firm press covers"),
        stamp("Dry textured creases", PAINT, "Broken chalk", 90.0)
            .spacing(5.0)
            .grain("Blotches", 85.0, 45.0, TEX_SUBTRACT)
            .set(key::GRAIN_CONTRAST, 30.0)
            .tooth(0.05, 0.8)
            .fades(0.05, 1.6)
            .by(key::ANGLE_BY, Follow { jitter: 0.12, ..dy(DIR | RAND, 0.0, 1.0, false) })
            .note("Dry paint that catches on creased paper"),
        stamp("Chalk details", CHALK, "Worn square", 42.0)
            .spacing(5.0)
            .grain("Charcoal paper", 100.0, 150.0, TEX_SUBTRACT)
            .set(key::GRAIN_CONTRAST, 40.0)
            .tooth(0.0, 0.8)
            .sized(0.24, 1.0)
            .fades(0.35, 1.0)
            .note("A small chalk: grainy when light, solid when pressed"),
        stamp("Chalk grainy", CHALK, "Pitted", 90.0)
            .spacing(12.0)
            .grain("Noise", 25.0, 70.0, TEX_SUBTRACT)
            .fades(0.1, 1.0)
            .turned()
            .note("Rough, crumbly chalk that never fills in"),
        stamp("Chalk soft", CHALK, "Worn square", 100.0)
            .spacing(6.0)
            .grain("Charcoal paper", 100.0, 160.0, TEX_SUBTRACT)
            .set(key::GRAIN_CONTRAST, 30.0)
            .tooth(0.0, 0.9)
            .fades(0.2, 1.0)
            .note("Soft chalk on grained paper; press to fill the grain"),
        charcoal("Charcoal pencil thin", 6.0).note("A thin charcoal pencil"),
        charcoal("Charcoal pencil medium", 12.0).note("A charcoal pencil for shading lines"),
        charcoal("Charcoal pencil large", 30.0).note("A thick, dusty charcoal pencil"),
    ]
}

/// Those with wet paint.
fn wet() -> Vec<Make> {
    vec![
        round("Wet bristles", WET, 88.0, 100.0)
            .hairs(190.0, 6.5, 40.0)
            .wet(100.0, 90.0)
            .blends_light(0.0, 2.6)
            .fades(0.0, 0.6)
            .flat(85.0, 0.0)
            .follow()
            .note("Big hairs that drag wet paint; press for your own colour"),
        round("Wet bristles rough", WET, 72.0, 100.0)
            .hairs(80.0, 5.0, 75.0)
            .wet(100.0, 85.0)
            .blends_light(0.0, 2.2)
            .grain("Canvas", 25.0, 160.0, TEX_SUBTRACT)
            .tooth(0.4, 1.0)
            .sized(0.67, 1.0)
            .fades(0.1, 1.4)
            .follow()
            .note("Separate hairs that leave gaps in the wet paint"),
        round("Wet circle", WET, 40.0, 95.0)
            .spacing(5.0)
            .wet(100.0, 85.0)
            .blends_light(0.0, 2.4)
            .fades(0.0, 1.0)
            .note("Round and wet: light blends, firm paints"),
        round("Wet knife", WET, 72.0, 83.0)
            .spacing(6.0)
            .flat(18.0, 90.0)
            .wet(80.0, 88.0)
            .grain("Noise", 12.0, 100.0, TEX_SUBTRACT)
            .sized(0.49, 1.0)
            .by(key::ANGLE_BY, dy(TILT, 0.0, 1.0, false))
            .fades(0.02, 1.1)
            .note("A blade that spreads the paint and turns with the pen"),
        round("Wet paint", WET, 46.0, 45.0)
            .spacing(6.0)
            .wet(75.0, 80.0)
            .by(key::WET_LOAD_BY, press(0.06, 1.0))
            .opacity(92.0)
            .sized(0.7, 0.4)
            .fades(0.08, 1.0)
            .note("Soft, wet paint that mixes with what is under it"),
        round("Wet paint details", WET, 14.0, 60.0)
            .spacing(5.0)
            .wet(85.0, 80.0)
            .by(key::WET_LOAD_BY, press(0.06, 1.0))
            .sized(0.12, 1.0)
            .fades(0.2, 0.9)
            .note("Wet paint from a small tip, for details"),
        round("Wet smear", WET, 62.0, 85.0)
            .spacing(6.0)
            .wet(100.0, 90.0)
            .blends_light(0.0, 2.0)
            .sized(0.01, 1.1)
            .fades(0.0, 1.6)
            .note("Light pressure smears, more pressure paints"),
        round("Wet textured soft", WET, 54.0, 100.0)
            .hairs(45.0, 12.0, 60.0)
            .wet(75.0, 80.0)
            .by(key::WET_LOAD_BY, press(0.06, 1.0))
            .opacity(90.0)
            .sized(0.7, 0.4)
            .fades(0.08, 1.0)
            .follow()
            .note("Wet paint with soft streaks from the hairs"),
    ]
}

/// Its watercolours.
fn water() -> Vec<Make> {
    let line = |name: &str, size: f32| {
        stamp(name, WATER, "Ink blob", size)
            .spacing(25.0)
            .grain("Watercolour paper", 90.0, 90.0, TEX_SUBTRACT)
            .set(key::ROUGH_EDGE, 70.0)
            .turned()
    };
    let wash = |name: &str, size: f32| round(name, WATER, size, 70.0).spacing(12.0).set(key::GRANULATE, 35.0).set(key::ROUGH_EDGE, 30.0);
    vec![
        line("Water lines dry", 13.0)
            .opacity(45.0)
            .set(key::GRAIN_CONTRAST, 60.0)
            .by(key::SIZE_BY, press_random(0.2, 1.2, 0.5))
            .fades(0.5, 1.0)
            .tooth(0.75, 1.0)
            .note("Broken, nearly dry watercolour lines"),
        line("Water lines wet", 18.0)
            .opacity(45.0)
            .set(key::GRAIN_CONTRAST, 35.0)
            .by(key::SIZE_BY, press_random(0.15, 1.2, 0.5))
            .tooth(0.4, 1.0)
            .pooled(3.0, 20.0, 40.0)
            .note("Watery lines that puddle as you press"),
        stamp("Water lines wet pattern", WATER, "Sponge", 80.0)
            .spacing(9.0)
            .grain("Watercolour paper", 85.0, 130.0, TEX_SUBTRACT)
            .opacity(75.0)
            .by(key::SIZE_BY, press_random(0.04, 2.0, 0.25))
            .turned()
            .note("Wet strokes with the pattern of rough paper"),
        round("Water round fringe", WATER, 105.0, 97.0)
            .spacing(9.0)
            .flow(7.0)
            .opacity(65.0)
            .by(key::SIZE_BY, press(0.1, 1.2))
            .thins(0.25, 1.0)
            .pooled(3.0, 15.0, 50.0)
            .note("A round wash with a thin dark fringe"),
        wash("Water round grain", 86.0)
            .flow(12.0)
            .opacity(75.0)
            .sized(0.08, 1.1)
            .fades(0.4, 1.0)
            .grain("Watercolour paper", 45.0, 100.0, TEX_SUBTRACT)
            .note("A round wash that settles in the paper"),
        round("Water round grunge", WATER, 105.0, 92.0)
            .spacing(10.0)
            .set(key::ROUGH_EDGE, 35.0)
            .grain("Stipple", 25.0, 260.0, TEX_SUBTRACT)
            .on(key::GRAIN_INVERT)
            .set(key::GRANULATE, 60.0)
            .flow(75.0)
            .opacity(65.0)
            .sized(0.4, 1.0)
            .fades(0.3, 1.0)
            .note("A wash with blooms and splashes in it"),
        wash("Water flat big grain", 60.0)
            .flat(35.0, 0.0)
            .opacity(85.0)
            .by(key::ANGLE_BY, dy(TILT, 0.0, 1.0, false))
            .grain("Blotches", 42.0, 30.0, TEX_SUBTRACT)
            .sized(0.15, 1.0)
            .fades(0.6, 1.0)
            .note("A flat wash with coarse grain; turns with the pen"),
        wash("Water flat decay", 60.0)
            .flat(35.0, 0.0)
            .opacity(32.0)
            .by(key::ANGLE_BY, dy(TILT, 0.0, 1.0, false))
            .grain("Blotches", 45.0, 40.0, TEX_SUBTRACT)
            .sized(0.15, 1.0)
            .pooled(3.0, 25.0, 45.0)
            .note("A pale, drying wash with uneven patches"),
        round("Water blobs", WATER, 26.0, 45.0)
            .spacing(35.0)
            .opacity(55.0)
            .scatter(120.0)
            .set(key::COUNT, 2.0)
            .by(key::SIZE_BY, random(0.95))
            .by(key::OPACITY_BY, random(0.85))
            .note("Round drops of water colour of every size"),
        stamp("Water splats", WATER, "Drops", 110.0)
            .spacing(24.0)
            .opacity(75.0)
            .scatter(100.0)
            .set(key::COUNT, 2.0)
            .by(key::SIZE_BY, random(0.75))
            .by(key::OPACITY_BY, random(0.75))
            .by(key::ROUNDNESS_BY, random(0.6))
            .turned()
            .note("Flicked drops, some stretched by the throw"),
        stamp("Water spread", WATER, "Cloud", 110.0)
            .spacing(12.0)
            .flow(20.0)
            .opacity(35.0)
            .scatter(25.0)
            .by(key::SIZE_BY, press_random(0.35, 1.0, 0.3))
            .grain("Watercolour paper", 45.0, 110.0, TEX_SUBTRACT)
            .turned()
            .note("Pale water that spreads round the line"),
        stamp("Water spread pattern", WATER, "Cloud", 190.0)
            .spacing(12.0)
            .flow(20.0)
            .opacity(35.0)
            .scatter(30.0)
            .grain("Linen", 60.0, 120.0, TEX_SUBTRACT)
            .turned()
            .note("Pale water that shows the weave of the paper"),
        stamp("Water spread wide", WATER, "Cloud", 260.0)
            .spacing(10.0)
            .flow(12.0)
            .opacity(40.0)
            .scatter(25.0)
            .by(key::SIZE_BY, press_random(0.45, 1.0, 0.25))
            .turned()
            .note("A huge pale wash for skies and backgrounds"),
        stamp("Water pattern", WATER, "Sponge", 80.0)
            .spacing(14.0)
            .smears(75.0, 45.0)
            .grain("Rough", 80.0, 80.0, TEX_SUBTRACT)
            .fades(0.2, 1.0)
            .turned()
            .note("Clear water: lifts and moves the colour already there"),
        round("Watercolour fringe", WATER, 56.0, 100.0)
            .spacing(9.0)
            .flat(19.0, 0.0)
            .turned()
            .wet(80.0, 80.0)
            .by(key::WET_LOAD_BY, press(0.1, 1.0))
            .fades(0.02, 1.4)
            .note("Spiky, crossing strokes that mix with the paint below"),
        stamp("Watercolour texture", WATER, "Bloom", 150.0)
            .spacing(45.0)
            .opacity(65.0)
            .scatter(35.0)
            .by(key::SIZE_BY, press_random(0.52, 1.0, 0.3))
            .fades(0.45, 1.0)
            .turned()
            .note("Dried puddles with dark rims"),
        round("Waterpaint hard edges", WATER, 92.0, 97.0)
            .spacing(9.0)
            .set(key::ROUGH_EDGE, 18.0)
            .sized(0.02, 1.0)
            .opacity(75.0)
            .grain("Blotches", 45.0, 120.0, TEX_SUBTRACT)
            .pooled(3.0, 18.0, 45.0)
            .note("A flat wash with a crisp edge and cloudy inside"),
        round("Waterpaint soft edges", WATER, 92.0, 90.0)
            .spacing(6.0)
            .set(key::ROUGH_EDGE, 8.0)
            .sized(0.03, 1.0)
            .fades(0.5, 1.0)
            .pooled(12.0, 98.0, 10.0)
            .note("Clear in the middle: the pigment ran to the rim"),
    ]
}

/// Blenders, adjusting brushes, distortion and filters.
fn blenders() -> Vec<Make> {
    let adjust = |name: &str, blend: f32| round(name, EFFECT, 600.0, 0.0).spacing(5.0).flow(30.0).set(key::BLEND, blend).fades(0.0, 1.4);
    let push = |name: &str, how: usize, amount: f32| round(name, WET, 120.0, 30.0).spacing(5.0).deforms(how, amount);
    vec![
        round("Blender basic", WET, 46.0, 40.0)
            .spacing(6.0)
            .smears(70.0, 25.0)
            .set(key::SMEAR_MODE, 1.0)
            .thins(0.05, 1.2)
            .note("Melts colours into each other"),
        round("Blender blur", WET, 58.0, 30.0).spacing(5.0).smears(85.0, 60.0).thins(0.05, 1.0).note("Blurs and pulls the paint at once"),
        round("Blender knife edge", WET, 58.0, 100.0)
            .flat(20.0, 0.0)
            .follow()
            .spacing(5.0)
            .smears(99.0, 0.0)
            .thins(0.1, 0.5)
            .note("A thin blade that cuts one colour far into the next"),
        round("Blender pixelize", WET, 60.0, 100.0).filters(FILTER_PIXELATE, 25.0).note("Turns the picture under it into blocks"),
        stamp("Blender rake", WET, "Rake", 56.0)
            .set(key::ANGLE, 90.0)
            .follow()
            .spacing(4.0)
            .smears(98.0, 0.0)
            .thins(0.3, 0.6)
            .sized(0.4, 1.0)
            .note("Combs colours together in fine lines"),
        round("Blender smear", WET, 48.0, 95.0)
            .spacing(5.0)
            .smears(96.0, 15.0)
            .thins(0.03, 1.5)
            .note("Pushes the paint along like a finger"),
        stamp("Blender textured soft", WET, "Scratches", 48.0)
            .spacing(5.0)
            .smears(90.0, 15.0)
            .thins(0.05, 1.4)
            .follow()
            .note("Blends with the marks of soft hairs"),
        adjust("Adjust colour", BLEND_COLOUR).note("Tints what is there; light and dark stay"),
        adjust("Adjust dodge", BLEND_DODGE).note("Makes colours glow; best with a dark colour"),
        adjust("Adjust lighten", BLEND_LIGHTEN).note("Changes only what is darker than the colour"),
        adjust("Adjust multiply", BLEND_MULTIPLY).note("Darkens softly, for shadows"),
        adjust("Adjust overlay burn", BLEND_OVERLAY).note("More contrast and richer colour"),
        push("Distort grow", GROW, 35.0).fades(0.0, 1.3).note("Swells the picture under the brush"),
        push("Distort shrink", SHRINK, 35.0).fades(0.0, 1.3).note("Pinches the picture under the brush"),
        push("Distort move", MOVE, 15.0).note("Pushes the picture along the stroke"),
        round("Filter blur", WET, 60.0, 20.0).filters(FILTER_BLUR, 15.0).note("Softens what it passes over"),
        round("Filter sharpen", WET, 60.0, 20.0).opacity(73.0).filters(FILTER_SHARPEN, 40.0).note("Sharpens what it passes over"),
    ]
}
/// Places in the list of filters (`settings::TABLE`).
const FILTER_BLUR: f32 = 0.0;
const FILTER_SHARPEN: f32 = 3.0;
const FILTER_PIXELATE: f32 = 5.0;

/// Paint thick enough to catch the light.
fn thick() -> Vec<Make> {
    let thick = |m: Make, height: f32| m.set(key::IMPASTO, height).follow();
    vec![
        thick(round("Thick dry", PAINT, 100.0, 100.0), 12.0)
            .hairs(120.0, 6.0, 40.0)
            .flat(14.0, 90.0)
            .grain("Coarse canvas", 65.0, 80.0, TEX_SUBTRACT)
            .tooth(0.25, 1.0)
            .fades(0.05, 1.3)
            .note("Thick paint dragged dry over canvas"),
        thick(round("Thick paint", PAINT, 82.0, 100.0), 40.0)
            .hairs(180.0, 11.0, 25.0)
            .grain("Charcoal paper", 85.0, 110.0, TEX_SUBTRACT)
            .tooth(0.05, 0.6)
            .sized(0.45, 1.0)
            .fades(0.25, 0.8)
            .note("A loaded brush: a solid body with ridges"),
        thick(stamp("Thick rake", PAINT, "Strands", 56.0), 45.0)
            .spacing(5.0)
            .sized(0.75, 1.0)
            .fades(0.05, 1.3)
            .note("Separate ridges, like a comb through thick paint"),
        thick(round("Impasto", PAINT, 120.0, 100.0), 55.0)
            .hairs(180.0, 9.0, 40.0)
            .wet(100.0, 92.0)
            .grain("Coarse canvas", 25.0, 120.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .fades(0.3, 0.8)
            .varied(0.0, 0.0, 6.0)
            .note("Heavy strokes that stand up from the canvas"),
        thick(round("Impasto details", PAINT, 60.0, 100.0), 60.0)
            .hairs(150.0, 9.0, 35.0)
            .wet(100.0, 92.0)
            .sized(0.5, 1.0)
            .fades(0.35, 0.8)
            .varied(0.0, 0.0, 6.0)
            .note("Smaller heavy strokes for the last touches"),
        thick(stamp("Rock", EFFECT, "Worn square", 100.0), 60.0)
            .spacing(7.0)
            .grain("Creases", 22.0, 90.0, TEX_SUBTRACT)
            .fades(0.3, 0.8)
            .note("Carves lit, stony ground"),
    ]
}

/// Those that draw shapes and lines.
fn shapes() -> Vec<Make> {
    let shape = |name: &str, tip: &str, spacing: f32| {
        stamp(name, EFFECT, tip, 170.0).spacing(spacing).by(key::SIZE_BY, press_random(0.27, 1.0, 0.35)).fades(0.05, 1.3).turned()
    };
    vec![
        shape("Shapes mecha", "Machine parts", 22.0).note("Machine parts for robots and gadgets"),
        shape("Shapes rounded", "Blobs", 28.0).note("Round limbs: a start for creatures"),
        shape("Shapes spikes", "Claws", 41.0).note("Claws and thorns: a start for monsters"),
        stamp("Shapes square", EFFECT, "Square", 62.0)
            .spacing(13.0)
            .scatter(55.0)
            .by(key::SIZE_BY, press_random(0.5, 1.0, 0.6))
            .by(key::ROUNDNESS_BY, random(0.75))
            .fades(0.1, 1.0)
            .varied(0.0, 0.0, 3.0)
            .note("Loose blocks: a start for cities and rocks"),
        pixel("Pixel art", INK).note("One hard pixel, never blurred"),
        round("Pixel art dithering", INK, 12.0, 100.0)
            .paints(Paints::Dither)
            .set(key::SHARPNESS, 50.0)
            .sized(0.05, 1.0)
            .steady(0.0)
            .note("Lays the two colours in a checker pattern"),
        round("Pixel art fill", INK, 32.0, 100.0)
            .set(key::SHARPNESS, 50.0)
            .sized(0.07, 1.0)
            .steady(0.0)
            .note("A hard-edged tip for filling"),
    ]
}

/// Experiments, screentones and textures.
fn textures() -> Vec<Make> {
    let scattered = |name: &str, tip: &str, size: f32, spacing: f32| stamp(name, EFFECT, tip, size).spacing(spacing).turned();
    vec![
        round("Webs", EFFECT, 10.0, 100.0)
            .engine(engines::PARTICLES)
            .set(key::PARTICLE_COUNT, 28.0)
            .set(key::PARTICLE_WEIGHT, 15.0)
            .set(key::PARTICLE_MOVES, 8.0)
            .set(key::PARTICLE_SIDEWAYS, 100.0)
            .set(key::PARTICLE_UP_DOWN, 100.0)
            .set(key::PARTICLE_GRAVITY, 9.0)
            .note("Fine threads that swing after the pen"),
        round("Sketching chrome thin", SKETCH, 60.0, 100.0)
            .engine(engines::SKETCH)
            .flow(35.0)
            .set(key::SKETCH_WIDTH, 1.0)
            .set(key::SKETCH_DENSITY, 60.0)
            .off(key::SKETCH_NEAR_MORE)
            .off(key::SKETCH_NEAR_DARKER)
            .on(key::SKETCH_RANDOM_COLOUR)
            .by(key::OPACITY_BY, press(0.2, 1.0))
            .note("Thin threads in random colours join nearby lines"),
        round("Sketching chrome large", SKETCH, 60.0, 100.0)
            .engine(engines::SKETCH)
            .flow(45.0)
            .set(key::SKETCH_WIDTH, 4.0)
            .set(key::SKETCH_DENSITY, 45.0)
            .off(key::SKETCH_NEAR_MORE)
            .fades(0.05, 1.3)
            .note("Thick threads join nearby lines, darker when close"),
        round("Sketching leaky", SKETCH, 40.0, 100.0)
            .engine(engines::CURVE)
            .spacing(12.0)
            .set(key::CURVE_WIDTH, 4.0)
            .set(key::CURVE_HISTORY, 12.0)
            .set(key::CURVE_REACH, 300.0)
            .set(key::CURVE_OPACITY, 100.0)
            .note("Lines that cut corners and pool where the pen turns"),
        round("Impressionism", PAINT, 58.0, 92.0)
            .spacing(9.0)
            .flat(24.0, 0.0)
            .set(key::ROUGH_EDGE, 45.0)
            .scatter(110.0)
            .set(key::COUNT, 2.0)
            .follow()
            .by(key::SIZE_BY, random(0.4))
            .varied(2.0, 8.0, 12.0)
            .note("Many short dabs, each a slightly different shade"),
        round("Pointillism", PAINT, 60.0, 100.0)
            .spacing(80.0)
            .sprays(8.0, 36.0, 40.0)
            .by(key::SPRAY_SIZE_BY, random(0.8))
            .varied(8.0, 35.0, 30.0)
            .note("Clusters of round dots in different shades"),
        round("Normal map", EFFECT, 78.0, 86.0)
            .engine(engines::NORMAL)
            .set(key::NORMAL_FROM, 1.0)
            .sized(0.05, 1.0)
            .fades(0.1, 1.0)
            .note("Paints the way a surface faces, from how the pen leans"),
        stamp("Screentone moire", EFFECT, "Hatch lines", 95.0)
            .spacing(38.0)
            .turned()
            .fades(0.05, 1.3)
            .note("Patches of lines at crossing angles; press for darker ones"),
        round("Screentone pressure", EFFECT, 55.0, 60.0)
            .grain("Halftone", 100.0, 130.0, TEX_SUBTRACT)
            .set(key::GRAIN_CONTRAST, 20.0)
            .set(key::GRAIN_BRIGHTNESS, -20.0)
            .flow(70.0)
            .thins(0.03, 1.5)
            .note("Comic dots that grow as you press"),
        round("Screentones regular", EFFECT, 40.0, 100.0)
            .grain("Screentone", 100.0, 80.0, TEX_SUBTRACT)
            .set(key::GRAIN_CONTRAST, 100.0)
            .set(key::GRAIN_BRIGHTNESS, -85.0)
            .sized(WIDTH.0, WIDTH.1)
            .note("Comic dots of one size"),
        scattered("Texture big", "Pitted", 230.0, 22.0)
            .grain("Blotches", 20.0, 120.0, TEX_SUBTRACT)
            .flow(90.0)
            .fades(0.4, 1.0)
            .note("Breaks up a large flat area"),
        scattered("Texture crackles", "Crackle", 220.0, 55.0).sized(0.6, 1.0).fades(0.5, 1.0).note("Cracked paint, stone and dry earth"),
        stamp("Texture hair", EFFECT, "Strands", 44.0)
            .spacing(4.0)
            .follow()
            .sized(0.49, 1.0)
            .fades(0.05, 0.9)
            .note("Five strands of hair at once"),
        scattered("Texture large splat", "Debris", 130.0, 14.0)
            .scatter(35.0)
            .by(key::OPACITY_BY, press_random(0.2, 1.0, 0.6))
            .note("Heavy splashes on top of each other"),
        scattered("Texture noise", "Scribble", 95.0, 9.0).flow(90.0).fades(0.3, 1.0).note("Loose scribbles that build up"),
        stamp("Texture random particles", EFFECT, "Debris", 62.0)
            .spacing(45.0)
            .by(key::SIZE_BY, press_random(0.38, 1.0, 0.3))
            .by(key::ANGLE_BY, random(0.5))
            .fades(0.55, 1.0)
            .note("Pebbles and dirt along the line"),
        round("Texture reptile", EFFECT, 96.0, 50.0)
            .grain("Scale skin", 100.0, 100.0, TEX_SUBTRACT)
            .set(key::GRAIN_CONTRAST, 80.0)
            .by(key::GRAIN_DEPTH_BY, light(0.6, 1.0))
            .fades(0.2, 1.0)
            .note("Scales fixed to the canvas: go over them to darken"),
        stamp("Texture snow pile", EFFECT, "Dapples", 76.0)
            .spacing(22.0)
            .turned()
            .flow(60.0)
            .sized(0.8, 1.0)
            .fades(0.75, 1.0)
            .note("Soft lumps for snow, foam and bushes"),
        scattered("Texture spines", "Spines", 120.0, 32.0)
            .scatter(35.0)
            .by(key::OPACITY_BY, press_random(0.05, 1.3, 0.6))
            .note("Tangled thorns and dry branches"),
        scattered("Texture splat", "Drops", 70.0, 40.0)
            .scatter(110.0)
            .by(key::SIZE_BY, random(0.8))
            .by(key::OPACITY_BY, press_random(0.05, 1.0, 0.3))
            .note("A few round specks of paint"),
        scattered("Texture spray", "Drops", 80.0, 12.0)
            .scatter(105.0)
            .set(key::COUNT, 2.0)
            .by(key::SIZE_BY, random(0.85))
            .by(key::OPACITY_BY, press_random(0.25, 1.0, 0.75))
            .note("Paint flicked from a brush, fine and coarse"),
        round("Texture starfield", EFFECT, 250.0, 0.0)
            .spacing(20.0)
            .sprays(2.0, 4.0, 40.0)
            .by(key::SPRAY_SIZE_BY, random(0.85))
            .set(key::BLEND, BLEND_ADD)
            .by(key::OPACITY_BY, press_random(0.3, 1.0, 0.7))
            .note("Tiny lights; use a bright colour on dark"),
        stamp("Texture wood fibre", EFFECT, "Rake", 78.0)
            .set(key::ANGLE, 90.0)
            .spacing(3.0)
            .grain("Noise", 35.0, 100.0, TEX_SUBTRACT)
            .fades(0.05, 1.2)
            .follow()
            .note("Long fibres along the line"),
    ]
}

/// Those that stamp pictures.
fn stamps() -> Vec<Make> {
    let row = |name: &str, tip: &str, size: f32, spacing: f32| stamp(name, EFFECT, tip, size).spacing(spacing).sized(0.55, 1.0);
    vec![
        stamp("Stamp bokeh", EFFECT, "Bubble", 230.0)
            .spacing(48.0)
            .scatter(70.0)
            .by(key::SIZE_BY, press_random(0.3, 1.0, 0.75))
            .opacity(75.0)
            .fades(0.05, 1.5)
            .note("Out-of-focus lights"),
        row("Stamp floor", "Scratches", 140.0, 16.0)
            .set(key::ROUNDNESS, 55.0)
            .scatter(40.0)
            .by(key::OPACITY_BY, press_random(0.2, 1.0, 0.6))
            .note("Uneven ground seen from the side"),
        row("Stamp grass", "Grass", 105.0, 45.0)
            .by(key::ANGLE_BY, random(0.08))
            .by(key::SIZE_BY, press_random(0.5, 1.0, 0.3))
            .fades(0.2, 1.0)
            .note("Tufts of tall grass"),
        row("Stamp grass patch", "Grass", 95.0, 14.0)
            .set(key::ROUNDNESS, 70.0)
            .flow(45.0)
            .by(key::SIZE_BY, press_random(0.45, 1.0, 0.45))
            .fades(0.3, 1.0)
            .note("A soft strip of lawn"),
        stamp("Stamp hearts", EFFECT, "Heart", 70.0)
            .spacing(70.0)
            .scatter(150.0)
            .by(key::SIZE_BY, random(0.8))
            .by(key::ANGLE_BY, random(0.12))
            .by(key::OPACITY_BY, random(0.6))
            .varied(8.0, 30.0, 20.0)
            .note("Hearts of every size"),
        stamp("Stamp lace hearts", EFFECT, "Lace heart", 90.0)
            .spacing(80.0)
            .scatter(120.0)
            .by(key::SIZE_BY, random(0.6))
            .by(key::ANGLE_BY, random(0.12))
            .by(key::OPACITY_BY, random(0.6))
            .varied(8.0, 30.0, 20.0)
            .note("Open, scrolled hearts"),
        row("Stamp herbals", "Fern", 130.0, 42.0)
            .by(key::SIZE_BY, press_random(0.55, 1.0, 0.2))
            .fades(0.35, 1.0)
            .note("Curling ferns on the ground"),
        stamp("Stamp leaves", EFFECT, "Ivy leaf", 40.0)
            .spacing(24.0)
            .scatter(75.0)
            .set(key::COUNT, 2.0)
            .by(key::SIZE_BY, random(0.3))
            .fades(0.3, 0.9)
            .varied(1.0, 6.0, 10.0)
            .turned()
            .note("A dense wall of ivy"),
        row("Stamp mountains", "Ridge", 210.0, 30.0)
            .scatter(40.0)
            .by(key::ANGLE_BY, random(0.06))
            .by(key::SIZE_BY, press_random(0.4, 1.0, 0.4))
            .opacity(55.0)
            .fades(0.35, 1.0)
            .note("Far, hazy ridges"),
        stamp("Stamp bubbles", EFFECT, "Dotted ring", 80.0)
            .spacing(110.0)
            .scatter(120.0)
            .by(key::SIZE_BY, random(0.8))
            .by(key::OPACITY_BY, random(0.8))
            .turned()
            .note("Dotted bubbles, as in romance comics"),
        stamp("Stamp sparkles", EFFECT, "Sparkle", 120.0)
            .spacing(80.0)
            .by(key::SIZE_BY, press_random(0.4, 1.0, 0.5))
            .flow(90.0)
            .note("Four-pointed glints"),
        row("Stamp stylised tree", "Dapples", 72.0, 16.0)
            .scatter(18.0)
            .set(key::SHARPNESS, 45.0)
            .set(key::SHARP_SOFTEN, 10.0)
            .by(key::SIZE_BY, press_random(0.6, 1.0, 0.5))
            .fades(0.3, 1.0)
            .varied(0.0, 0.0, 8.0)
            .turned()
            .note("Round tufts for a drawn treetop"),
        stamp("Stamp vegetal", EFFECT, "Petal", 48.0)
            .spacing(22.0)
            .scatter(35.0)
            .by(key::ANGLE_BY, random(0.3))
            .sized(0.74, 1.0)
            .fades(0.1, 1.2)
            .note("Leaves packed into a hedge"),
        row("Stamp water", "Ripples", 150.0, 40.0)
            .set(key::ROUNDNESS, 65.0)
            .scatter(18.0)
            .by(key::OPACITY_BY, press_random(0.3, 1.0, 0.4))
            .note("Ripples on still water"),
    ]
}
