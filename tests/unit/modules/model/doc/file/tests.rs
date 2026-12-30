use super::{super::tests::*, *};
use crate::modules::model::doc::Place;
use std::collections::HashMap;

fn saved(doc: &Doc) -> HashMap<String, Vec<u8>> {
    let mut out = Entries::new();
    doc.save(&mut out);
    out.into_vec().into_iter().collect()
}
fn names(doc: &Doc) -> Vec<&str> {
    doc.objects().iter().map(|o| o.name.as_str()).collect()
}

#[test]
fn a_scene_comes_back_as_it_was() {
    let (mut doc, [folder, body, wheel]) = scene();
    let paint = doc.add_material("Paint");
    doc.materials[0].colour = [0.1, 0.2, 0.3];
    let mesh = doc.mesh_of(body).unwrap();
    doc.body_mut(mesh).unwrap().slots.push(paint);
    doc.object_mut(folder).unwrap().locked = true;
    let linked = doc.duplicate(&[wheel], true)[0].1;
    let mut back = Doc::load(&Loaded(&saved(&doc))).unwrap();
    assert_eq!((back.objects(), &back.materials), (doc.objects(), &doc.materials));
    assert_eq!(back.mesh_of(linked), back.mesh_of(wheel));
    let (a, b) = (back.body(mesh).unwrap(), doc.body(mesh).unwrap());
    assert_eq!((a.mesh.points(), &a.slots), (b.mesh.points(), &b.slots));
    let new = back.add("New", Kind::Empty, None, Place::default());
    assert!(new > linked, "numbers go on where they stopped");
}
#[test]
fn a_file_without_a_scene_is_none() {
    assert!(Doc::load(&Loaded(&HashMap::new())).is_none());
    assert_eq!(Doc::load(&Loaded(&saved(&Doc::default()))).unwrap().objects(), []);
}
#[test]
fn a_damaged_file_gives_what_can_be_saved() {
    let (doc, [_, body, wheel]) = scene();
    let mut file = saved(&doc);
    file.insert(mesh_entry(doc.mesh_of(body).unwrap()), vec![1, 2, 3]);
    let back = Doc::load(&Loaded(&file)).unwrap();
    assert_eq!(names(&back), ["Van", "Body", "Wheel"]);
    assert!(back.body(back.mesh_of(body).unwrap()).unwrap().mesh.points().is_empty());
    assert_eq!(back.body(back.mesh_of(wheel).unwrap()).unwrap().mesh.points().len(), 8);

    let object = |id: Id, kind: &str, parent: Id| format!(r#"{{"id":{id},"name":"o{id}","kind":{kind},"parent":{parent}}}"#);
    let objects = [
        object(1, r#""Folder""#, 2),
        object(2, r#""Folder""#, 1),
        object(3, r#""Empty""#, 3),
        object(4, r#""Empty""#, 77),
        object(5, r#"{"Mesh":9}"#, 1),
        object(1, r#""Empty""#, 4),
        object(6, r#""Empty""#, 4),
    ];
    let scene = format!(r#"{{"objects":[{}]}}"#, objects.join(","));
    let mut back = Doc::load(&Loaded(&HashMap::from([(SCENE.to_string(), scene.into_bytes())]))).unwrap();
    assert_eq!(names(&back), ["o1", "o2", "o3", "o4", "o6"], "no mesh 9, and one number 1");
    assert_eq!(back.worlds().len(), 5);
    assert_eq!(back.object(6).unwrap().parent, Some(4));
    assert_eq!(back.add("x", Kind::Empty, None, Place::default()), 7);
}
#[test]
fn a_reference_picture_is_saved_as_the_file_it_came_from() {
    use crate::modules::model::doc::pictures::{Shows, tests::file};
    let mut doc = Doc::default();
    let id = doc.add_picture("Van", file(), Shows::Front).unwrap();
    let picture = doc.picture_of(id).unwrap();
    doc.picture_mut(picture).unwrap().set_strength(0.25);
    let mut entries = saved(&doc);
    let back = Doc::load(&Loaded(&entries)).unwrap();
    assert_eq!(back.picture(picture).map(|p| (p.strength(), (*p.file).clone())), Some((0.25, file())));
    entries.remove(&picture_entry(picture));
    assert!(Doc::load(&Loaded(&entries)).unwrap().objects().is_empty(), "nothing is left to show");
}
/// A later version may read it, so opening and saving must not lose the file.
#[test]
fn a_reference_picture_that_cannot_be_read_is_kept() {
    use crate::modules::model::doc::pictures::{Shows, tests::file};
    let mut doc = Doc::default();
    let id = doc.add_picture("Van", file(), Shows::Front).unwrap();
    let picture = doc.picture_of(id).unwrap();
    let mut entries = saved(&doc);
    entries.insert(picture_entry(picture), b"odd".to_vec());
    let back = Doc::load(&Loaded(&entries)).unwrap();
    assert!(back.object(id).is_some());
    assert_eq!(saved(&back)[&picture_entry(picture)], b"odd");
}
