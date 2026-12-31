use super::*;
use crate::{
    formats::mesh::Face,
    gfx::gfx3d::mesh::shapes::Shape,
    modules::model::doc::{NO_MATERIAL, collision::Collision},
};
use serde_json::json;

fn at(x: f32) -> Place {
    Place { at: [x, 0.0, 0.0], ..Default::default() }
}
/// The scene after a way through a .glb file.
fn through(doc: &Doc) -> Doc {
    let read = Imported::from_gltf(&doc.glb("x", &Default::default()).unwrap(), None).unwrap();
    assert_eq!(read.left_out, [] as [&str; 0]);
    read.doc
}
fn named<'a>(doc: &'a Doc, name: &str) -> &'a Object {
    doc.objects().iter().find(|o| o.name == name).unwrap_or_else(|| panic!("no {name}"))
}
fn mesh<'a>(doc: &'a Doc, name: &str) -> &'a Mesh {
    &doc.body(doc.mesh_of(named(doc, name).id).unwrap()).unwrap().mesh
}

#[test]
fn a_scene_comes_back_from_its_own_file() {
    let mut doc = Doc::default();
    let red = doc.add_material("Red");
    let m = doc.material_mut(red).unwrap();
    (m.colour, m.roughness, m.metal, m.glow, m.glow_strength) = ([1.0, 0.0, 0.0], 0.25, 1.0, [0.0, 1.0, 0.0], 2.0);
    let look = m.clone();
    let car = doc.add("Car", Kind::Empty, None, at(3.0));
    let wheel =
        doc.add_mesh("Wheel", Shape::Cylinder { radius: 0.5, height: 0.2, sides: 16, filled: true }.mesh(), vec![red], Some(car), at(1.0));
    doc.object_mut(wheel).unwrap().collision = Collision::Hull;
    let copy = doc.duplicate(&[wheel], true)[0].1;
    doc.object_mut(copy).unwrap().place = at(-1.0);

    let back = through(&doc);
    assert_eq!(back.objects().iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["Car", "Wheel", "Wheel 2"]);
    let car = named(&back, "Car");
    assert_eq!((car.kind, car.place), (Kind::Empty, at(3.0)));
    let wheel = named(&back, "Wheel");
    assert_eq!((wheel.parent, wheel.place, wheel.collision), (Some(car.id), at(1.0), Collision::Hull));
    assert_eq!(wheel.kind, named(&back, "Wheel 2").kind, "linked copies stay linked");
    assert_eq!(mesh(&back, "Wheel").points().len(), 32, "the triangles share their points again");
    let material = &back.materials[0];
    assert_eq!((material.name.as_str(), material.metal, material.glow_strength), ("Red", 1.0, 2.0));
    assert!((Vec3::from(material.colour) - Vec3::from(look.colour)).abs().max_element() < 1e-3);
}

#[test]
fn smooth_faces_and_hard_edges_come_from_the_normals() {
    let mut doc = Doc::default();
    let sides = 16;
    let mut barrel = Shape::Cylinder { radius: 0.5, height: 1.0, sides, filled: true }.mesh();
    barrel.layer_mut(SMOOTH, "").fill(true);
    let rim: Vec<bool> = barrel.edges().iter().map(|(a, b)| barrel.point(*a).y == barrel.point(*b).y).collect();
    barrel.layer_mut(SHARP, "").copy_from_slice(&rim);
    doc.add_mesh("Barrel", barrel, vec![], None, at(0.0));
    doc.add_mesh("Box", Shape::Cube { size: 1.0 }.mesh(), vec![], None, at(0.0));
    let back = through(&doc);

    let barrel = mesh(&back, "Barrel");
    let smooth = barrel.layer(SMOOTH, "").unwrap();
    let is_side = |f: u32| barrel.face_normal(f).y.abs() < 0.5;
    assert!((0..barrel.face_count() as u32).all(|f| smooth[f as usize] == is_side(f)), "the lids are flat");
    let sharp = barrel.layer(SHARP, "").map_or(0, |s| s.iter().filter(|s| **s).count());
    assert_eq!(sharp, 0, "a flat face needs no hard edge around it");
    let normals = barrel.corner_normals();
    assert!(barrel.corners(0).len() == 3 && normals.iter().all(|n| n.y.abs() < 1e-3 || n.y.abs() > 0.999));
    assert!(mesh(&back, "Box").layer(SMOOTH, "").is_none());
}

