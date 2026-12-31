use super::{
    super::{Action, tests::cube_in_edit},
    *,
};
use crate::{
    gfx::gfx3d::mesh::shapes::Shape,
    modules::model::doc::{Place, work::Work},
};

fn near(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-4
}
fn at(work: &Work, id: Id) -> Vec3 {
    work.doc().world(id).w_axis.truncate()
}
/// Two cubes at X 1 and X 3; the second hangs under the first. And one alone in a folder, at Z 4.
fn scene() -> (Work, [Id; 4]) {
    let mut doc = Doc::default();
    let place = |x: f32, z: f32| Place { at: [x, 0.0, z], ..Default::default() };
    let shape = || Shape::Cube { size: 1.0 }.mesh();
    let a = doc.add_mesh("A", shape(), vec![], None, place(1.0, 0.0));
    let b = doc.add_mesh("B", shape(), vec![], Some(a), place(2.0, 0.0));
    let folder = doc.add("Folder", Kind::Folder, None, Place::default());
    let c = doc.add_mesh("C", shape(), vec![], Some(folder), place(0.0, 4.0));
    (Work::new(doc), [a, b, folder, c])
}
fn select(work: &mut Work, ids: &[Id]) {
    work.change("Select", |s| s.selection.set(ids.iter().copied()));
}
fn quarter() -> Change {
    Change::Turn { axis: Vec3::Y, angle: std::f32::consts::FRAC_PI_2 }
}

#[test]
fn what_hangs_under_another_goes_only_once() {
    let (mut work, [a, b, folder, c]) = scene();
    select(&mut work, &[a, b, folder]);
    work.act(&Action::Transform(Transform::new(Change::Move(Vec3::Y)))).unwrap();
    assert!(near(at(&work, a), Vec3::new(1.0, 1.0, 0.0)) && near(at(&work, b), Vec3::new(3.0, 1.0, 0.0)));
    assert!(near(at(&work, c), Vec3::new(0.0, 1.0, 4.0)), "what is in a folder goes with it");
}
#[test]
fn objects_turn_about_the_pivot_or_each_about_its_own() {
    let (mut work, [a, _, _, c]) = scene();
    select(&mut work, &[a, c]);
    let about = centre(work.state(), Pivot::Middle, Vec3::ZERO).unwrap();
    assert!(near(about, Vec3::new(0.5, 0.0, 2.0)));
    work.act(&Action::Transform(Transform { change: quarter(), about: Some(Vec3::ZERO), falloff: None })).unwrap();
    assert!(near(at(&work, a), Vec3::NEG_Z) && near(at(&work, c), Vec3::X * 4.0));
    work.act(&Action::Transform(Transform { change: quarter(), about: None, falloff: None })).unwrap();
    assert!(near(at(&work, a), Vec3::NEG_Z) && near(at(&work, c), Vec3::X * 4.0));
}
#[test]
fn pivots() {
    let (mut work, [a, _, _, c]) = scene();
    assert_eq!(centre(work.state(), Pivot::Cursor, Vec3::ONE), None, "nothing is selected");
    work.change("Select", |s| {
        s.selection.click(a, false);
        s.selection.click(c, true);
    });
    assert_eq!(centre(work.state(), Pivot::Cursor, Vec3::ONE), Some(Vec3::ONE));
    assert!(near(centre(work.state(), Pivot::Active, Vec3::ZERO).unwrap(), Vec3::Z * 4.0));
    // In Edit mode: the cube stands at Y 1. Its chosen face is the pivot.
    let work = cube_in_edit([0]);
    let middle = centre(work.state(), Pivot::Middle, Vec3::ZERO).unwrap();
    assert!(near(middle, centre(work.state(), Pivot::Bounds, Vec3::ZERO).unwrap()));
    assert!((middle - Vec3::Y).abs().max_element() > 0.4, "{middle}");
}
#[test]
fn points_move_by_metres_of_the_scene() {
    let mut work = cube_in_edit([0]);
    let before = centre(work.state(), Pivot::Middle, Vec3::ZERO).unwrap();
    let by = Vec3::new(1.0, 2.0, 3.0);
    work.act(&Action::Transform(Transform::new(Change::Move(by)))).unwrap();
    assert!(near(centre(work.state(), Pivot::Middle, Vec3::ZERO).unwrap(), before + by));
}
#[test]
fn separate_pieces_turn_each_about_its_own_middle() {
    // Two opposite faces of the cube, which share no point: each grows in place.
    let m = Shape::Cube { size: 1.0 }.mesh();
    let facing = |x: f32| (0..6).find(|f| m.face_normal(*f).x * x > 0.9).unwrap();
    let mut work = cube_in_edit([facing(1.0), facing(-1.0)]);
    let change = Change::Scale { by: Vec3::splat(0.5), axes: WORLD };
    work.act(&Action::Transform(Transform { change, about: None, falloff: None })).unwrap();
    let mesh = &work.doc().body(work.state().edited().unwrap().1).unwrap().mesh;
    let (low, high) = mesh.bounds().unwrap();
    assert!(near(high, Vec3::new(0.5, 0.25, 0.25)) && near(low, -high));
}
#[test]
fn soft_falloff_takes_near_points_along() {
    let mut doc = Doc::default();
    let id = doc.add_mesh("Grid", Shape::Grid { size: 4.0, across: 4, deep: 4 }.mesh(), vec![], None, Place::default());
    let mut work = Work::new(doc);
    let corner = |work: &Work| {
        let m = &work.doc().body(work.doc().mesh_of(id).unwrap()).unwrap().mesh;
        (0u32..).zip(m.points()).min_by(|a, b| (a.1.x + a.1.z).total_cmp(&(b.1.x + b.1.z))).unwrap().0
    };
    let corner = corner(&work);
    work.change("Select", |s| {
        s.selection.click(id, false);
        s.set_mode(Mode::Edit);
        s.set_choice(s.edited().unwrap().1, Choice::new(Element::Point, [corner]));
    });
    for connected in [false, true] {
        let falloff = Some(Falloff { shape: PropShape::Linear, radius: 2.0, connected });
        work.try_out(&Action::Transform(Transform { change: Change::Move(Vec3::Y), about: Some(Vec3::ZERO), falloff })).unwrap();
        let m = &work.doc().body(work.state().edited().unwrap().1).unwrap().mesh;
        let height = |x: f32, z: f32| m.points().iter().find(|p| p.x == x - 2.0 && p.z == z - 2.0).unwrap().y;
        assert_eq!((height(0.0, 0.0), height(1.0, 0.0), height(2.0, 0.0)), (1.0, 0.5, 0.0));
        // Diagonally it is further along the edges than through the air.
        assert_eq!(height(1.0, 1.0) > 0.0, !connected);
    }
}
#[test]
fn axes_follow_what_is_chosen() {
    let cam = Cam::default();
    let m = Shape::Cube { size: 1.0 }.mesh();
    let right = (0..6).find(|f| m.face_normal(*f).x > 0.9).unwrap();
    let work = cube_in_edit([right]);
    assert!(near(axes(work.state(), Orient::Normal, &cam)[1], Vec3::X), "Y points out of the face");
    assert_eq!(axes(work.state(), Orient::Global, &cam), WORLD);
    let [x, y, z] = axes(work.state(), Orient::View, &cam);
    assert!(near(x.cross(y), z));
    // An object that is squashed flat still has axes.
    assert_eq!(upright([Vec3::ZERO; 3]), WORLD);
}
