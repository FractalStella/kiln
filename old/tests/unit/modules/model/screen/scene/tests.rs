use super::*;
use crate::{
    gfx::gfx3d::{mesh::shapes::Shape as Form, pick::Picker},
    modules::model::doc::{Doc, Place, work::Work},
};

fn cube(size: f32) -> Mesh {
    Form::Cube { size }.mesh()
}
fn see<R>(work: &Work, look: Look, ask: impl FnOnce(&Seen) -> R) -> R {
    let mut results = Results::default();
    results.update(work.doc(), work.state().edited().map(|(object, _)| object));
    ask(&Seen::new(work.state(), look, &Env::default(), &Paintings::default(), &results, 0))
}

#[test]
fn faces_go_to_their_materials_and_those_without_one_to_the_plain_one() {
    let mut doc = Doc::default();
    let red = doc.add_material("Red");
    let mut mesh = cube(1.0);
    mesh.layer_mut(MATERIAL, "").copy_from_slice(&[0, 1, 0, 1, 0, 0]);
    doc.add_mesh("Cube", mesh, vec![red], None, Place::default());
    see(&Work::new(doc), Look::Material, |seen| {
        let made = Scene::surface(seen, 0);
        assert_eq!(made.vertices.len(), 36);
        let groups: Vec<_> = made.groups.iter().map(|g| (g.material, g.start, g.count)).collect();
        assert_eq!(groups, [(Some(red), 0, 24), (Some(NO_MATERIAL), 24, 12)]);
        assert!(seen.materials().iter().any(|m| m.id == NO_MATERIAL));
    });
}

#[test]
fn hidden_faces_are_neither_drawn_nor_picked() {
    let mut doc = Doc::default();
    let mut mesh = cube(1.0);
    let top = (0..6).find(|f| mesh.face_normal(*f).y > 0.9).unwrap();
    mesh.hide(&Choice::new(Element::Face, [top]), false);
    doc.add_mesh("Cube", mesh, vec![], None, Place::default());
    see(&Work::new(doc), Look::Solid, |seen| {
        assert_eq!(Scene::surface(seen, 0).vertices.len(), 30);
        assert_eq!(seen.cage(0).triangles.len(), 10);
        let down = (Vec3::new(0.1, 5.0, 0.2), Vec3::NEG_Y);
        let hit = Picker::default().pick(seen, down, &|_| true).unwrap();
        assert!((hit.t - 5.5).abs() < 1e-4, "through the hole and onto the floor inside, not {}", hit.t);
    });
}

#[test]
fn a_move_keeps_the_structure_and_another_mesh_does_not() {
    let mut doc = Doc::default();
    let id = doc.add_mesh("Cube", cube(1.0), vec![], None, Place::default());
    let mut work = Work::new(doc);
    let first = see(&work, Look::Solid, |s| s.revision());
    work.change("Move", |s| s.doc.object_mut(id).unwrap().place.at = [1.0, 0.0, 0.0]);
    let moved = see(&work, Look::Solid, |s| s.revision());
    assert!(moved.0 == first.0 && moved.1 != first.1);
    work.change("Edit", |s| {
        let mesh = s.doc.mesh_of(id).unwrap();
        s.doc.body_mut(mesh).unwrap().mesh.points_mut()[0].x += 1.0;
    });
    assert_ne!(see(&work, Look::Solid, |s| s.revision()).0, moved.0);
    assert_ne!(see(&work, Look::Wire, |s| s.revision()).0, see(&work, Look::Solid, |s| s.revision()).0);
}

#[test]
fn an_empty_has_lines_and_can_be_picked() {
    let mut doc = Doc::default();
    let id = doc.add("Empty", Kind::Empty, None, Place { at: [2.0, 0.0, 0.0], ..Default::default() });
    see(&Work::new(doc), Look::Solid, |seen| {
        assert_eq!(seen.helpers(seen.worlds(), &[true], false).lines_top.len(), 6);
        assert!(seen.helpers(seen.worlds(), &[false], false).lines_top.is_empty());
        let hit = Picker::default().pick(seen, (Vec3::new(2.0, 0.0, 5.0), Vec3::NEG_Z), &|_| true);
        assert_eq!(hit.map(|h| h.id), Some(id));
    });
}

#[test]
fn wire_shows_edges_instead_of_surfaces() {
    let mut doc = Doc::default();
    doc.add_mesh("Cube", cube(1.0), vec![], None, Place::default());
    let work = Work::new(doc);
    see(&work, Look::Wire, |seen| {
        assert!(!seen.solid(0));
        assert_eq!(seen.helpers(seen.worlds(), &[true], false).lines.len(), 24);
    });
    see(&work, Look::Solid, |seen| assert!(seen.solid(0) && seen.helpers(seen.worlds(), &[true], false).lines.is_empty()));
}

#[test]
fn chosen_faces_are_marked_with_their_edges_and_points() {
    let mut doc = Doc::default();
    let id = doc.add_mesh("Cube", cube(1.0), vec![], None, Place::default());
    let mut work = Work::new(doc);
    work.change("Edit", |s| {
        s.selection.click(id, false);
        s.set_mode(Mode::Edit);
        s.set_element(Element::Face);
        let mesh = s.doc.mesh_of(id).unwrap();
        s.set_choice(mesh, Choice::new(Element::Face, [0]));
    });
    see(&work, Look::Solid, |seen| {
        assert_eq!(seen.edited(), Some((0, Element::Face)));
        let marks = seen.marks();
        assert_eq!((marks.points.len(), marks.edges.len(), marks.faces.len()), (4, 4, 1));
        assert!(seen.outlines(&[true]).is_empty());
    });
}

