use super::*;
use crate::gfx::gfx3d::mesh::tests::{grid, set};

#[test]
fn a_bump_goes_down_and_the_border_stays() {
    let mut m = grid(2, 2);
    m.points_mut()[4].y = 1.0;
    let all: BTreeSet<u32> = (0..9).collect();
    assert_eq!(m.smooth(&set([4]), 0.5, 1)[4], Vec3::new(1.0, 0.5, 1.0));
    let points = m.smooth(&all, 1.0, 1);
    assert_eq!(points[4], Vec3::new(1.0, 0.0, 1.0));
    // The middle of a side goes to the middle between its two corners.
    assert_eq!(points[1], Vec3::X);
    assert_eq!(m.smooth(&all, 0.5, 0), m.points());
}
