use super::{super::tests::cube_in_edit, *};
use crate::{
    gfx::gfx3d::mesh::choice::{Choice, Element},
    modules::model::{act::Action, doc::work::Work},
};

const PACK: Pack = Pack { margin: 0.01, turn: true };

/// Does a tool, and answers where the corners are then.
fn done(work: &mut Work, tool: UvTool) -> Vec<Vec2> {
    work.act(&Action::Uv(tool)).unwrap();
    places(work)
}
fn places(work: &Work) -> Vec<Vec2> {
    let id = work.state().edited().unwrap().1;
    work.doc().body(id).unwrap().mesh.uv_places(&work.state().uv_map(id))
}
fn choose(work: &mut Work, kind: Element, pieces: impl IntoIterator<Item = u32>) {
    work.change("Select", |s| {
        s.set_element(kind);
        s.set_choice(s.edited().unwrap().1, Choice::new(kind, pieces));
    });
}
fn islands(work: &Work) -> usize {
    let id = work.state().edited().unwrap().1;
    work.doc().body(id).unwrap().mesh.uv_islands(&places(work)).len()
}

#[test]
fn with_nothing_chosen_the_whole_map_is_laid_out() {
    let mut work = cube_in_edit([]);
    let at = done(&mut work, UvTool::Auto { lean: 1.0, even: false, how: PACK });
    assert_eq!(islands(&work), 6);
    assert!(at.iter().all(|p| p.cmpge(Vec2::ZERO).all() && p.cmple(Vec2::ONE).all()));
    let not_all = Action::Uv(UvTool::Relax { times: 1 });
    assert_eq!(work.act(&not_all), Err(NOTHING_CHOSEN));
}
#[test]
fn a_moved_face_takes_along_what_is_joined_to_it_unless_it_is_ripped() {
    let shift = Shift { by: Vec2::new(0.5, 0.0), ..Shift::new(Vec2::ZERO) };
    // Of two faces side by side in one island, two corners are joined.
    for (torn, moved) in [(false, 6), (true, 4)] {
        let mut work = cube_in_edit([]);
        let mesh = &work.doc().body(work.state().edited().unwrap().1).unwrap().mesh;
        let pair: Vec<u32> = mesh.edge_faces(mesh.face_edges(0)[0]).collect();
        choose(&mut work, Element::Face, pair);
        let before = done(&mut work, UvTool::Unwrap { even: false, how: PACK });
        choose(&mut work, Element::Face, [0]);
        let after = done(&mut work, UvTool::Move { shift, torn });
        assert_eq!(before.iter().zip(&after).filter(|(a, b)| a != b).count(), moved);
    }
}
#[test]
fn a_move_turns_and_scales_about_its_place() {
    let shift = Shift { about: Vec2::ONE, by: Vec2::ZERO, turn: std::f32::consts::FRAC_PI_2, scale: Vec2::new(2.0, 1.0) };
    assert!(shift.place(Vec2::new(2.0, 1.0)).abs_diff_eq(Vec2::new(1.0, 3.0), 1e-6));
    assert!(shift.place(Vec2::ONE).abs_diff_eq(Vec2::ONE, 1e-6));
}
#[test]
fn flipping_twice_changes_nothing() {
    let mut work = cube_in_edit([]);
    let before = done(&mut work, UvTool::Auto { lean: 1.0, even: false, how: PACK });
    choose(&mut work, Element::Face, [0]);
    let once = done(&mut work, UvTool::Flip { axis: 0 });
    assert_ne!(once, before.clone());
    let twice = done(&mut work, UvTool::Flip { axis: 0 });
    assert!(twice.iter().zip(&before).all(|(a, b)| a.abs_diff_eq(*b, 1e-6)));
}
#[test]
fn islands_are_stacked_stitched_and_packed_again() {
    let mut work = cube_in_edit([]);
    done(&mut work, UvTool::Auto { lean: 1.0, even: false, how: PACK });
    choose(&mut work, Element::Face, [0]);
    assert!(work.act(&Action::Uv(UvTool::Stack)).is_err(), "one island alone");
    choose(&mut work, Element::Face, [0, 1]);
    let at = done(&mut work, UvTool::Stack);
    let id = work.state().edited().unwrap().1;
    let mesh = &work.doc().body(id).unwrap().mesh;
    let middle = |f: u32| mesh.corners(f).map(|c| at[c]).sum::<Vec2>() / 4.0;
    assert!(middle(0).abs_diff_eq(middle(1), 1e-5));
    let edge = mesh.face_edges(0)[0];
    choose(&mut work, Element::Edge, [edge]);
    done(&mut work, UvTool::Stitch);
    assert_eq!(islands(&work), 5);
    choose(&mut work, Element::Face, []);
    done(&mut work, UvTool::Pack { how: PACK, same_size: true });
    assert_eq!(islands(&work), 5);
}
#[test]
fn quads_lay_the_first_face_when_nothing_has() {
    let mut work = cube_in_edit(0..6);
    let id = work.state().edited().unwrap().1;
    work.change("Clear", |s| s.doc.body_mut(id).unwrap().mesh.set_uv_places("UVMap", &[Vec2::ZERO; 24]));
    let at = done(&mut work, UvTool::Quads);
    let mesh = &work.doc().body(id).unwrap().mesh;
    assert!((0..6).all(|f| mesh.uv_area(&at, f).abs() > 1e-3));
}
#[test]
fn pins_stay_where_they_are_when_the_rest_is_unwrapped() {
    let mut work = cube_in_edit([]);
    let before = done(&mut work, UvTool::Auto { lean: 1.0, even: false, how: PACK });
    choose(&mut work, Element::Face, [0]);
    done(&mut work, UvTool::Pin { on: true });
    let after = done(&mut work, UvTool::Unwrap { even: false, how: PACK });
    assert!((0..4).all(|c| before[c].abs_diff_eq(after[c], 1e-3)), "{:?} {:?}", &before[..4], &after[..4]);
}
