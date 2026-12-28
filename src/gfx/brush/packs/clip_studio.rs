//! Brushes like the ones Clip Studio Paint starts with, from its own guides to each tool: pens, markers, pencils,
//! pastels, watercolours, thick paint, India ink, airbrushes, decoration and blending. The brushes its version 2 mixes
//! perceptually use Pigment mixing here (`Make::pigment`).
use super::*;

pub fn brushes() -> Vec<Make> {
    let mut all = pens();
    all.extend(pencils());
    all.extend(pastels());
    all.extend(watercolours());
    all.extend(thick_paint());
    all.extend(india_ink());
    all.extend(airbrushes());
    all.extend(decoration());
    all.extend(blenders());
    all
}

fn pens() -> Vec<Make> {
    let pen = |name: &str, size: f32| round(name, INK, size, 100.0).spacing(5.0).steady(30.0);
    let marker = |name: &str, size: f32| round(name, MARKER, size, 95.0).spacing(5.0).steady(25.0);
    vec![
        pen("G-pen", 10.0).sized(0.05, 1.5).note("A stiff nib: press hard for thick lines"),
        pen("Real G-pen", 12.0)
            .sized(0.08, 1.1)
            .set(key::EDGE_ROUGH, 22.0)
            .grain("Noise", 18.0, 80.0, TEX_SUBTRACT)
            .note("A softer nib with ink that catches on the paper"),
        pen("Mapping pen", 7.0)
            .sized(0.02, 1.0)
            .set(key::SHARPNESS, 45.0)
            .set(key::SHARP_SOFTEN, 8.0)
            .note("Very fine and quick to answer pressure; hard edges"),
        pen("Turnip pen", 8.0).sized(0.45, 0.8).note("Even lines that swell gently, for beginners"),
        pen("Calligraphy", 18.0).flat(22.0, 45.0).note("A slanted oval nib; pressure changes nothing"),
        pen("Tapered pen", 10.0)
            .by(key::SIZE_DYN, press_speed(0.1, 1.0))
            .set(key::TAPER_START, 30.0)
            .on(key::TAPER_SIZE)
            .note("Quick strokes come out thin"),
        pen("Effect line pen", 6.0)
            .by(key::SIZE_DYN, dy(PRESS, 0.6, 1.0, false))
            .set(key::TAPER_START, 60.0)
            .on(key::TAPER_SIZE)
            .note("For speed lines: thin in, then even"),
        pen("Textured pen", 14.0)
            .sized(0.3, 1.0)
            .grain("Charcoal paper", 80.0, 80.0, TEX_SUBTRACT)
            .tooth(0.2, 1.0)
            .set(key::EDGE_ROUGH, 25.0)
            .note("Gritty lines that fill in as you press"),
        pen("Rough pen", 12.0)
            .sized(0.2, 1.0)
            .spacing(12.0)
            .set(key::EDGE_ROUGH, 70.0)
            .set(key::SPECKLE, 8.0)
            .note("A ragged edge, for loose drawing"),
        marker("Milli pen", 5.0).note("The same width whatever the pressure"),
        marker("Felt-tip pen", 14.0)
            .fades(0.75, 1.0)
            .opacity(90.0)
            .grain("Noise", 15.0, 60.0, TEX_MULTIPLY)
            .note("A little see-through, darker as you press"),
        marker("Marker pen", 32.0)
            .flat(55.0, 50.0)
            .opacity(55.0)
            .fades(0.7, 1.0)
            .set(key::BLEND, BLEND_MULTIPLY)
            .note("See-through ink that darkens where strokes cross"),
        marker("Dot pen", 1.0).spacing(10.0).set(key::SHARPNESS, 20.0).steady(0.0).note("One hard pixel, for pixel art"),
    ]
}