#[test]
fn an_edge_between_two_bent_parts_stays_hard() {
    // Two smooth strips that meet in a fold.
    let mut doc = Doc::default();
    let point = |k: i32, z: f32| Vec3::new(k as f32, [1.0, 1.2, 0.0, 1.2, 1.0][(k + 2) as usize], z);
    let points = (-2..=2).flat_map(|k| [point(k, 0.0), point(k, 1.0)]).collect();
    let faces: Vec<[u32; 4]> = (0..4).map(|k| [2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2]).collect();
    let mut strip = Mesh::new(points, &[], faces).0;
    strip.layer_mut(SMOOTH, "").fill(true);
    let fold = strip.edges().iter().position(|e| *e == (4, 5)).unwrap();
    strip.layer_mut(SHARP, "")[fold] = true;
    doc.add_mesh("Strip", strip, vec![], None, at(0.0));
    let back = through(&doc);
    let strip = mesh(&back, "Strip");
    let hard: Vec<Vec3> = strip
        .edges()
        .iter()
        .zip(strip.layer(SHARP, "").unwrap())
        .filter(|(_, s)| **s)
        .map(|((a, b), _)| (strip.point(*a) + strip.point(*b)) / 2.0)
        .collect();
    assert_eq!(hard, [Vec3::new(0.0, 0.0, 0.5)]);
}

#[test]
fn uv_maps_and_colours_come_back() {
    let mut doc = Doc::default();
    let mut cube = Shape::Cube { size: 1.0 }.mesh();
    cube.layer_mut(UV, "Light").fill([0.25, 0.75]);
    cube.layer_mut(COLOUR, "Paint").fill([1.0, 0.5, 0.0, 1.0]);
    doc.add_mesh("Cube", cube, vec![], None, at(0.0));
    let back = through(&doc);
    let cube = mesh(&back, "Cube");
    assert!(cube.layer(UV, FIRST_UV).unwrap().iter().any(|uv| *uv != [0.0; 2]));
    assert!(cube.layer(UV, "UVMap 2").unwrap().iter().all(|uv| *uv == [0.25, 0.75]));
    assert!(cube.layer(COLOUR, PAINT).unwrap().iter().all(|c| *c == [1.0, 0.5, 0.0, 1.0]));
}

fn gltf(nodes: Value, more: Value) -> Vec<u8> {
    let mut root = json!({"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": nodes});
    for (key, value) in more.as_object().unwrap() {
        root[key] = value.clone();
    }
    serde_json::to_vec(&root).unwrap()
}

#[test]
fn bones_lights_and_animations_are_left_out_and_named() {
    let nodes = json!([
        {"name": "Hero", "children": [1, 3]},
        {"name": "Hip", "translation": [0.0, 1.0, 0.0], "children": [2]},
        {"name": "Sword", "translation": [0.0, 1.0, 0.0]},
        {"name": "Eye", "camera": 0},
    ]);
    let camera = json!([{"type": "perspective", "perspective": {"yfov": 1.0, "znear": 0.1}}]);
    let read = Imported::from_gltf(&gltf(nodes, json!({"skins": [{"joints": [1]}], "cameras": camera})), None).unwrap();
    let names: Vec<&str> = read.doc.objects().iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["Hero", "Sword"]);
    assert_eq!(named(&read.doc, "Sword").place.at, [0.0, 2.0, 0.0], "it stays where the bone held it");
    assert_eq!(read.left_out.len(), 2, "{:?}", read.left_out);
}

#[test]
fn a_broken_file_is_refused() {
    assert!(Imported::from_gltf(b"nonsense", None).is_err());
    assert!(Imported::from_gltf(&gltf(json!([{"camera": 7}]), json!({})), None).is_err());
    // A node under itself.
    let read = Imported::from_gltf(&gltf(json!([{"name": "A", "children": [1]}, {"name": "B", "children": [0]}]), json!({})), None);
    assert!(read.is_err() || read.unwrap().doc.objects().len() == 2);
}

#[test]
fn a_plain_mesh_keeps_its_faces_and_finds_its_materials() {
    let face =
        |points: &[u32], material| Face { points: points.to_vec(), uvs: vec![[0.5, 0.5]; points.len()], material, ..Default::default() };
    let part = Part {
        name: "Roof".into(),
        points: vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.5, 2.0, 0.0]],
        // The second has a point twice, so it is no face.
        faces: vec![face(&[0, 1, 2, 3], 0), face(&[0, 1, 1], 1), face(&[3, 2, 4], 1)],
        materials: vec!["".into(), "Tiles".into()],
        ..Default::default()
    };
    let tiles =
        obj::Material { name: "Tiles".into(), colour: Some([1.0, 0.0, 0.0]), picture: Some("tiles.png".into()), ..Default::default() };
    let read = Imported::from_parts(vec![part.clone(), part], &[tiles]);
    assert_eq!((read.doc.materials.len(), read.left_out.len()), (1, 1));
    let roof = mesh(&read.doc, "Roof");
    assert_eq!((roof.face_count(), roof.face(0).len()), (2, 4));
    assert_eq!(roof.layer(MATERIAL, "").unwrap(), [0, 1]);
    let slots = &read.doc.body(read.doc.mesh_of(named(&read.doc, "Roof 2").id).unwrap()).unwrap().slots;
    assert_eq!(slots, &[NO_MATERIAL, read.doc.materials[0].id]);
    assert_eq!(read.doc.materials[0].colour, [1.0, 0.0, 0.0]);
}

