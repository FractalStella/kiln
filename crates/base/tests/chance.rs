//! Tests of numbers that look like chance.

use std::collections::BTreeSet;

use kiln_base::chance::scatter;

#[test]
fn numbers_beside_each_other_land_far_apart() {
    assert_eq!(scatter(0), 0);
    let all: BTreeSet<u32> = (1..1000).map(scatter).collect();
    assert_eq!(all.len(), 999, "no two become the same");
    let high = all.iter().filter(|number| **number > u32::MAX / 2).count();
    assert!((400..600).contains(&high), "{high}");
}
