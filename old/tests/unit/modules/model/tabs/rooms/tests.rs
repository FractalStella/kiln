use super::*;
#[test]
fn the_starter_room_renders_and_picks() {
    let doc = Doc::default();
    let (px, ids) = render(&doc, &[], 320, 180);
    assert_eq!(px.len(), 320 * 180 * 4);
    assert!(ids.iter().any(|i| *i > 0), "no furniture visible");
    let mean: f32 = px.chunks_exact(4).map(|c| c[0] as f32).sum::<f32>() / (320.0 * 180.0);
    assert!(mean > 20.0 && mean < 240.0, "{mean}");
    for cam in 0..5 {
        for light in 0..3 {
            let d = Doc { cam, light, ..Doc::default() };
            let (p, _) = render(&d, &[], 80, 45);
            assert!(p.chunks_exact(4).any(|c| c[0] > 10));
        }
    }
    let mut it = Item { kind: 13, x: 4.9, z: 1.5, ..Item::default() };
    Rooms::snap(&doc, &mut it);
    assert_eq!((it.x, it.rot), (doc.w, -90.0));
    let mut f = Item { kind: 0, x: 9.0, z: -1.0, ..Item::default() };
    Rooms::snap(&doc, &mut f);
    assert!(f.x < doc.w && f.z > 0.0);
    for k in 0..KINDS.len() as u8 {
        assert!(!parts(k).is_empty());
    }
    let bed = Item { kind: 0, x: 2.0, z: 2.0, rot: 90.0, ..Item::default() };
    let fp = footprint(&doc, &[], &bed);
    let (lo, hi) = fp.iter().fold((Vec2::splat(9.0), Vec2::splat(-9.0)), |a, q| (a.0.min(*q), a.1.max(*q)));
    assert!((hi.x - lo.x) > (hi.y - lo.y));
    assert!(inside(Vec2::new(2.0, 2.0), &fp));
    assert!(!inside(Vec2::new(4.5, 2.0), &fp));
    let mut r = Rooms::fresh();
    r.add_at(3, 2.0, 2.0);
    r.run("turn");
    assert_eq!(r.doc.items.last().unwrap().rot, 90.0);
    r.run("dup");
    assert_eq!(r.doc.items.len(), doc.items.len() + 2);
}
#[test]
fn odd_turns_meshes_line_art_guides() {
    let mut doc = Doc { items: vec![Item { kind: 0, x: 2.5, z: 2.5, rot: 45.0, ..Item::default() }], ..Doc::default() };
    let fp = footprint(&doc, &[], &doc.items[0]);
    assert!(fp.iter().all(|q| (q.x - 2.5).abs() > 0.05 && (q.y - 2.5).abs() > 0.05), "{fp:?}");
    let (blocks, _) = placed(&doc, &doc.items[0]);
    let c = blocks[0].0;
    assert!((c[1].z - c[0].z).abs() > 0.1, "x edge should run diagonally");
    let dir = std::env::temp_dir().join(format!("kiln_rooms_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("c.mtl"), "newmtl red\nKd 1 0 0\n").unwrap();
    std::fs::write(dir.join("c.obj"), "mtllib c.mtl\nusemtl red\nv 0 5 0\nv 1 5 0\nv 1 6 0\nv 0 6 0\nv 0 5 1\nv 1 5 1\nv 1 6 1\nv 0 6 1\nf 1 2 3 4\nf 5 8 7 6\nf 1 5 6 2\nf 4 3 7 8\nf 1 4 8 5\nf 2 6 7 3\n").unwrap();
    let m = mesh_from_file(&dir.join("c.obj")).unwrap();
    assert_eq!(m.tris.len(), 12);
    assert_eq!(m.cols[0], [255, 0, 0]);
    assert!(m.lo[1].abs() < 1e-4 && (m.hi[0] - m.lo[0] - 1.0).abs() < 1e-4);
    let mut r = Rooms::fresh();
    r.doc.items.clear();
    r.add_mesh(m);
    let k = r.doc.items.len() - 1;
    r.doc.items[k].rot = 30.0;
    let (_, ids) = render(&r.doc, &r.meshes, 320, 180);
    assert!(ids.iter().any(|i| *i == k as u32 + 1), "mesh not visible");
    let b = serde_json::to_vec(&*r.meshes[0]).unwrap();
    let back: Mesh = crate::project::parse(&b).unwrap();
    assert_eq!(back.tris.len(), 12);
    doc.style = 1;
    let (px, _) = render(&doc, &[], 320, 180);
    assert!(px.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]), "line art has colour");
    assert!(px.chunks(4).any(|p| p[0] < 40));
    assert!(px.chunks(4).filter(|p| p[0] > 240).count() > 320 * 180 / 3);
    doc.cam = 1;
    let g = guide_lines(&doc, 320.0, 180.0);
    assert!(g.len() > 20);
    let png = guide_png(&doc, 320, 180);
    assert_eq!(png.len(), 320 * 180 * 4);
    assert!(png.chunks(4).filter(|p| p[3] == 0).count() > 320 * 180 / 2);
}
// RMS-07: two pieces with faces in one plane must not swap pixel by pixel (the outline speckled).
#[test]
fn pieces_in_the_same_place_do_not_fight_for_pixels() {
    let bed = Item { kind: 0, x: 2.5, z: 2.0, ..Item::default() };
    // A hair higher, so nearer: inside the tie, the first still wins.
    let high = Item { lift: 0.0001, ..bed.clone() };
    let doc = Doc { items: vec![bed, high], ..Doc::default() };
    let (_, ids) = render(&doc, &[], 320, 180);
    // The lifted bed's rim shows past the first one's edges; its faces must not.
    let count = |n| ids.iter().filter(|i| **i == n).count();
    assert!(count(1) > 0);
    assert!(count(2) * 10 < count(1), "the second bed showed through: {} of {}", count(2), count(1));
}
#[test]
fn a_new_piece_lands_in_free_space() {
    let mut r = Rooms::fresh();
    r.doc.items.clear();
    let bounds = |r: &Rooms, k: usize| {
        footprint(&r.doc, &r.meshes, &r.doc.items[k]).iter().fold((Vec2::splat(9e9), Vec2::splat(-9e9)), |a, q| (a.0.min(*q), a.1.max(*q)))
    };
    for _ in 0..2 {
        r.add_at(0, 2.5, 2.0);
        r.move_to_free();
    }
    let ((a, b), (c, d)) = (bounds(&r, 0), bounds(&r, 1));
    assert!(b.x <= c.x + 0.02 || d.x <= a.x + 0.02 || b.y <= c.y + 0.02 || d.y <= a.y + 0.02, "bed on bed");
}
