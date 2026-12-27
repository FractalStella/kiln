#[test]
fn blend_spaces_round_trip_every_stored_code() {
    use super::color::BlendSpace;
    for space in [BlendSpace::Linear, BlendSpace::Gamma] {
        for v in 0..=255u8 {
            assert_eq!(space.encode(space.decode(v)), v, "{space:?} {v}");
        }
        assert_eq!(BlendSpace::from_key(space.key()), Some(space));
    }
}