fn pencils() -> Vec<Make> {
    let lead = |name: &str, size: f32, tooth: f32, scale: f32| {
        round(name, SKETCH, size, 80.0).spacing(8.0).grain("Paper", tooth, scale, TEX_SUBTRACT).tooth(0.35, 1.0).fades(0.1, 1.1)
    };
    vec![
        stamp("Real pencil", SKETCH, "Graphite", 10.0)
            .spacing(9.0)
            .grain("Paper", 55.0, 75.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .sized(0.45, 1.0)
            .fades(0.12, 1.1)
            .turned()
            .note("Grainy graphite, close to the real thing"),
        lead("Design pencil", 16.0, 30.0, 70.0)
            .set(key::HARDNESS, 45.0)
            .by(key::SIZE_DYN, lean(0.4, 1.0))
            .note("Soft and even; lean the pen for wide shading"),
        lead("Darker pencil", 9.0, 0.0, 70.0)
            .off(key::GRAIN_ON)
            .sized(0.35, 1.0)
            .fades(0.3, 0.7)
            .note("Dark and smooth, without paper texture"),
        lead("Lighter pencil", 7.0, 28.0, 60.0)
            .sized(0.55, 1.0)
            .opacity(70.0)
            .set(key::EDGE_ROUGH, 25.0)
            .note("Pale, crisp lines with a slightly worn edge"),
        lead("Mechanical pencil", 4.0, 18.0, 60.0).sized(0.85, 1.0).fades(0.35, 1.0).note("Thin lines of one width"),
        lead("Coloured pencil", 11.0, 75.0, 60.0)
            .sized(0.6, 1.0)
            .set(key::SPECKLE, 15.0)
            .varied(1.0, 3.0, 4.0)
            .note("Waxy colour over the tooth of the paper"),
        lead("Rough pencil", 14.0, 95.0, 85.0)
            .sized(0.15, 1.0)
            .set(key::GRAIN_CONTRAST, 35.0)
            .set(key::EDGE_ROUGH, 40.0)
            .note("Lots of texture and a strong answer to pressure"),
        lead("Tapered pencil", 8.0, 40.0, 70.0)
            .by(key::SIZE_DYN, press_speed(0.1, 1.0))
            .set(key::TAPER_START, 30.0)
            .on(key::TAPER_SIZE)
            .note("Thins out in quick strokes"),
        lead("Pencil", 12.0, 45.0, 80.0)
            .dual("Graphite", 13.0, 14.0, 20.0, DUAL_MULTIPLY)
            .on(key::DUAL_FLIP)
            .sized(0.4, 1.0)
            .note("Two leads in one, for uneven tone"),
    ]
}

fn pastels() -> Vec<Make> {
    vec![
        stamp("Crayon", CHALK, "Worn round", 28.0)
            .spacing(9.0)
            .grain("Rough", 65.0, 30.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .sized(0.7, 1.0)
            .fades(0.6, 1.0)
            .wet(100.0, 94.0)
            .turned()
            .pigment()
            .note("Waxy strokes that pick up a little of the colour below"),
        stamp("Pastel", CHALK, "Pastel", 40.0)
            .spacing(8.0)
            .grain("Charcoal paper", 75.0, 110.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .fades(0.35, 1.2)
            .wet(100.0, 92.0)
            .turned()
            .pigment()
            .note("Soft, powdery colour that blends"),
        stamp("Chalk", CHALK, "Chalk stick", 38.0)
            .spacing(9.0)
            .grain("Rough", 65.0, 60.0, TEX_SUBTRACT)
            .tooth(0.4, 1.0)
            .fades(0.45, 1.0)
            .set(key::SPECKLE, 12.0)
            .varied(1.0, 3.0, 7.0)
            .turned()
            .pigment()
            .note("Dusty strokes, no two dabs quite the same shade"),
        stamp("Charcoal", CHALK, "Charcoal", 42.0)
            .spacing(9.0)
            .dual("Pitted", 38.0, 18.0, 25.0, DUAL_MULTIPLY)
            .grain("Charcoal paper", 60.0, 100.0, TEX_SUBTRACT)
            .tooth(0.4, 1.0)
            .fades(0.2, 1.0)
            .turned()
            .note("Rough, broken black"),
    ]
}

fn watercolours() -> Vec<Make> {
    let water = |name: &str, size: f32, hard: f32| round(name, WATER, size, hard).spacing(6.0);
    let paper = |m: Make, depth: f32, scale: f32| m.grain("Watercolour paper", depth, scale, TEX_SUBTRACT);
    vec![
        water("Opaque watercolour", 32.0, 85.0)
            .wet(100.0, 75.0)
            .sized(0.4, 1.0)
            .thins(0.35, 1.0)
            .flow(80.0)
            .note("Solid colour that blends a little with what is below"),
        water("Dense watercolour", 32.0, 80.0)
            .wet(85.0, 65.0)
            .sized(0.4, 1.0)
            .thins(0.2, 1.0)
            .flow(60.0)
            .note("Strong colour that keeps the brush marks"),
        water("Transparent watercolour", 38.0, 65.0)
            .wet(65.0, 55.0)
            .set(key::WET_DILUTION, 40.0)
            .sized(0.4, 1.0)
            .thins(0.15, 1.0)
            .flow(40.0)
            .note("Thin colour that builds up in layers"),
        water("Smooth watercolour", 44.0, 25.0)
            .wet(60.0, 50.0)
            .set(key::WET_DILUTION, 25.0)
            .blends_light(0.05, 1.2)
            .flow(45.0)
            .fades(0.3, 0.8)
            .note("Soft blends without a visible edge"),
        paper(stamp("Wet wash", WATER, "Cloud", 110.0), 35.0, 120.0)
            .spacing(12.0)
            .flow(35.0)
            .opacity(80.0)
            .dual("Bloom", 120.0, 30.0, 40.0, DUAL_MULTIPLY)
            .wet(80.0, 60.0)
            .scatter(20.0)
            .turned()
            .pigment()
            .note("A big wash with clouds of water in it"),
        stamp("Watercolour splash", WATER, "Drops", 90.0)
            .spacing(30.0)
            .dual("Dapples", 90.0, 30.0, 60.0, DUAL_MULTIPLY)
            .scatter(80.0)
            .by(key::SIZE_DYN, press_random(0.35, 1.0, 0.65))
            .opacity(75.0)
            .varied(3.0, 10.0, 10.0)
            .turned()
            .pooled(2.0, 25.0, 40.0)
            .note("Drops flicked from a wet brush"),
        paper(water("Round watercolour brush", 40.0, 92.0), 28.0, 28.0)
            .by(key::SIZE_DYN, press(0.15, 1.0))
            .by(key::OPACITY_DYN, press_speed(0.35, 1.0))
            .opacity(75.0)
            .pooled(3.0, 25.0, 40.0)
            .note("Press for wider, darker strokes with a dried edge"),
        paper(water("Flat watercolour brush", 48.0, 92.0), 30.0, 40.0)
            .flat(28.0, 90.0)
            .follow()
            .by(key::OPACITY_DYN, press_speed(0.4, 1.0))
            .opacity(75.0)
            .pooled(3.0, 25.0, 40.0)
            .note("Broad washes from a flat brush"),
        paper(water("Soft bleed", 64.0, 15.0), 25.0, 110.0)
            .set(key::EDGE_ROUGH, 45.0)
            .wet(70.0, 60.0)
            .set(key::WET_DILUTION, 30.0)
            .flow(35.0)
            .fades(0.35, 1.0)
            .note("Colour that fades out into wet paper"),
        paper(water("Rough wash", 58.0, 75.0), 75.0, 120.0)
            .set(key::EDGE_ROUGH, 60.0)
            .set(key::GRANULATE, 50.0)
            .sized(0.6, 1.0)
            .opacity(75.0)
            .fades(0.45, 1.0)
            .pooled(4.0, 20.0, 35.0)
            .note("A wash dragged over rough paper"),
        paper(water("Watery brush", 40.0, 70.0), 25.0, 90.0)
            .wet(40.0, 45.0)
            .set(key::WET_DILUTION, 65.0)
            .sized(0.35, 1.0)
            .thins(0.2, 1.0)
            .pooled(3.0, 20.0, 35.0)
            .note("Mostly water: thins and moves the colour below"),
    ]
}

/// The version 2 real-colour mixing brushes.
fn thick_paint() -> Vec<Make> {
    let paint = |name: &str, size: f32, load: f32, drag: f32| round(name, PAINT, size, 90.0).spacing(5.0).wet(load, drag).pigment();
    vec![
        paint("Gouache", 34.0, 100.0, 95.0)
            .sized(0.5, 1.0)
            .grain("Watercolour paper", 25.0, 90.0, TEX_SUBTRACT)
            .tooth(0.2, 1.0)
            .set(key::EDGE_ROUGH, 18.0)
            .thins(0.4, 0.8)
            .note("Flat, matte colour that covers"),
        paint("Dry gouache", 40.0, 100.0, 95.0)
            .hairs(90.0, 9.0, 60.0)
            .dries(35.0)
            .grain("Watercolour paper", 65.0, 110.0, TEX_SUBTRACT)
            .tooth(0.35, 1.0)
            .follow()
            .note("Little water: the paper shows through"),
        paint("Thin gouache brush", 14.0, 100.0, 95.0)
            .sized(0.15, 1.1)
            .set(key::WET_DILUTION, 8.0)
            .note("A small brush for edges and details"),
        paint("Oil paint", 38.0, 100.0, 92.0)
            .hairs(130.0, 9.0, 35.0)
            .grain("Canvas", 25.0, 110.0, TEX_SUBTRACT)
            .tooth(0.4, 1.0)
            .by(key::WET_LOAD_DYN, press(0.2, 1.0))
            .sized(0.55, 1.0)
            .set(key::IMPASTO, 22.0)
            .follow()
            .note("Bristle marks and colours that mix on the canvas"),
        paint("Thick oil paint", 52.0, 100.0, 94.0)
            .hairs(160.0, 9.0, 40.0)
            .grain("Coarse canvas", 25.0, 110.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .set(key::IMPASTO, 50.0)
            .varied(0.0, 0.0, 4.0)
            .follow()
            .note("Heavy paint with raised ridges"),
        round("Oil paint flat brush", PAINT, 46.0, 92.0)
            .spacing(4.0)
            .flat(26.0, 90.0)
            .wet(100.0, 85.0)
            .grain("Canvas", 30.0, 100.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .fades(0.35, 0.9)
            .follow()
            .note("Square strokes that blend into each other"),
        stamp("Pointillism", PAINT, "Worn round", 18.0)
            .spacing(75.0)
            .scatter(170.0)
            .set(key::COUNT, 3.0)
            .set(key::COUNT_JITTER, 50.0)
            .by(key::SIZE_DYN, press_random(0.5, 1.0, 0.4))
            .varied(6.0, 15.0, 12.0)
            .turned()
            .pigment()
            .note("Loose dabs in neighbouring colours"),
        round("Mixing round brush", WET, 40.0, 70.0)
            .spacing(5.0)
            .wet(80.0, 70.0)
            .blends_light(0.0, 1.4)
            .fades(0.4, 0.8)
            .pigment()
            .note("Press to paint, ease off to mix"),
        stamp("Colour change", PAINT, "Dry bristle", 48.0)
            .set(key::ANGLE, 90.0)
            .spacing(6.0)
            .by(key::FGBG_DYN, dy(PRESS, 0.0, 1.0, false))
            .fades(0.4, 1.0)
            .follow()
            .note("Press for the main colour, ease off for the second"),
    ]
}

fn india_ink() -> Vec<Make> {
    vec![
        round("Brush pen", INK, 24.0, 100.0)
            .spacing(5.0)
            .hairs(70.0, 11.0, 35.0)
            .dries(30.0)
            .follow()
            .sized(0.04, 1.6)
            .steady(30.0)
            .note("A springy brush with dry streaks"),
        round("Dry ink", INK, 40.0, 100.0)
            .hairs(75.0, 5.0, 85.0)
            .dries(55.0)
            .sized(0.2, 1.2)
            .follow()
            .note("Runs out of ink and splits into hairs"),
        round("Watery ink", INK, 36.0, 60.0)
            .wet(80.0, 60.0)
            .set(key::WET_DILUTION, 45.0)
            .sized(0.2, 1.1)
            .fades(0.3, 1.0)
            .pooled(4.0, 20.0, 45.0)
            .note("Grey, diluted ink with darker edges"),
        stamp("Wet blotting ink", INK, "Ink blob", 38.0)
            .spacing(9.0)
            .dual("Cloud", 60.0, 14.0, 20.0, DUAL_MULTIPLY)
            .set(key::EDGE_ROUGH, 70.0)
            .sized(0.25, 1.0)
            .turned()
            .note("Ink that spreads into soft paper"),
        round("Bit husky", INK, 22.0, 90.0)
            .spacing(6.0)
            .grain("Rough", 60.0, 40.0, TEX_SUBTRACT)
            .tooth(0.45, 1.0)
            .set(key::EDGE_ROUGH, 40.0)
            .sized(0.15, 1.2)
            .fades(0.5, 0.8)
            .note("A little dry, with faded edges"),
        round("Rough ink", INK, 28.0, 100.0)
            .spacing(9.0)
            .set(key::EDGE_ROUGH, 60.0)
            .set(key::SPECKLE, 20.0)
            .grain("Charcoal paper", 65.0, 110.0, TEX_SUBTRACT)
            .tooth(0.4, 1.0)
            .sized(0.15, 1.2)
            .note("A dry brush over coarse paper"),
    ]
}

fn airbrushes() -> Vec<Make> {
    vec![
        round("Soft airbrush", AIR, 120.0, 0.0)
            .spacing(5.0)
            .flow(14.0)
            .on(key::TIP_GAUSS)
            .thins(0.05, 1.0)
            .on(key::BUILD_UP)
            .note("A soft cloud that builds up while you hold it"),
        round("Spray", AIR, 90.0, 100.0)
            .spacing(14.0)
            .sprays(22.0, 3.0, 45.0)
            .by(key::SPRAY_SIZE_DYN, random(0.6))
            .by(key::SPRAY_DENSITY_DYN, press(0.2, 1.0))
            .note("Fine grains, denser as you press"),
        round("Droplet", AIR, 110.0, 100.0)
            .spacing(26.0)
            .sprays(9.0, 11.0, 60.0)
            .by(key::SPRAY_SIZE_DYN, random(0.85))
            .by(key::SPRAY_DENSITY_DYN, press(0.2, 1.0))
            .note("Drops of paint, large and small"),
    ]
}

fn decoration() -> Vec<Make> {
    let deco = |name: &str, tip: &str, size: f32, spacing: f32| {
        stamp(name, EFFECT, tip, size).spacing(spacing).by(key::SIZE_DYN, press_random(0.5, 1.0, 0.45))
    };
    vec![
        round("Dappled light", EFFECT, 60.0, 45.0)
            .spacing(60.0)
            .scatter(150.0)
            .by(key::SIZE_DYN, random(0.75))
            .by(key::OPACITY_DYN, random(0.7))
            .set(key::BLEND, BLEND_ADD)
            .opacity(60.0)
            .note("Patches of sunlight through leaves"),
        deco("Glitter", "Sparkle", 46.0, 60.0)
            .scatter(170.0)
            .set(key::COUNT, 2.0)
            .by(key::SIZE_DYN, random(0.85))
            .by(key::ANGLE_DYN, random(0.15))
            .note("Points of light in every size"),
        deco("Leaves", "Ivy leaf", 46.0, 42.0)
            .scatter(110.0)
            .set(key::COUNT, 2.0)
            .varied(3.0, 8.0, 14.0)
            .by(key::FGBG_DYN, random(1.0))
            .turned()
            .note("Leaves between the main and the second colour"),
        deco("Grass", "Grass", 96.0, 30.0)
            .scatter(14.0)
            .varied(2.0, 5.0, 12.0)
            .by(key::FGBG_DYN, random(1.0))
            .by(key::ANGLE_DYN, random(0.05))
            .note("A row of grass in two shades"),
        deco("Cloud", "Cloud", 130.0, 18.0).flow(45.0).scatter(35.0).fades(0.25, 1.0).turned().note("Piles of soft cloud"),
        deco("Petals", "Petal", 30.0, 130.0)
            .scatter(260.0)
            .by(key::ROUNDNESS_DYN, random(0.6))
            .varied(1.0, 8.0, 5.0)
            .turned()
            .note("Petals carried by the wind"),
        deco("Rough crosshatch", "Hatch lines", 80.0, 45.0)
            .by(key::SIZE_DYN, random(0.15))
            .by(key::ANGLE_DYN, random(0.5))
            .set(key::EDGE_ROUGH, 6.0)
            .fades(0.35, 1.0)
            .note("Patches of hand-drawn hatching"),
        round("Light crosshatch", EFFECT, 80.0, 60.0)
            .engine(super::super::engines::HATCHING)
            .spacing(12.0)
            .set(key::HATCH_GAP, 9.0)
            .set(key::HATCH_THICK, 16.0)
            .on(key::HATCH_CROSS)
            .fades(0.25, 1.0)
            .note("Fine, even crossed lines"),
        round("Sand", EFFECT, 110.0, 100.0)
            .spacing(9.0)
            .sprays(34.0, 2.0, 55.0)
            .by(key::SPRAY_SIZE_DYN, random(0.5))
            .varied(1.0, 4.0, 22.0)
            .note("Grains in light and dark"),
    ]
}

fn blenders() -> Vec<Make> {
    let blend = |name: &str, size: f32, hard: f32| round(name, WET, size, hard).spacing(5.0).pigment();
    vec![
        blend("Blend", 36.0, 45.0).smears(75.0, 30.0).thins(0.1, 1.0).note("Mixes colours along the stroke"),
        blend("Blur", 50.0, 15.0).smears(35.0, 80.0).thins(0.15, 1.0).note("Softens an edge without dragging it"),
        blend("Fingertip", 30.0, 75.0).smears(96.0, 5.0).thins(0.2, 1.0).note("Pushes wet colour like a finger"),
        blend("Gouache blender", 40.0, 85.0)
            .smears(88.0, 10.0)
            .grain("Watercolour paper", 35.0, 90.0, TEX_SUBTRACT)
            .thins(0.2, 1.0)
            .note("Joins two flat colours, keeping some texture"),
        blend("Painterly blender", 48.0, 90.0)
            .smears(94.0, 5.0)
            .grain("Canvas", 45.0, 120.0, TEX_SUBTRACT)
            .tooth(0.4, 1.0)
            .set(key::EDGE_ROUGH, 35.0)
            .thins(0.25, 1.0)
            .note("Drags paint in visible brush marks"),
        stamp("Wet bleed blender", WET, "Cloud", 64.0)
            .spacing(7.0)
            .smears(85.0, 45.0)
            .thins(0.3, 1.0)
            .turned()
            .pigment()
            .note("Lets colours run into each other"),
        stamp("Textured blender", WET, "Sponge", 46.0)
            .spacing(7.0)
            .smears(90.0, 10.0)
            .thins(0.25, 1.0)
            .turned()
            .pigment()
            .note("Breaks an edge up as it blends"),
        blend("Paint and apply", 36.0, 70.0)
            .wet(60.0, 85.0)
            .blends_light(0.0, 1.8)
            .fades(0.4, 0.8)
            .note("Blends, and adds your colour when pressed"),
    ]
}
