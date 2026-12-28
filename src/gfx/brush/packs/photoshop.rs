//! Brushes like Photoshop's own set: General, Dry media, Wet media and Special effects, from published guides to its
//! brushes. In General the names say what pressure does, as there.
use super::*;

pub fn brushes() -> Vec<Make> {
    let mut all = general();
    all.extend(dry_media());
    all.extend(wet_media());
    all.extend(effects());
    all
}

fn general() -> Vec<Make> {
    let hard = |name: &str| round(name, INK, 12.0, 100.0).steady(30.0);
    let soft = |name: &str| round(name, AIR, 40.0, 0.0).spacing(6.0);
    vec![
        soft("Soft round").note("Plain soft brush; pressure changes nothing"),
        hard("Hard round").note("Plain brush with a crisp edge; pressure changes nothing"),
        soft("Soft round pressure size").sized(0.05, 1.0).note("Soft brush: press for a wider stroke"),
        hard("Hard round pressure size").sized(0.05, 1.0).note("Crisp brush: press for a wider stroke"),
        soft("Soft round pressure opacity").fades(0.0, 1.0).note("Soft brush: press for a more solid stroke"),
        hard("Hard round pressure opacity").fades(0.0, 1.0).note("Crisp brush: press for a more solid stroke"),
        soft("Soft round pressure flow").flow(35.0).thins(0.02, 1.2).note("Soft brush that builds paint up as you press"),
        hard("Hard round pressure flow").flow(50.0).thins(0.02, 1.2).note("Crisp brush that builds paint up as you press"),
        round("Pixel pencil", INK, 1.0, 100.0).spacing(10.0).set(key::SHARPNESS, 20.0).steady(0.0).note("Hard pixels, never smoothed"),
        round("Airbrush build-up", AIR, 90.0, 0.0)
            .spacing(6.0)
            .flow(12.0)
            .thins(0.05, 1.0)
            .on(key::BUILD_UP)
            .note("Keeps spraying while you hold still"),
    ]
}

