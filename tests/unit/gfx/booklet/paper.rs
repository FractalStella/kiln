use super::super::pages::{Role, faces};
use super::*;

fn mesh(turns: &[f32], right_to_left: bool) -> Mesh {
    let faces = faces(&vec![Role::Page; turns.len() * 2]);
    Booklet { faces: &faces, turns, shape: 0.7, right_to_left }.mesh()
}

/// Paper neither stretches nor goes through the table, at any moment of its turn.
#[test]
fn a_turning_leaf_keeps_its_length_and_stays_above_the_table() {
    for step in 0..=40 {
        let c = curve(step as f32 / 40.0, 1.4, CURL);
        let length: f32 = c.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum();
        assert!((length - 1.4).abs() < 1e-3, "step {step}: {length}");
        assert!(c.iter().all(|p| p[1] >= -1e-5), "step {step}");
    }
    let (start, end) = (curve(0.0, 1.0, CURL), curve(1.0, 1.0, CURL));
    assert!((start[ACROSS][0] - 1.0).abs() < 1e-4 && (end[ACROSS][0] + 1.0).abs() < 1e-4);
}

#[test]
fn every_piece_has_its_triangles_and_every_number_is_real() {
    for turns in [vec![0.0; 4], vec![1.0, 0.0, 0.0, 0.0], vec![1.0, 0.8, 0.3, 0.0], vec![1.0; 4], vec![0.5, 0.0]] {
        for rtl in [false, true] {
            let m = mesh(&turns, rtl);
            assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
            assert_eq!(m.pieces.iter().map(|p| p.range.len()).sum::<usize>(), m.indices.len());
            for v in &m.vertices {
                assert!(v.pos.iter().chain(&v.normal).chain(&v.uv).all(|x| x.is_finite()), "{turns:?}");
                assert!((0.0..=1.0).contains(&v.light) && v.pos[1] > -0.02, "{turns:?}: {v:?}");
            }
        }
    }
    assert!(mesh(&[], false).vertices.is_empty());
}

/// Shut it shows its cover alone, in the middle; open it shows two pages with the fold in the middle.
#[test]
fn a_shut_booklet_shows_its_cover_and_an_open_one_two_pages() {
    let pictures = |m: &Mesh| m.pieces.iter().filter_map(|p| p.picture).collect::<Vec<_>>();
    let shut = mesh(&[0.0, 0.0], false);
    assert_eq!(pictures(&shut), [0]);
    assert!(shut.middle.abs() < 1e-4 && (shut.half - 0.7).abs() < 1e-4);
    let open = mesh(&[1.0, 0.0], false);
    assert_eq!(pictures(&open), [2, 1]);
    assert!(open.middle.abs() < 1e-4 && (open.half - 1.4).abs() < 1e-4);
    assert_eq!(pictures(&mesh(&[1.0, 1.0], false)), [3]);
}

/// Read from right to left the first page after the cover lies at the right, and no picture is mirrored.
#[test]
fn right_to_left_mirrors_the_booklet_but_not_its_pictures() {
    for (rtl, side) in [(false, -1.0), (true, 1.0)] {
        let m = mesh(&[1.0, 0.0], rtl);
        let page = m.pieces.iter().find(|p| p.picture == Some(1)).unwrap();
        let v: Vec<Vertex> =
            m.indices[page.range.start as usize..page.range.end as usize].iter().map(|i| m.vertices[*i as usize]).collect();
        assert!(v.iter().all(|v| v.pos[0] * side > -0.02));
        let left = v.iter().min_by(|a, b| a.pos[0].total_cmp(&b.pos[0])).unwrap();
        let right = v.iter().max_by(|a, b| a.pos[0].total_cmp(&b.pos[0])).unwrap();
        assert!(left.uv[0] < right.uv[0], "right to left {rtl}");
    }
}
