//! Brushes like MediBang Paint's starting list, from its own page on what each brush is for. Left out: Rotation symmetry
//! pen (turn on Paint's symmetry with any brush) and the erasers (Paint's Eraser has a brush of its own).
use super::*;

pub fn brushes() -> Vec<Make> {
    vec![
        round("Pen", INK, 10.0, 100.0).spacing(5.0).sized(0.05, 1.0).steady(30.0).note("The everyday pen: press for a thicker line"),
        round("Pen sharp", INK, 10.0, 100.0)
            .spacing(5.0)
            .by(key::SIZE_DYN, press_speed(0.02, 1.5))
            .set(key::TAPER_START, 25.0)
            .on(key::TAPER_SIZE)
            .steady(35.0)
            .note("Starts and runs to a sharp point"),
        round("G pen", INK, 12.0, 100.0)
            .spacing(5.0)
            .by(key::SIZE_DYN, press_speed(0.03, 1.6))
            .set(key::EDGE_ROUGH, 15.0)
            .steady(25.0)
            .note("Strong contrast between thin and thick, slightly rough"),
        round("Mapping pen", INK, 5.0, 100.0).spacing(5.0).sized(0.1, 1.3).steady(30.0).note("Fine lines for hair and backgrounds"),
        round("Pencil", SKETCH, 9.0, 85.0)
            .spacing(7.0)
            .grain("Paper", 45.0, 70.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .sized(0.5, 1.0)
            .fades(0.1, 1.0)
            .note("Soft lines with some paper texture"),
        round("Stipple pen", EFFECT, 60.0, 100.0)
            .spacing(16.0)
            .sprays(9.0, 5.0, 65.0)
            .by(key::SPRAY_DENSITY_DYN, press(0.1, 1.0))
            .note("Even ink dots, more as you press"),
        round("Sumi", INK, 34.0, 100.0)
            .hairs(90.0, 6.0, 70.0)
            .dries(45.0)
            .by(key::SIZE_DYN, press_speed(0.08, 1.3))
            .follow()
            .note("A calligraphy brush that runs dry"),
        round("Watercolour", WATER, 40.0, 80.0)
            .spacing(5.0)
            .wet(75.0, 70.0)
            .set(key::WET_DILUTION, 20.0)
            .sized(0.35, 1.0)
            .thins(0.2, 1.0)
            .flow(60.0)
            .note("Colour that mixes gently with what is below"),
        round("Watercolour wet", WATER, 46.0, 55.0)
            .spacing(5.0)
            .wet(45.0, 60.0)
            .set(key::WET_DILUTION, 50.0)
            .set(key::WET_BLUR, 40.0)
            .blends_light(0.05, 1.1)
            .sized(0.45, 1.0)
            .note("Very wet: runs into the colours around it"),
        round("Acrylic", PAINT, 36.0, 100.0)
            .hairs(100.0, 9.0, 45.0)
            .wet(100.0, 88.0)
            .sized(0.5, 1.0)
            .thins(0.5, 0.8)
            .follow()
            .note("Strong colour with brush marks"),
        round("Airbrush", AIR, 100.0, 0.0).spacing(5.0).flow(15.0).thins(0.05, 1.0).note("Soft shading that builds up"),
        round("Blur", WET, 44.0, 20.0).spacing(5.0).smears(30.0, 85.0).thins(0.1, 1.0).note("Softens the picture under it"),
        round("Smudge", WET, 32.0, 60.0).spacing(5.0).smears(95.0, 10.0).thins(0.15, 1.0).note("Rubs colours together like a finger"),
        stamp("Sparkle", EFFECT, "Sparkle", 60.0)
            .spacing(65.0)
            .scatter(130.0)
            .by(key::SIZE_DYN, press_random(0.4, 1.0, 0.8))
            .note("Twinkles for eyes and night skies"),
    ]
}
