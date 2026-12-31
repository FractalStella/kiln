use super::*;

fn round(hardness: f32) -> Brush {
    let mut b = Brush::default();
    b.vals.set(key::TIP_KIND, 1.0);
    b.vals.set(key::HARDNESS, hardness);
    b
}

#[test]
fn a_soft_edge_is_seen_well_inside_the_size_and_a_hard_one_to_it() {
    assert!(seen_reach(&round(100.0)) > 0.999);
    let soft = seen_reach(&round(0.0));
    assert!((0.6..0.75).contains(&soft), "{soft}");
    assert!(seen_reach(&round(50.0)) > soft);
}

/// The ring itself, so no second threshold shrinks it.
#[test]
fn the_ring_of_a_round_tip_is_at_its_seen_reach() {
    let soft = round(0.0);
    for (x, y) in ring(&soft) {
        assert!(((x * x + y * y).sqrt() - seen_reach(&soft)).abs() < 1e-4);
    }
}

#[test]
fn a_picture_tip_keeps_its_own_outline() {
    let mut b = round(0.0);
    b.vals.set(key::TIP_KIND, 0.0);
    assert_eq!(ring(&b), b.tip_outline());
}
