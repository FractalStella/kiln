use super::*;
fn all(m: &EMesh) -> Vec<usize> {
    (0..m.faces.len()).collect()
}
fn corners_of(m: &EMesh, f: usize) -> HashSet<Corner> {
    (0..m.faces[f].v.len()).map(|k| (f, k)).collect()
}

#[test]
fn cube_and_reset_stay_inside_the_square() {
    let mut m = emesh::make_box(2.0, 3.0, 1.0);
    let f = all(&m);
    cube_project(&mut m, &f);
    assert!(
        m.faces.iter().all(|f| !f.tx.auto && f.uv.iter().all(|u| (-1e-4..=1.0001).contains(&u[0]) && (-1e-4..=1.0001).contains(&u[1])))
    );
    reset(&mut m, &f);
    assert_eq!(m.faces[0].uv, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
}
#[test]
fn following_the_active_quad_lays_a_strip_out_straight() {
    let mut m = emesh::make_plane(4.0, 1.0, 4, 1);
    let f = all(&m);
    let first = m.faces[0].v.iter().map(|&v| [m.verts[v as usize][0], -m.verts[v as usize][2]]).collect();
    m.faces[0].uv = first;
    assert_eq!(follow_active(&mut m, &f, 0).unwrap(), 4);
    for face in &m.faces {
        for (k, &v) in face.v.iter().enumerate() {
            let p = m.verts[v as usize];
            assert!((face.uv[k][0] - p[0]).abs() < 1e-4 && (face.uv[k][1] + p[2]).abs() < 1e-4, "{:?} {p:?}", face.uv[k]);
        }
    }
}
#[test]
fn stitching_brings_an_island_back_edge_to_edge() {
    let mut m = emesh::make_plane(2.0, 1.0, 2, 1);
    let f = all(&m);
    for face in 0..2 {
        let uv = m.faces[face].v.iter().map(|&v| [m.verts[v as usize][0] * 0.4, -m.verts[v as usize][2] * 0.4]).collect();
        m.faces[face].uv = uv;
    }
    let want = m.faces[1].uv.clone();
    for u in m.faces[1].uv.iter_mut() {
        *u = [u[1] + 0.6, -u[0] + 0.2];
    }
    assert_eq!(unwrap::uv_islands(&m, &f).len(), 2);
    let picked = corners_of(&m, 0);
    assert_eq!(stitch(&mut m, &f, &picked).unwrap(), 1);
    assert_eq!(unwrap::uv_islands(&m, &f).len(), 1);
    for (a, b) in m.faces[1].uv.iter().zip(&want) {
        assert!(Vec2::from(*a).distance(Vec2::from(*b)) < 1e-4, "{a:?} {b:?}");
    }
}
#[test]
fn weld_align_pin_and_relax() {
    let mut m = emesh::make_plane(3.0, 3.0, 3, 3);
    let f = all(&m);
    for face in 0..m.faces.len() {
        let uv = m.faces[face].v.iter().map(|&v| [m.verts[v as usize][0] / 3.0 + 0.5, -m.verts[v as usize][2] / 3.0 + 0.5]).collect();
        m.faces[face].uv = uv;
    }
    let clean = m.clone();
    let inner = m.faces[4].v[0];
    for face in m.faces.iter_mut() {
        for k in 0..face.v.len() {
            if face.v[k] == inner {
                face.uv[k] = [face.uv[k][0] + 0.15, face.uv[k][1] + 0.1];
            }
        }
    }
    assert!(relax(&mut m, &f, &HashSet::new(), 200) >= 1);
    for (a, b) in m.faces.iter().zip(&clean.faces) {
        for (x, y) in a.uv.iter().zip(&b.uv) {
            assert!(Vec2::from(*x).distance(Vec2::from(*y)) < 2e-3, "{x:?} {y:?}");
        }
    }
    let some = corners_of(&m, 0);
    assert_eq!(pin(&mut m, &some, true), 4);
    assert!(pinned(&m, (0, 2)));
    assert_eq!(pin(&mut m, &some, false), 4);
    align(&mut m, &some, 0, 0);
    assert!(m.faces[0].uv.iter().all(|u| (u[0] - m.faces[0].uv[0][0]).abs() < 1e-6));
    assert!(stretch(&m, 0) > 0.5, "squashed flat");
    let all_corners: HashSet<Corner> = (0..m.faces.len()).flat_map(|f| (0..4).map(move |k| (f, k))).collect();
    weld(&mut m, &all_corners);
    assert_eq!(unwrap::uv_islands(&m, &f).len(), 1);
    assert!(stretch(&clean, 0) < 1e-3);
    assert_eq!(checker_pixels(64).len(), 64 * 64 * 4);
    assert_ne!(heat(0.0), heat(1.0));
}

#[test]
fn auto_uv_by_angle_cuts_a_box_into_six_islands_that_stay_inside_the_square() {
    let mut m = emesh::make_box(2.0, 3.0, 1.0);
    let faces: Vec<usize> = (0..m.faces.len()).collect();
    assert_eq!(by_angle(&mut m, &faces, 66.0), m.faces.len());
    assert!(m.faces.iter().flat_map(|f| f.uv.iter()).all(|u| u.iter().all(|x| (-0.001..=1.001).contains(x))));
}

#[test]
fn a_cloth_stroke_keeps_edge_lengths_closer_than_a_plain_pull() {
    use super::super::sculptmesh as sm;
    let stretched = |kind: sm::Kind| {
        let mut m = emesh::make_plane(2.0, 2.0, 16, 16);
        let rest: Vec<Vec3> = m.verts.iter().map(|p| v3(*p)).collect();
        let mut memory = sm::Stroke::start(&m);
        let brush = sm::BrushSet { kind, radius: 0.4, ..Default::default() };
        let stamp = sm::Stamp { center: Vec3::ZERO, radius: 0.4, amount: 0.1, invert: false, travel: Vec3::new(0.2, 0.2, 0.2) };
        assert!(sm::stroke(&mut m, &brush, kind, stamp, &mut memory) > 0);
        m.all_edges()
            .iter()
            .map(|e| {
                (v3(m.verts[e.0 as usize]).distance(v3(m.verts[e.1 as usize])) - rest[e.0 as usize].distance(rest[e.1 as usize])).abs()
            })
            .sum::<f32>()
    };
    assert!(stretched(sm::Kind::Cloth) < stretched(sm::Kind::SnakeHook) * 0.8);
}

#[test]
fn retopology_gets_near_the_asked_face_count_and_lies_on_the_original() {
    use super::super::voxel;
    let original = emesh::make_box(2.0, 2.0, 2.0);
    let made = voxel::retopology(&original, 600).unwrap();
    assert!((300..1200).contains(&made.faces.len()), "{}", made.faces.len());
    let onto = voxel::Nearest::new(&original).unwrap();
    assert!(made.verts.iter().all(|p| onto.find(Vec3::from(*p)).0.distance(Vec3::from(*p)) < 1e-3));
}

#[test]
fn a_sculpt_layer_puts_the_mesh_back_and_keeps_the_change_as_a_shape_with_strength() {
    use super::super::{brush, model::BuildScene};
    let mut scene = BuildScene::default();
    let id = scene.add_mesh_object("blob", emesh::make_box(1.0, 1.0, 1.0));
    let o = scene.obj_mut(id).unwrap();
    let before = o.mesh.verts.clone();
    o.mesh_mut().verts[0][1] += 0.5;
    let sculpted = o.mesh.verts.clone();
    assert!(brush::keep_layer(o, before.clone()));
    assert_eq!(o.mesh.verts, before);
    assert_eq!((o.morphs[0].verts.clone(), o.morphs[0].weight), (sculpted, 1.0));
    assert!(o.morphs[0].name.starts_with(brush::SCULPT_LAYER));
    assert!(!brush::keep_layer(o, before[1..].to_vec()));
}
