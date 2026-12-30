use super::{super::tests::cube_in_edit, *};
use crate::{gfx::gfx3d::mesh::layers::HIDDEN, modules::model::doc::work::Work};

fn mesh(work: &Work) -> &Mesh {
    &work.doc().body(work.state().edited().unwrap().1).unwrap().mesh
}
fn choice(work: &Work) -> &Choice {
    work.state().choice(work.state().edited().unwrap().1).unwrap()
}
fn run(work: &mut Work, tool: MeshTool) -> Result<(), Refusal> {
    let done = work.act(&super::super::Action::Mesh(tool));
    assert_eq!(mesh(work).faults(), Vec::<String>::new());
    done
}
/// The face that looks along X.
fn right(m: &Mesh) -> u32 {
    (0..m.face_count() as u32).find(|f| m.face_normal(*f).x > 0.9).unwrap()
}

#[test]
fn extrude_goes_by_metres_of_the_scene() {
    let face = right(mesh(&cube_in_edit([])));
    let mut work = cube_in_edit([face]);
    run(&mut work, MeshTool::Extrude { by: Vec3::X, each: false }).unwrap();
    // The object is twice as wide, so a metre of the scene is half a metre of the mesh.
    assert_eq!(mesh(&work).bounds().unwrap().1.x, 1.0);
    assert_eq!((mesh(&work).face_count(), choice(&work).pieces().len()), (10, 1));
    // One by one, faces go straight out.
    let mut work = cube_in_edit(0..6);
    run(&mut work, MeshTool::Extrude { by: Vec3::Y * 0.25, each: true }).unwrap();
    assert_eq!((mesh(&work).face_count(), choice(&work).pieces().len()), (30, 6));
}
#[test]
fn a_tool_says_what_it_needs() {
    let mut work = cube_in_edit([]);
    assert_eq!(run(&mut work, MeshTool::Poke), Err(NOTHING_CHOSEN));
    work.change("Select", |s| {
        s.set_element(Element::Point);
        s.set_choice(s.edited().unwrap().1, Choice::new(Element::Point, [0]));
    });
    assert_eq!(run(&mut work, MeshTool::Poke), Err(NO_FACES));
    assert_eq!(run(&mut work, MeshTool::Subdivide { cuts: 1 }), Err(NO_EDGES));
    assert!(run(&mut work, MeshTool::LoopCut { edge: 999, cuts: 1, slide: 0.0 }).is_err());
    let mut empty = Work::default();
    assert_eq!(empty.act(&super::super::Action::Mesh(MeshTool::Fill)), Err(NO_MESH));
}
#[test]
fn every_tool_leaves_a_sound_mesh() {
    let how = Bevel { width: 0.1, segments: 2, shape: 0.5, clamp: true };
    let tools = [
        MeshTool::Inset { width: 0.1, depth: 0.1, each: false },
        MeshTool::Bevel { what: What::Edges, how },
        MeshTool::Bevel { what: What::Points, how },
        MeshTool::LoopCut { edge: 0, cuts: 3, slide: 0.2 },
        MeshTool::Slide { share: 0.5 },
        MeshTool::Subdivide { cuts: 2 },
        MeshTool::Merge(MergeTo::Middle),
        MeshTool::Merge(MergeTo::Pieces),
        MeshTool::Merge(MergeTo::Cursor(Vec3::ONE)),
        MeshTool::MergeNear { distance: 0.01 },
        MeshTool::MergeNear { distance: 9.0 },
        MeshTool::Split,
        MeshTool::Dissolve,
        MeshTool::Delete(Delete::Points),
        MeshTool::Delete(Delete::Edges),
        MeshTool::Delete(Delete::Faces),
        MeshTool::Delete(Delete::OnlyFaces),
        MeshTool::Triangulate,
        MeshTool::Quads { flat: 0.1 },
        MeshTool::Poke,
        MeshTool::Flip,
        MeshTool::FaceOut,
        MeshTool::Duplicate { by: Vec3::Y },
        MeshTool::Smooth { share: 0.5, times: 2 },
        MeshTool::Shade { smooth: true },
        MeshTool::Mark { what: Mark::Seam, on: true },
        MeshTool::Mark { what: Mark::Sharp, on: true },
        MeshTool::Hold { what: Hold::Crease, value: 0.5 },
        MeshTool::Hold { what: Hold::BevelWeight, value: 2.0 },
        MeshTool::Material { slot: 1 },
        MeshTool::Hide { others: false },
        MeshTool::Hide { others: true },
        MeshTool::Separate,
    ];
    for tool in tools {
        let mut work = cube_in_edit([0, 2]);
        assert_eq!(run(&mut work, tool.clone()), Ok(()), "{tool:?}");
        let changed = work.next_step(false) == Some(tool.label());
        // What has settings is a step even when it finds nothing to do.
        assert_eq!(changed, !matches!(tool, MeshTool::FaceOut), "{tool:?}");
        if changed {
            work.step(false);
        }
        assert_eq!(mesh(&work).face_count(), 6, "{tool:?} is undone in one step");
    }
}
#[test]
fn what_is_hidden_is_let_go_and_comes_back_chosen() {
    let mut work = cube_in_edit([0]);
    run(&mut work, MeshTool::Hide { others: false }).unwrap();
    assert!(choice(&work).is_empty());
    assert_eq!(mesh(&work).layer(HIDDEN, "").unwrap().iter().filter(|h| **h).count(), 1);
    run(&mut work, MeshTool::Reveal).unwrap();
    assert_eq!(choice(&work).pieces().iter().copied().collect::<Vec<_>>(), [0]);
}
#[test]
fn separate_makes_an_object_that_stands_the_same() {
    use crate::modules::model::doc::steps::{Modifier, Step};
    let mut work = cube_in_edit([0]);
    let steps = vec![Step::new(Modifier::Triangulate)];
    work.change("Modifier", |s| s.doc.object_mut(s.edited().unwrap().0).unwrap().steps = steps.clone());
    run(&mut work, MeshTool::Separate).unwrap();
    assert_eq!((mesh(&work).face_count(), mesh(&work).points().len()), (5, 8));
    let new = work.doc().objects().last().unwrap();
    assert_eq!(new.steps, steps);
    assert_eq!((new.name.as_str(), new.place), ("Box 2", work.doc().objects()[0].place));
    let part = &work.doc().body(work.doc().mesh_of(new.id).unwrap()).unwrap().mesh;
    assert_eq!((part.face_count(), part.points().len()), (1, 4));
    let mut work = cube_in_edit(0..6);
    assert!(run(&mut work, MeshTool::Separate).is_err());
}
#[test]
fn merging_at_the_last_needs_a_last() {
    let mut work = cube_in_edit([]);
    let choose = |work: &mut Work, points: &[u32]| {
        work.change("Select", |s| {
            s.set_element(Element::Point);
            let mut choice = Choice::new(Element::Point, []);
            points.iter().for_each(|p| choice.click(*p, true));
            s.set_choice(s.edited().unwrap().1, choice);
        });
    };
    choose(&mut work, &[0, 1]);
    let place = mesh(&work).point(1);
    run(&mut work, MeshTool::Merge(MergeTo::Active)).unwrap();
    assert_eq!(mesh(&work).points().len(), 7);
    assert!(mesh(&work).points().contains(&place));
}
