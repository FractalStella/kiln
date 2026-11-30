use super::*;
#[test]
fn bevel_faces() {
    assert_eq!(face(1.0, 10.0, 5.0, 5.0, 3.0), 0);
    assert_eq!(face(10.0, 1.0, 5.0, 5.0, 3.0), 1);
    assert_eq!(face(10.0, 10.0, 5.0, 5.0, 3.0), 4);
}