#[test]
fn modifiers_show_while_the_mesh_under_them_is_edited() {
    use crate::{gfx::gfx3d::mesh::modify, modules::model::doc::steps::Step};
    let mut doc = Doc::default();
    let id = doc.add_mesh("Cube", cube(1.0), vec![], None, Place::default());
    doc.object_mut(id).unwrap().steps.push(Step::new(modify::Modifier::Subdivision { levels: 1 }));
    let mut work = Work::new(doc);
    work.change("Edit", |state| {
        state.selection.click(id, false);
        state.set_mode(Mode::Edit)
    });
    see(&work, Look::Solid, |seen| {
        assert_eq!(Scene::surface(seen, 0).vertices.len(), 24 * 6, "the finished mesh is drawn");
        assert_eq!(seen.cage(0).faces, 6, "the points of the mesh under it are edited");
        assert_ne!(seen.edited_key(0), Some(Bodies::key(seen, 0)), "so a click asks the mesh under it");
    });
}

#[test]
fn the_uv_map_that_is_worked_on_shows() {
    let mut doc = Doc::default();
    let mut mesh = cube(1.0);
    let corners = mesh.corner_count();
    mesh.set_uv_places("Light", &vec![glam::Vec2::new(0.25, 0.75); corners]);
    doc.add_mesh("Cube", mesh, vec![], None, Place::default());
    let mut work = Work::new(doc);
    let Kind::Mesh(id) = work.doc().objects()[0].kind else { panic!("a mesh") };
    let was = see(&work, Look::Solid, |seen| seen.surface_key(0));
    work.change("Pick a UV map", |state| state.set_uv_map(id, "Light"));
    see(&work, Look::Solid, |seen| {
        assert_ne!(seen.surface_key(0), was, "it is built again");
        assert!(Scene::surface(seen, 0).vertices.iter().all(|v| v.uv == [0.25, 0.25]));
    });
}

#[test]
fn a_sheet_is_painted_where_its_material_is_and_the_rest_stands_in_front() {
    let mut doc = Doc::default();
    let (red, blue) = (doc.add_material("Red"), doc.add_material("Blue"));
    let mut mesh = cube(1.0);
    mesh.layer_mut(MATERIAL, "").copy_from_slice(&[0, 1, 0, 1, 0, 0]);
    doc.add_mesh("Cube", mesh, vec![red, blue], None, Place::default());
    let sheet = doc.add_sheet(red, [64, 64]).unwrap();
    let work = Work::new(doc);
    let mut results = Results::default();
    results.update(work.doc(), None);
    let found = painted(work.state(), &results, sheet, Whose::Shown(None));
    assert_eq!((found.on.len(), found.others.len(), found.lines.len()), (8, 4, 16));
}

#[test]
fn one_material_alone_takes_the_paint_of_a_sheet_that_two_share() {
    let mut doc = Doc::default();
    let (red, blue) = (doc.add_material("Red"), doc.add_material("Blue"));
    let sheet = doc.add_sheet(red, [16, 16]).unwrap();
    doc.material_mut(blue).unwrap().sheet = Some(sheet);
    let mut mesh = cube(1.0);
    mesh.layer_mut(MATERIAL, "").copy_from_slice(&[0, 1, 0, 1, 0, 0]);
    doc.add_mesh("Cube", mesh, vec![red, blue], None, Place::default());
    let work = Work::new(doc);
    let mut results = Results::default();
    results.update(work.doc(), None);
    let count = |only| {
        let made = painted(work.state(), &results, sheet, Whose::Shown(only));
        (made.on.len(), made.others.len())
    };
    assert_eq!([count(None), count(Some(red)), count(Some(blue))], [(12, 0), (8, 4), (4, 8)]);
    let key = |only| painted_key(work.state(), &results, sheet, Whose::Shown(only));
    assert!(key(None) != key(Some(blue)) && key(Some(red)) != key(Some(blue)));
}

#[test]
fn one_object_is_found_whole_also_while_it_is_hidden() {
    let mut doc = Doc::default();
    let red = doc.add_material("Red");
    let sheet = doc.add_sheet(red, [16, 16]).unwrap();
    let place = Place { scale: [-1.0, 1.0, 1.0], ..Place::default() };
    let id = doc.add_mesh("Cube", cube(1.0), vec![red], None, place);
    doc.object_mut(id).unwrap().is_unseen = true;
    let work = Work::new(doc);
    let mut results = Results::default();
    results.update(work.doc(), None);
    let count = |whose| painted(work.state(), &results, sheet, whose).on.len();
    assert_eq!([count(Whose::Shown(None)), count(Whose::One(id)), count(Whose::One(id + 100))], [0, 12, 0]);
    // The outside of a mirrored object is outside.
    for (_, t) in painted(work.state(), &results, sheet, Whose::One(id)).on {
        let normal = (t.at[1] - t.at[0]).cross(t.at[2] - t.at[0]);
        assert!(normal.dot(t.at[0]) > 0.0);
    }
}
