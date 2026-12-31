use super::{
    super::{layers::*, tests::*},
    *,
};

fn rich() -> Mesh {
    let (mut m, _) =
        Mesh::new(cube().points().iter().copied().chain([Vec3::splat(9.0)]).collect(), &[(7, 8)], [vec![2, 6, 7, 3], vec![0, 1, 5]]);
    m.layer_mut(SEAM, "")[1] = true;
    m.layer_mut(MATERIAL, "")[1] = -3;
    m.layer_mut(WEIGHT, "Arm.L")[8] = 0.25;
    m.layer_mut(UV, "UVMap")[2] = [0.5, 0.75];
    m.layer_mut(SHAPE, "Smile")[0] = [1.0, 2.0, 3.0];
    m.layer_mut(COLOUR, "Größe")[6] = [0.1, 0.2, 0.3, 0.4];
    m
}
#[test]
fn a_mesh_comes_back_as_it_was() {
    let m = rich();
    let back = Mesh::from_bytes(&m.to_bytes()).unwrap();
    sound(&back);
    assert_eq!((back.points(), back.edges(), back.face(0), back.face(1)), (m.points(), m.edges(), m.face(0), m.face(1)));
    for (a, b) in back.layers().iter().zip(m.layers()) {
        assert_eq!((a.role, &a.name, &a.values), (b.role, &b.name, &b.values));
    }
    assert_eq!(back.layers().len(), 6);
    sound(&Mesh::from_bytes(&Mesh::default().to_bytes()).unwrap());
}
#[test]
fn broken_bytes_are_refused_and_never_panic() {
    let bytes = rich().to_bytes();
    for end in 0..bytes.len() {
        assert!(Mesh::from_bytes(&bytes[..end]).is_none(), "cut at {end}");
    }
    for at in 0..bytes.len() {
        for value in [0, 1, 0x7f, 0xff] {
            let mut bad = bytes.clone();
            bad[at] = value;
            if let Some(m) = Mesh::from_bytes(&bad) {
                sound(&m);
            }
        }
    }
}
#[test]
fn undo_counts_only_what_changed() {
    let m = rich();
    let mut moved = m.clone();
    assert_eq!(moved.bytes_beside(&m), 0);
    moved.points_mut()[0] = Vec3::ONE;
    assert_eq!(moved.bytes_beside(&m), 9 * 12);
    moved.layer_mut(MASK, "");
    assert_eq!(moved.bytes_beside(&m), 9 * 12 + 9 * 4);
}
