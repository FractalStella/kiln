use super::*;
fn scene() -> (BuildScene, Shared) {
    let mut s = BuildScene::default();
    let mut sh = Shared::default();
    let tex = sh.add_texture("wood", 2, 2, vec![200; 16]);
    let mat = s.new_material("wood", Some(tex));
    let mut mesh = make_box(2.0, 4.0, 6.0);
    for f in mesh.faces.iter_mut() {
        f.m = Some(mat);
    }
    let id = s.add_mesh_object("a crate", mesh);
    s.obj_mut(id).unwrap().pos = [10.0, 0.0, 0.0];
    (s, sh)
}
#[test]
fn obj_has_points_materials_and_pictures_and_reads_back() {
    let (s, sh) = scene();
    let out = obj_out(&s, &sh, "crate.mtl");
    assert_eq!(out.obj.lines().filter(|l| l.starts_with("v ")).count(), 8);
    assert_eq!(out.obj.lines().filter(|l| l.starts_with("f ")).count(), 6);
    assert_eq!(out.obj.lines().filter(|l| l.starts_with("vt ")).count(), 24);
    assert!(out.mtl.contains("map_Kd wood.png") && out.obj.contains("mtllib crate.mtl") && out.obj.contains("o a_crate"));
    assert_eq!(out.pictures.len(), 1);
}
#[test]
fn obj_comes_back_with_the_same_faces_materials_and_uvs() {
    let (s, sh) = scene();
    let out = obj_out(&s, &sh, "crate.mtl");
    let (parts, libraries) = obj::read(&out.obj, "crate").unwrap();
    assert_eq!(libraries, vec!["crate.mtl".to_string()]);
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].name, "a_crate");
    let mesh = mesh_of(parts[0].clone());
    assert_eq!((mesh.verts.len(), mesh.faces.len()), (8, 6));
    assert!(mesh.faces.iter().all(|f| !f.tx.auto && f.m == Some(0)));
    let materials = obj::materials(&out.mtl);
    assert_eq!(materials.len(), 1);
    assert_eq!(materials[0].picture.as_deref(), Some("wood.png"));
}
#[test]
fn stl_goes_out_z_up_and_comes_back_the_same_size() {
    let (s, _) = scene();
    let bytes = stl_out(&s, 1.0);
    assert_eq!(bytes.len(), 84 + 12 * 50);
    let back = mesh_of(stl::read(&bytes, 1.0).unwrap());
    assert_eq!((back.verts.len(), back.faces.len()), (8, 12));
    let b = back.bounds();
    assert!(
        (b.min - Vec3::new(9.0, -2.0, -3.0)).length() < 1e-4 && (b.max - Vec3::new(11.0, 2.0, 3.0)).length() < 1e-4,
        "{:?} {:?}",
        b.min,
        b.max
    );
}
#[test]
fn ply_keeps_faces_and_colours_in_both_forms() {
    let (mut s, _) = scene();
    let id = s.objects[0].id;
    for f in s.obj_mut(id).unwrap().mesh_mut().faces.iter_mut() {
        f.c = Some(vec![[1.0, 0.0, 0.0]; f.v.len()]);
    }
    let back = mesh_of(ply::read(&ply_out(&s)).unwrap());
    assert_eq!((back.verts.len(), back.faces.len()), (8, 6));
    assert!(back.faces[0].c.as_ref().unwrap()[0][0] > 0.99 && back.faces[0].c.as_ref().unwrap()[0][1] < 0.01);
    assert!((back.bounds().max - Vec3::new(11.0, 2.0, 3.0)).length() < 1e-4);
    let cloud = "ply\nformat ascii 1.0\nelement vertex 2\nproperty float x\nproperty float y\nproperty float z\nend_header\n0 0 0\n1 0 0\n";
    assert_eq!(mesh_of(ply::read(cloud.as_bytes()).unwrap()).wires.len(), 2);
}