#[test]
fn what_is_taken_in_gets_numbers_and_names_of_its_own() {
    let mut here = Doc::default();
    let red = here.add_material("Red");
    here.add_mesh("Crate", Shape::Cube { size: 1.0 }.mesh(), vec![red], None, at(0.0));
    let mut other = Doc::default();
    let folder = other.add("Things", Kind::Folder, None, at(0.0));
    let same = other.add_material("Red");
    let own = other.add_material("Blue");
    other.add_mesh("Crate", Shape::Cube { size: 2.0 }.mesh(), vec![own, same], Some(folder), at(5.0));

    let roots = here.take_in(other).roots;
    assert_eq!(roots, [named(&here, "Things").id]);
    let new = named(&here, "Crate 2");
    assert_eq!((new.parent, new.place), (Some(roots[0]), at(5.0)));
    assert_eq!(here.materials.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Red", "Blue"]);
    assert_eq!(here.body(here.mesh_of(new.id).unwrap()).unwrap().slots, [here.materials[1].id, red]);
    let mut ids: Vec<Id> = here.objects().iter().map(|o| o.id).chain(here.materials.iter().map(|m| m.id)).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 5);
}

#[test]
fn a_mesh_on_bones_stands_where_they_hold_it() {
    // A square of one triangle's points, and the matrix that takes them back to the bone.
    let mut bytes: Vec<u8> = vec![];
    let mut write = |numbers: &[f32]| numbers.iter().for_each(|v| bytes.extend(v.to_le_bytes()));
    write(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    write(&Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0)).to_cols_array());
    let nodes = json!([
        {"name": "Rig", "scale": [0.01, 0.01, 0.01], "children": [1, 2]},
        {"name": "Hip", "scale": [100.0, 100.0, 100.0], "translation": [0.0, 500.0, 0.0]},
        {"name": "Body", "mesh": 0, "skin": 0, "translation": [9.0, 9.0, 9.0]},
    ]);
    let more = json!({
        "skins": [{"joints": [1], "inverseBindMatrices": 1}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "buffers": [{"byteLength": bytes.len()}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36}, {"buffer": 0, "byteOffset": 36, "byteLength": 64}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0]},
            {"bufferView": 1, "componentType": 5126, "count": 1, "type": "MAT4"},
        ],
    });
    let file = |bytes: &[u8]| {
        let root: Value = serde_json::from_slice(&gltf(nodes.clone(), more.clone())).unwrap();
        let head = [(bytes.len() as u32).to_le_bytes(), *b"BIN\0"].concat();
        glb::join(&root, &[&head, bytes].concat()).unwrap()
    };
    let read = Imported::from_gltf(&file(&bytes), None).unwrap();
    let body = named(&read.doc, "Body");
    let off = Vec3::from(body.place.at) - Vec3::new(0.0, 4.0, 0.0);
    assert!(off.length() < 1e-3 && (body.place.scale[0] - 1.0).abs() < 1e-3 && body.parent.is_none(), "{:?}", body.place);

    bytes[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(Imported::from_gltf(&file(&bytes), None).is_err());
}
#[test]
fn a_very_deep_file_does_not_end_kiln() {
    let deep = 20_000;
    let nodes: Vec<Value> = (0..deep).map(|i| if i + 1 < deep { json!({"children": [i + 1]}) } else { json!({}) }).collect();
    assert_eq!(Imported::from_gltf(&gltf(nodes.into(), json!({})), None).unwrap().doc.objects().len(), deep);
}
#[test]
fn what_is_under_a_collision_is_still_brought_in() {
    let nodes = json!([
        {"name": "Crate", "children": [1]},
        {"translation": [1.0, 0.0, 0.0], "children": [2], "extensions": {"OMI_physics_body": {"collider": {"shape": 0}}}},
        {"name": "Lid", "translation": [0.0, 1.0, 0.0]},
    ]);
    let more = json!({"extensions": {"OMI_physics_shape": {"shapes": [{"type": "box"}]}}});
    let doc = Imported::from_gltf(&gltf(nodes, more), None).unwrap().doc;
    assert_eq!(named(&doc, "Crate").collision, Collision::Box);
    assert_eq!((named(&doc, "Lid").place.at, named(&doc, "Lid").parent), ([1.0, 1.0, 0.0], Some(named(&doc, "Crate").id)));
}
