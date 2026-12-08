use super::*;
fn chain(g: &mut Graph, from: u32, out: usize, to: u32, input: usize) {
    g.connect(&BOOK, Link { from, out, to, input }).unwrap();
}
fn set(g: &mut Graph, node: u32, input: usize, v: [f32; 3]) {
    g.nodes.iter_mut().find(|n| n.id == node).unwrap().values[input] = v;
}

#[test]
fn the_starter_passes_the_mesh_through_and_every_node_builds() {
    let base = make_box(1.0, 1.0, 1.0);
    let (out, problem) = evaluate(&starter(), &base);
    assert!(problem.is_none());
    assert_eq!(out.faces.len(), 6);
    for d in DEFS.iter().filter(|d| d.outputs.first().is_some_and(|o| o.1 == Ty::Shape)) {
        let mut g = starter();
        let end = g.output_node(&BOOK).unwrap();
        let input = g.nodes.iter().find(|n| n.key == "input").unwrap().id;
        let node = g.add(&BOOK, d.key, [0.0; 2]).unwrap();
        for (i, p) in d.inputs.iter().enumerate() {
            if p.ty == Ty::Shape && node != input {
                chain(&mut g, input, 0, node, i);
            }
        }
        chain(&mut g, node, 0, end, 0);
        let (out, _) = evaluate(&g, &base);
        assert!(out.verts.iter().all(|p| p.iter().all(|c| c.is_finite())), "{}", d.key);
    }
}
#[test]
fn fields_run_once_for_every_element() {
    let mut g = starter();
    let end = g.output_node(&BOOK).unwrap();
    let input = g.nodes.iter().find(|n| n.key == "input").unwrap().id;
    let moved = g.add(&BOOK, "move_points", [0.0; 2]).unwrap();
    let split = g.add(&BOOK, "split_xyz", [0.0; 2]).unwrap();
    let pos = g.add(&BOOK, "position", [0.0; 2]).unwrap();
    let up = g.add(&BOOK, "join_xyz", [0.0; 2]).unwrap();
    let times = g.add(&BOOK, "math", [0.0; 2]).unwrap();
    chain(&mut g, pos, 0, split, 0);
    chain(&mut g, split, 0, times, 1);
    set(&mut g, times, 0, [2.0; 3]);
    set(&mut g, times, 2, [0.5; 3]);
    chain(&mut g, times, 0, up, 1);
    chain(&mut g, up, 0, moved, 3);
    chain(&mut g, input, 0, moved, 0);
    chain(&mut g, moved, 0, end, 0);
    let base = make_plane(2.0, 2.0, 4, 4);
    let (out, problem) = evaluate(&g, &base);
    assert!(problem.is_none(), "{problem:?}");
    for (a, b) in base.verts.iter().zip(&out.verts) {
        assert!((b[1] - a[0] * 0.5).abs() < 1e-5 && a[0] == b[0], "{a:?} {b:?}");
    }
}
#[test]
fn copies_land_on_scattered_points_and_stand_on_them() {
    let mut g = starter();
    let end = g.output_node(&BOOK).unwrap();
    let input = g.nodes.iter().find(|n| n.key == "input").unwrap().id;
    let spread = g.add(&BOOK, "scatter", [0.0; 2]).unwrap();
    let copies = g.add(&BOOK, "instance", [0.0; 2]).unwrap();
    let cube = g.add(&BOOK, "cube", [0.0; 2]).unwrap();
    chain(&mut g, input, 0, spread, 0);
    set(&mut g, spread, 1, [5.0; 3]);
    set(&mut g, cube, 0, [0.1, 0.4, 0.1]);
    chain(&mut g, spread, 0, copies, 0);
    chain(&mut g, cube, 0, copies, 1);
    chain(&mut g, copies, 0, end, 0);
    let wall = {
        let mut m = make_plane(2.0, 2.0, 1, 1);
        for p in m.verts.iter_mut() {
            *p = [0.0, p[0], p[2]];
        }
        m
    };
    let (out, _) = evaluate(&g, &wall);
    assert_eq!(out.faces.len(), 20 * 6);
    let size = out.bounds().max - out.bounds().min;
    assert!(size.x > 0.35 && size.x < 0.45, "the cubes lean to face out of the wall: {size}");
    assert!(out.groups.is_empty());
}