fn dry_media() -> Vec<Make> {
    vec![
        round("Ultimate pencil", SKETCH, 7.0, 85.0)
            .spacing(7.0)
            .grain("Paper", 50.0, 60.0, TEX_SUBTRACT)
            .tooth(0.25, 1.0)
            .sized(0.4, 1.0)
            .fades(0.12, 1.1)
            .note("A pencil for lines and shading"),
        stamp("Ultimate pencil hard", SKETCH, "Graphite", 20.0)
            .spacing(7.0)
            .grain("Paper", 60.0, 70.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .by(key::SIZE_DYN, lean(0.3, 1.0))
            .by(key::OPACITY_DYN, press(0.08, 1.2))
            .turned()
            .note("Lean the pen to shade with the side of the lead"),
        stamp("Charcoal pencil", CHALK, "Graphite", 24.0)
            .spacing(7.0)
            .grain("Charcoal paper", 80.0, 95.0, TEX_SUBTRACT)
            .tooth(0.2, 1.0)
            .sized(0.35, 1.0)
            .fades(0.2, 0.9)
            .turned()
            .note("Dark, dusty lines that catch the paper"),
        stamp("Chunky charcoal", CHALK, "Broken chalk", 64.0)
            .spacing(6.0)
            .grain("Charcoal paper", 70.0, 140.0, TEX_SUBTRACT)
            .tooth(0.25, 1.0)
            .sized(0.65, 1.0)
            .fades(0.25, 0.9)
            .by(key::ANGLE_DYN, Dyn { jitter: 0.2, ..dy(DIR | RAND, 0.0, 1.0, false) })
            .note("The side of a big stick of charcoal"),
        stamp("Natural edge", CHALK, "Worn square", 56.0)
            .spacing(6.0)
            .grain("Rough", 55.0, 60.0, TEX_SUBTRACT)
            .tooth(0.1, 1.0)
            .fades(0.3, 0.8)
            .follow()
            .note("A square, crumbling edge for blocking in"),
        stamp("Chalk", CHALK, "Chalk", 36.0)
            .spacing(6.0)
            .grain("Rough", 60.0, 55.0, TEX_SUBTRACT)
            .tooth(0.35, 1.0)
            .sized(0.7, 1.0)
            .note("Blackboard chalk"),
        round("Conte pencil", CHALK, 14.0, 90.0)
            .flat(60.0, 30.0)
            .grain("Canvas", 65.0, 80.0, TEX_SUBTRACT)
            .tooth(0.2, 1.0)
            .sized(0.5, 1.0)
            .fades(0.35, 0.9)
            .note("A waxy stick on woven paper"),
    ]
}

fn wet_media() -> Vec<Make> {
    vec![
        round("Ink box cartoonist", INK, 18.0, 100.0)
            .spacing(4.0)
            .sized(0.02, 1.5)
            .steady(45.0)
            .note("Smooth ink lines from hair-thin to bold"),
        round("Ink brush rough", INK, 24.0, 100.0)
            .spacing(6.0)
            .set(key::EDGE_ROUGH, 50.0)
            .grain("Charcoal paper", 50.0, 90.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .sized(0.08, 1.3)
            .steady(25.0)
            .note("Inked lines that break up on the paper"),
        round("Round flex wet oils", PAINT, 44.0, 100.0)
            .hairs(130.0, 9.0, 40.0)
            .wet(100.0, 82.0)
            .by(key::WET_LOAD_DYN, press(0.15, 1.0))
            .sized(0.4, 1.0)
            .fades(0.4, 0.7)
            .follow()
            .note("A springy round brush loaded with wet oil"),
        round("Flat oils", PAINT, 50.0, 100.0)
            .hairs(110.0, 12.0, 35.0)
            .flat(45.0, 90.0)
            .wet(100.0, 85.0)
            .fades(0.45, 0.8)
            .follow()
            .note("Wide, flat strokes of oil paint"),
        round("Rough dry brush", PAINT, 60.0, 100.0)
            .hairs(60.0, 7.0, 85.0)
            .dries(40.0)
            .grain("Coarse canvas", 60.0, 90.0, TEX_SUBTRACT)
            .tooth(0.3, 1.0)
            .sized(0.7, 1.0)
            .follow()
            .note("Hardly any paint on stiff hairs"),
        round("Wet blender", WET, 50.0, 40.0).spacing(5.0).smears(85.0, 25.0).thins(0.1, 1.0).note("Mixes the colours already there"),
        round("Mixer brush", WET, 46.0, 100.0)
            .hairs(150.0, 8.0, 45.0)
            .wet(60.0, 88.0)
            .by(key::WET_LOAD_DYN, press(0.05, 1.3))
            .follow()
            .note("Streaks your paint together with the canvas"),
        round("Watercolour wash", WATER, 70.0, 80.0)
            .spacing(6.0)
            .grain("Watercolour paper", 45.0, 110.0, TEX_SUBTRACT)
            .set(key::EDGE_ROUGH, 25.0)
            .sized(0.4, 1.0)
            .opacity(60.0)
            .fades(0.35, 1.0)
            .pooled(5.0, 25.0, 45.0)
            .note("Wet edges: pale inside, darker at the rim"),
        stamp("Watercolour spatter", WATER, "Bloom", 100.0)
            .spacing(38.0)
            .scatter(45.0)
            .opacity(45.0)
            .by(key::SIZE_DYN, press_random(0.4, 1.0, 0.6))
            .by(key::OPACITY_DYN, random(0.5))
            .turned()
            .note("Blooms and puddles over a wash"),
        round("Gouache", PAINT, 38.0, 90.0)
            .spacing(5.0)
            .set(key::EDGE_ROUGH, 22.0)
            .grain("Watercolour paper", 45.0, 80.0, TEX_SUBTRACT)
            .tooth(0.15, 0.9)
            .sized(0.5, 1.0)
            .note("Flat, chalky colour"),
    ]
}

fn effects() -> Vec<Make> {
    let tone = |name: &str, grain: &str, scale: f32| {
        round(name, EFFECT, 90.0, 100.0).grain(grain, 100.0, scale, TEX_SUBTRACT).set(key::GRAIN_CONTRAST, 100.0)
    };
    vec![
        stamp("Spatter", EFFECT, "Splatter", 80.0)
            .spacing(35.0)
            .scatter(70.0)
            .by(key::SIZE_DYN, press_random(0.3, 1.0, 0.7))
            .turned()
            .note("Drops thrown about the line"),
        stamp("Spatter fine", EFFECT, "Drops", 70.0)
            .spacing(16.0)
            .scatter(120.0)
            .set(key::COUNT, 2.0)
            .by(key::SIZE_DYN, press_random(0.25, 1.0, 0.8))
            .by(key::OPACITY_DYN, random(0.4))
            .turned()
            .note("A mist of small specks"),
        tone("Screentone dots", "Screentone", 90.0).set(key::GRAIN_BRIGHTNESS, -40.0).note("Slanted rows of dots, fixed to the canvas"),
        tone("Screentone lines", "Hatching", 120.0).note("Slanted lines, fixed to the canvas"),
        stamp("Foliage", EFFECT, "Foliage", 90.0)
            .spacing(32.0)
            .scatter(80.0)
            .by(key::SIZE_DYN, random(0.55))
            .by(key::FGBG_DYN, random(1.0))
            .varied(3.0, 10.0, 12.0)
            .turned()
            .note("Bushes between the main and the second colour"),
        stamp("Scattered leaves", EFFECT, "Ivy leaf", 64.0)
            .spacing(55.0)
            .scatter(200.0)
            .set(key::COUNT, 2.0)
            .by(key::SIZE_DYN, random(0.8))
            .by(key::ROUNDNESS_DYN, random(0.6))
            .by(key::FGBG_DYN, random(1.0))
            .varied(4.0, 5.0, 5.0)
            .turned()
            .note("Falling leaves, each turned its own way"),
        stamp("Dune grass", EFFECT, "Grass", 110.0)
            .spacing(24.0)
            .scatter(12.0)
            .by(key::SIZE_DYN, random(0.7))
            .by(key::ANGLE_DYN, random(0.08))
            .by(key::FGBG_DYN, random(1.0))
            .note("Tall grass in two colours"),
        stamp("Star field", EFFECT, "Sparkle", 40.0)
            .spacing(70.0)
            .scatter(300.0)
            .by(key::SIZE_DYN, random(0.9))
            .by(key::OPACITY_DYN, random(0.6))
            .note("Scattered stars"),
        stamp("Concrete", EFFECT, "Pitted", 140.0)
            .spacing(16.0)
            .flow(55.0)
            .fades(0.3, 1.0)
            .turned()
            .note("Rough texture for walls and ground"),
        round("Dodge", EFFECT, 100.0, 0.0)
            .spacing(6.0)
            .flow(20.0)
            .thins(0.05, 1.0)
            .set(key::BLEND, BLEND_DODGE)
            .note("Brightens and warms what is there"),
        round("Burn", EFFECT, 100.0, 0.0)
            .spacing(6.0)
            .flow(20.0)
            .thins(0.05, 1.0)
            .set(key::BLEND, BLEND_BURN)
            .note("Darkens and deepens what is there"),
    ]
}
