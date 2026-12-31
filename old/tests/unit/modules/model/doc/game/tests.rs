use super::*;
use crate::{
    formats::glb,
    gfx::gfx3d::mesh::{layers::UV, modify::BoolOp, shapes::Shape as Solid},
    modules::model::doc::{
        Place,
        collision::Collision,
        steps::{Modifier, Step},
    },
};

fn at(x: f32) -> Place {
    Place { at: [x, 0.0, 0.0], ..Default::default() }
}
fn cube(doc: &mut Doc, name: &str, parent: Option<Id>, x: f32) -> Id {
    doc.add_mesh(name, Solid::Cube { size: 1.0 }.mesh(), vec![], parent, at(x))
}
struct Read {
    root: Value,
    data: Vec<u8>,
}
fn read(doc: &Doc) -> Read {
    let file = doc.glb("test", &Default::default()).unwrap();
    let (root, rest) = glb::split(&file).unwrap();
    Read { root, data: rest.get(8..).unwrap_or_default().to_vec() }
}
impl Read {
    fn node(&self, name: &str) -> &Value {
        self.root["nodes"].as_array().unwrap().iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("no {name}"))
    }
    fn has(&self, name: &str) -> bool {
        self.root["nodes"].as_array().is_some_and(|all| all.iter().any(|n| n["name"] == name))
    }
    fn child(&self, node: &Value, at: usize) -> &Value {
        &self.root["nodes"][node["children"][at].as_u64().unwrap() as usize]
    }
    fn list(&self, key: &str) -> usize {
        self.root[key].as_array().map_or(0, Vec::len)
    }
    fn numbers<T: bytemuck::AnyBitPattern + bytemuck::NoUninit>(&self, accessor: &Value) -> Vec<T> {
        let accessor = &self.root["accessors"][accessor.as_u64().unwrap() as usize];
        let view = &self.root["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
        let at = view["byteOffset"].as_u64().unwrap() as usize;
        bytemuck::pod_collect_to_vec(&self.data[at..at + view["byteLength"].as_u64().unwrap() as usize])
    }
    fn part(&self, node: &str, at: usize) -> &Value {
        &self.root["meshes"][self.node(node)["mesh"].as_u64().unwrap() as usize]["primitives"][at]
    }
    /// The shape that a game bumps into at an object, and the node that stands for it.
    fn bump(&self, object: &str) -> (&Value, &Value) {
        let node = self.node(&format!("{object} collision"));
        let shape = &node["extensions"][BODIES]["collider"]["shape"];
        (&self.root["extensions"][SHAPES]["shapes"][shape.as_u64().unwrap() as usize], node)
    }
}

#[test]
fn a_cube_has_a_point_for_each_corner_of_a_face_and_no_more() {
    let mut doc = Doc::default();
    cube(&mut doc, "Cube", None, 2.0);
    let read = read(&doc);
    let part = read.part("Cube", 0);
    let places: Vec<[f32; 3]> = read.numbers(&part["attributes"]["POSITION"]);
    let normals: Vec<[f32; 3]> = read.numbers(&part["attributes"]["NORMAL"]);
    let indices: Vec<u32> = read.numbers(&part["indices"]);
    assert_eq!((places.len(), normals.len(), indices.len()), (24, 24, 36));
    for t in indices.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(places[i as usize]));
        assert!((b - a).cross(c - a).dot(normals[t[0] as usize].into()) > 0.0, "triangles look the way of their normals");
    }
    assert_eq!(read.node("Cube")["translation"], json!([2.0, 0.0, 0.0]));
    assert!(read.node("Cube")["scale"].is_null());
    let reach = &read.root["accessors"][part["attributes"]["POSITION"].as_u64().unwrap() as usize];
    assert_eq!((&reach["min"], &reach["max"]), (&json!([-0.5, -0.5, -0.5]), &json!([0.5, 0.5, 0.5])));
}

