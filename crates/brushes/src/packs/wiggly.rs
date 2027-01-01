//! Kiln's own pack: lines that keep shaking after they are painted, the line boil of hand-drawn animation. Brushes that
//! shake alike share a layer (`Stack::wiggle_layer`), so most of them do.
use super::*;

/// The usual shake: far and long enough to see, near enough to keep a drawing readable.
const CALM: (f32, f32) = (3.0, 28.0);

/// The brushes of this pack.
pub(super) fn brushes() -> Vec<Make> {
    let calm = |m: Make| m.wiggles(CALM.0, CALM.1);
    vec![
        calm(round("Wiggly pen", INK, 10.0, 95.0)).sized(0.35, 1.0).note("An ink line that never sits still"),
        calm(round("Wiggly marker", MARKER, 36.0, 95.0)).spacing(5.0).note("One even width, for filling in moving shapes"),
        calm(stamp("Wiggly crayon", CHALK, "Worn round", 26.0))
            .grain("Coarse canvas", 70.0, 60.0, TEX_SUBTRACT)
            .sized(0.6, 1.0)
            .turned()
            .note("A waxy line that crawls like an old cartoon"),
        round("Nervous pencil", SKETCH, 5.0, 80.0).wiggles(2.0, 10.0).sized(0.4, 1.0).fades(0.4, 1.0).note("Short, quick shivers"),
        round("Jelly brush", EFFECT, 60.0, 98.0)
            .spacing(5.0)
            .wiggles(12.0, 90.0)
            .sized(0.4, 1.0)
            .note("Big soft wobbles, for slime and ghosts"),
        round("Haunted line", INK, 14.0, 95.0).wiggles(7.0, 24.0).sized(0.2, 1.4).note("A hard shake for shouts, sparks and scares"),
    ]
}
