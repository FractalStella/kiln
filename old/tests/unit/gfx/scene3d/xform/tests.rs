use super::*;
#[test]
fn falloff_can_keep_to_what_is_connected() {
    let mut two = emesh::make_plane(1.0, 1.0, 4, 4);
    let other = emesh::make_plane(1.0, 1.0, 4, 4);
    emesh::append_mesh(&mut two, &other, &|p| [p[0], p[1] + 0.1, p[2]], false);
    let chosen: HashSet<u32> = [12].into();
    assert!(soft_distances(&two, &chosen, 0.5, false).iter().any(|x| x.0 >= 25));
    assert!(soft_distances(&two, &chosen, 0.5, true).iter().all(|x| x.0 < 25));
}
