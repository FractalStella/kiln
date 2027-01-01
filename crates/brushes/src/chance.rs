//! Numbers by chance for strokes. Brushes paint as they always did because these never change.

/// The stroke engines' random numbers (xorshift), from a seed, so a stroke drawn again comes out the same.
#[derive(Clone)]
pub struct Rng(pub u32);

impl Rng {
    /// The next one, 0 to 1.
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

/// A random number 0..1 that only depends on its inputs, for patterns drawn the same every time a stamp is laid.
pub fn dice(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}
