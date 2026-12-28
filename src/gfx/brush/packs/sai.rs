//! Brushes like PaintTool SAI's: few tools, each defined by how its paint behaves (blending, dilution, persistence) more
//! than by its tip, from its manual. The later ones are the tips and textures version 2 adds.
use super::*;

pub fn brushes() -> Vec<Make> {
    // Blending is how much canvas colour the paint takes up, persistence how long it keeps it.
    let paint = |name: &str, group: &str, size: f32, hard: f32| round(name, group, size, hard).spacing(5.0).sized(0.0, 1.0);
    vec![
        round("Pencil", SKETCH, 10.0, 95.0)
            .spacing(5.0)
            .sized(0.0, 1.0)
            .fades(0.25, 0.6)
            .steady(20.0)
            .note("The plain tool for lines and flat colour"),
        round("Airbrush", AIR, 100.0, 0.0).spacing(5.0).flow(25.0).thins(0.02, 1.0).note("The pencil with a very soft edge"),
        paint("Brush", PAINT, 30.0, 85.0)
            .wet(75.0, 80.0)
            .by(key::WET_LOAD_DYN, press(0.25, 1.0))
            .fades(0.3, 0.7)
            .note("Paint that takes up half of what it passes over"),
        paint("Watercolour", WATER, 34.0, 60.0)
            .sized(0.5, 1.0)
            .wet(55.0, 85.0)
            .set(key::WET_DILUTION, 25.0)
            .set(key::WET_BLUR, 40.0)
            .blends_light(0.0, 1.5)
            .note("A light touch blurs without adding colour"),
        paint("Marker", MARKER, 26.0, 85.0)
            .sized(0.5, 1.0)
            .opacity(60.0)
            .wet(90.0, 60.0)
            .note("Even, see-through colour that blends a little"),
        round("Legacy pen", INK, 8.0, 100.0).spacing(5.0).sized(0.0, 1.2).steady(35.0).note("A clean pen for line art"),
        round("Binary pen", INK, 4.0, 100.0)
            .set(key::SHARPNESS, 45.0)
            .sized(0.3, 1.0)
            .steady(20.0)
            .note("Hard pixels, easy to fill afterwards"),
        round("Pixel art pen", INK, 1.0, 100.0).spacing(10.0).set(key::SHARPNESS, 20.0).steady(0.0).note("One pixel at a time"),
        round("Blur", WET, 40.0, 20.0).spacing(5.0).smears(30.0, 85.0).thins(0.1, 1.0).note("Softens what it passes over"),
        round("Smudge", WET, 32.0, 65.0).spacing(5.0).smears(95.0, 10.0).thins(0.15, 1.0).note("Drags colour along"),
        round("Bristle round", PAINT, 38.0, 100.0)
            .hairs(110.0, 8.0, 55.0)
            .wet(95.0, 85.0)
            .sized(0.25, 1.0)
            .follow()
            .note("A round brush with separate hairs"),
        round("Bristle flat", PAINT, 44.0, 100.0)
            .hairs(90.0, 12.0, 50.0)
            .flat(40.0, 90.0)
            .wet(95.0, 85.0)
            .fades(0.35, 0.8)
            .follow()
            .note("A flat brush with separate hairs"),
        round("Scatter", EFFECT, 80.0, 90.0)
            .spacing(30.0)
            .sprays(7.0, 12.0, 60.0)
            .by(key::SPRAY_SIZE_DYN, random(0.7))
            .by(key::SPRAY_DENSITY_DYN, press(0.15, 1.0))
            .note("Throws dots around the line"),
        stamp("Blot", WATER, "Ink blob", 40.0)
            .spacing(8.0)
            .set(key::EDGE_ROUGH, 65.0)
            .sized(0.3, 1.0)
            .opacity(80.0)
            .fades(0.4, 0.9)
            .turned()
            .note("An uneven edge, as if soaked into paper"),
        stamp("Blot and noise", WATER, "Ink blob", 40.0)
            .spacing(8.0)
            .set(key::EDGE_ROUGH, 65.0)
            .grain("Noise", 45.0, 130.0, TEX_SUBTRACT)
            .set(key::SPECKLE, 15.0)
            .sized(0.3, 1.0)
            .opacity(80.0)
            .fades(0.4, 0.9)
            .turned()
            .note("The same with grain in the colour"),
        paint("Watercolour edge", WATER, 34.0, 95.0)
            .sized(0.4, 1.0)
            .opacity(65.0)
            .fades(0.4, 1.0)
            .grain("Watercolour paper", 25.0, 90.0, TEX_SUBTRACT)
            .pooled(3.0, 25.0, 50.0)
            .note("Flat colour with a dark, dried fringe"),
        round("Crayon", CHALK, 24.0, 90.0)
            .spacing(6.0)
            .grain("Rough", 80.0, 18.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .set(key::EDGE_ROUGH, 30.0)
            .sized(0.6, 1.0)
            .fades(0.4, 0.9)
            .note("Waxy strokes on toothy paper"),
        round("Canvas acrylic", PAINT, 36.0, 90.0)
            .spacing(5.0)
            .wet(100.0, 85.0)
            .grain("Canvas", 55.0, 100.0, TEX_SUBTRACT)
            .tooth(0.25, 1.0)
            .sized(0.5, 1.0)
            .note("Opaque paint that shows the canvas"),
    ]
}
