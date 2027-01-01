//! The brushes that are tools of their own: Smudge, Blur, Spray, Dither, Clone stamp and Healing brush.

use super::*;

/// Every one of them. They belong to no pack.
pub fn brushes() -> Vec<Brush> {
    // A round brush whose stamps sit `spacing` % of its size apart.
    let tool = |name: &str, group: &str, size: f32, hardness: f32, spacing: f32| {
        round(name, group, size, hardness).spacing(spacing).set(key::ANGLE, 45.0)
    };
    // Pressure only changes how much each stamp does.
    let pressed = |make: Make| make.thins(0.3, 1.0).steady(10.0);
    let all = [
        // It moves the pixels themselves and has no paint of its own, so the colours stay full.
        pressed(tool("Smudge", WET, 22.0, 70.0, 5.0))
            .tip("Worn round")
            .flow(70.0)
            .set(key::SMEAR, 97.0)
            .turned()
            .note("Pushes the paint along, like a finger"),
        pressed(tool("Blur", WET, 32.0, 20.0, 5.0))
            .smears(45.0, 60.0)
            .note("Softens what the brush passes over, pulling it a little along the stroke"),
        tool("Spray", AIR, 40.0, 100.0, 25.0).sprays(12.0, 8.0, 50.0).steady(10.0).note("Small dabs sprayed around the tip"),
        tool("Dither", COPY, 12.0, 100.0, 10.0).paints(Paints::Dither).steady(30.0).note("Mixes the brush and second colour in a pattern"),
        tool("Clone stamp", COPY, 24.0, 50.0, 8.0)
            .paints(Paints::Clone)
            .narrows()
            .steady(30.0)
            .note("Paints a copy of another part: Ctrl+click sets the source"),
        tool("Healing brush", COPY, 24.0, 50.0, 8.0)
            .paints(Paints::Heal)
            .narrows()
            .steady(30.0)
            .note("Copies texture, matches colour; Ctrl+click sets the source"),
    ];
    all.into_iter().map(|make| Brush { pack: String::new(), ..make.done("tool") }).collect()
}