#[test]
fn faces_go_to_their_materials() {
    let mut doc = Doc::default();
    let paint = doc.add_material("Paint");
    let glass = doc.add_material("Glass");
    let _unused = doc.add_material("Never used");
    let m = doc.material_mut(glass).unwrap();
    (m.alpha, m.glow, m.glow_strength) = (AlphaMode::Cutout, [1.0; 3], 3.0);
    let mut mesh = Solid::Cube { size: 1.0 }.mesh();
    mesh.layer_mut(MATERIAL, "")[..2].copy_from_slice(&[1, 9]);
    doc.add_mesh("Box", mesh, vec![paint, glass], None, at(0.0));
    let read = read(&doc);
    let material = |k: usize| &read.root["materials"][read.part("Box", k)["material"].as_u64().unwrap() as usize];
    let names: Vec<&str> = (0..3).map(|k| material(k)["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Paint", "Glass", "No material"], "a place that is not in the list means none");
    assert_eq!(read.list("materials"), 3);
    assert_eq!((&material(1)["alphaMode"], &material(1)["extensions"][STRENGTH]["emissiveStrength"]), (&json!("MASK"), &json!(3.0)));
    assert_eq!(read.root["extensionsUsed"], json!([STRENGTH]));
}

#[test]
fn uvs_count_from_the_top() {
    let mut doc = Doc::default();
    let mut mesh = Solid::Cube { size: 1.0 }.mesh();
    mesh.remove_layer(Role::Uv, crate::gfx::gfx3d::mesh::shapes::FIRST_UV);
    for (name, v) in [("One", 0.25), ("Two", 0.5), ("Three", 0.75)] {
        mesh.layer_mut(UV, name).fill([0.1, v]);
    }
    doc.add_mesh("Box", mesh, vec![], None, at(0.0));
    let read = read(&doc);
    let attributes = &read.part("Box", 0)["attributes"];
    assert_eq!(read.numbers::<[f32; 2]>(&attributes["TEXCOORD_0"])[0], [0.1, 0.75]);
    assert_eq!(read.numbers::<[f32; 2]>(&attributes["TEXCOORD_1"])[0], [0.1, 0.5]);
    assert!(attributes["TEXCOORD_2"].is_null());
}

#[test]
fn linked_copies_share_a_mesh_until_a_modifier_works_in_the_game() {
    let mut doc = Doc::default();
    let wheel = cube(&mut doc, "Wheel", None, 0.0);
    let copies: Vec<Id> = (0..3).map(|_| doc.duplicate(&[wheel], true)[0].1).collect();
    assert_eq!(read(&doc).list("meshes"), 1);
    let round = Step::new(Modifier::Subdivision { levels: 1 });
    doc.object_mut(copies[0]).unwrap().steps = vec![round.clone()];
    doc.object_mut(copies[1]).unwrap().steps = vec![Step { in_game: false, ..round }];
    let read = read(&doc);
    assert_eq!(read.list("meshes"), 2);
    let name = &doc.object(copies[0]).unwrap().name;
    assert_eq!(read.numbers::<u32>(&read.part(name, 0)["indices"]).len(), 24 * 6);
}

#[test]
fn what_is_hidden_stays_out_but_still_cuts() {
    let mut doc = Doc::default();
    let wall = cube(&mut doc, "Wall", None, 0.0);
    let hole = cube(&mut doc, "Hole", None, 0.5);
    let _under = cube(&mut doc, "Under it", Some(hole), 0.0);
    doc.object_mut(hole).unwrap().hidden = true;
    doc.object_mut(wall).unwrap().steps = vec![Step::new(Modifier::Boolean { op: BoolOp::Subtract, with: Some(hole) })];
    let made = read(&doc);
    assert!(made.has("Wall") && !made.has("Hole") && !made.has("Under it"));
    let places: Vec<[f32; 3]> = made.numbers(&made.part("Wall", 0)["attributes"]["POSITION"]);
    assert!(places.iter().all(|p| p[0] < 1e-4), "half of it is cut off");
    doc.object_mut(wall).unwrap().hidden = true;
    assert!(!doc.has_game_meshes());
    assert_eq!(read(&doc).list("nodes"), 0);
}

#[test]
fn folders_and_empties_are_points_to_hang_things_on() {
    let mut doc = Doc::default();
    let folder = doc.add("Van", Kind::Folder, None, at(9.0));
    let body = cube(&mut doc, "Body", Some(folder), 1.0);
    doc.add("Driver", Kind::Empty, Some(body), at(0.5));
    let read = read(&doc);
    let van = read.node("Van");
    assert_eq!(read.root["scenes"][0]["nodes"], json!([0]));
    assert!(van["translation"].is_null(), "a folder has no place");
    assert_eq!(read.child(van, 0)["name"], "Body");
    let driver = read.child(read.child(van, 0), 0);
    assert_eq!((&driver["name"], &driver["translation"]), (&json!("Driver"), &json!([0.5, 0.0, 0.0])));
}

