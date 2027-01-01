//! What is left of the engine, for the ring of a pressed pen (step 5). The rest is in crates/brushes.
pub fn pressure_size_factor(d: Dyn, p: f32) -> f32 {
    if d.src & PRESS == 0 {
        return 1.0;
    }
    d.min + (1.0 - d.min) * reversed(d, p).powf(d.curve.max(0.05))
}