#[test]
fn a_collision_is_a_node_without_the_scale_of_its_object() {
    let mut doc = Doc::default();
    let place = Place { at: [0.0; 3], turn: [0.0, 30.0, 0.0], scale: [2.0, 4.0, 1.0] };
    let post = doc.add_mesh("Post", Solid::Cube { size: 1.0 }.mesh(), vec![], None, place);
    let set = |doc: &mut Doc, c| doc.object_mut(post).unwrap().collision = c;
    assert!(read(&doc).root["extensionsUsed"].is_null());

    set(&mut doc, Collision::Box);
    let made = read(&doc);
    let (shape, node) = made.bump("Post");
    assert_eq!((&shape["type"], &shape["box"]["size"]), (&json!("box"), &json!([2.0, 4.0, 1.0])));
    let scale: Vec<f64> = node["scale"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(scale.iter().zip([0.5, 0.25, 1.0]).all(|(a, b)| (a - b).abs() < 1e-5), "{scale:?}");
    assert_eq!(made.child(made.node("Post"), 0)["name"], "Post collision");
    assert_eq!(made.root["extensionsUsed"], json!([SHAPES, BODIES]));

    set(&mut doc, Collision::Capsule);
    let made = read(&doc);
    let capsule = &made.bump("Post").0["capsule"];
    assert!((capsule["height"].as_f64().unwrap() - 4.0).abs() < 1e-5);

    for (kind, name) in [(Collision::Hull, "convex"), (Collision::Mesh, "trimesh")] {
        set(&mut doc, kind);
        let made = read(&doc);
        let shape = made.bump("Post").0;
        let mesh = &made.root["meshes"][shape[name]["mesh"].as_u64().unwrap() as usize]["primitives"][0];
        let places: Vec<[f32; 3]> = made.numbers(&mesh["attributes"]["POSITION"]);
        assert_eq!(places.len(), 8, "{name}");
        assert!(places.iter().all(|p| (Vec3::from(*p).abs() - Vec3::new(1.0, 2.0, 0.5)).abs().max_element() < 1e-4), "{places:?}");
    }
}

#[test]
fn what_is_only_bumped_into_has_no_mesh_to_see() {
    let mut doc = Doc::default();
    let wall = cube(&mut doc, "Wall", None, 0.0);
    let o = doc.object_mut(wall).unwrap();
    (o.is_unseen, o.collision) = (true, Collision::Box);
    let read = read(&doc);
    assert!(read.node("Wall")["mesh"].is_null() && read.has("Wall collision"));
    assert_eq!(read.list("meshes"), 0);
}

#[test]
fn every_node_has_a_name_of_its_own() {
    let mut doc = Doc::default();
    let one = cube(&mut doc, "Crate", None, 0.0);
    let other = cube(&mut doc, "Crate collision", None, 0.0);
    doc.object_mut(one).unwrap().collision = Collision::Box;
    doc.object_mut(other).unwrap().collision = Collision::Box;
    let read = read(&doc);
    let mut names: Vec<&str> = read.root["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 4);
}

#[test]
fn something_squashed_flat_keeps_its_turn_and_has_no_collision() {
    let mut doc = Doc::default();
    let id = cube(&mut doc, "Sheet", None, 1.0);
    let o = doc.object_mut(id).unwrap();
    (o.place.scale, o.place.turn, o.collision) = ([1.0, 0.0, 1.0], [0.0, 90.0, 0.0], Collision::Box);
    let read = read(&doc);
    let turn = read.node("Sheet")["rotation"].as_array().unwrap();
    assert!(turn.iter().all(Value::is_number) && (turn[1].as_f64().unwrap() - 0.5f64.sqrt()).abs() < 1e-4, "{turn:?}");
    assert!(!read.has("Sheet collision"));
}
#[test]
fn what_is_under_a_picture_stays_where_it_is() {
    let mut doc = Doc::default();
    let group = doc.add("Group", Kind::Empty, None, at(10.0));
    let picture = doc.add("Front view", Kind::Picture(999), Some(group), at(2.0));
    cube(&mut doc, "Box", Some(picture), 1.0);
    let read = read(&doc);
    assert_eq!(read.child(read.node("Group"), 0)["name"], "Box");
    assert_eq!(read.node("Box")["translation"], serde_json::json!([3.0, 0.0, 0.0]));
}
