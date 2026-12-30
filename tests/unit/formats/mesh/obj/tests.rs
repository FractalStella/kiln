use super::*;

const SLOPE: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvn 0 0 1\n";

#[test]
fn numbers_count_from_the_start_or_back_from_the_end() {
    let (parts, _) = read("v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3 -2 -1\nl 1 2\n", "x").unwrap();
    assert_eq!((parts[0].faces[0].points.as_slice(), parts[0].edges.as_slice()), (&[0, 1, 2][..], &[[0, 1]][..]));
    assert!(read("f 1 2 3", "x").is_err());
}
#[test]
fn uvs_and_normals_need_every_corner() {
    let read = |face: &str| read(&format!("{SLOPE}{face}"), "x").unwrap().0.remove(0).faces.remove(0);
    let whole = read("f 1/1/1 2/2/1 3/1/1");
    assert_eq!((whole.uvs.len(), whole.normals.len()), (3, 3));
    let half = read("f 1//1 2/2/1 3/1/1");
    assert_eq!((half.uvs.len(), half.normals.len()), (0, 3));
}
#[test]
fn what_is_written_comes_back() {
    let (mut parts, _) = read(&format!("{SLOPE}usemtl red\nf 1/1/1 2/2/1 3/1/1\no other thing\nv 5 5 5\nl 1 4\n"), "first").unwrap();
    assert_eq!(parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["first", "other thing"]);
    let (back, libraries) = read(&write(&parts, "a.mtl"), "x").unwrap();
    parts[1].name = clean(&parts[1].name);
    assert_eq!(libraries, ["a.mtl"]);
    assert_eq!(back, parts);
}
#[test]
fn materials_come_back() {
    let all = vec![Material {
        name: "red".into(),
        colour: Some([1.0, 0.0, 0.5]),
        picture: Some("red.png".into()),
        normal: Some("bumps.png".into()),
        rough: Some(0.25),
        glow: Some([0.0, 2.0, 0.0]),
        ..Default::default()
    }];
    assert_eq!(materials(&write_materials(&all)), all);
    assert_eq!(materials("newmtl a\nmap_Bump -bm 0.5 tex dir\\n.png")[0].normal.as_deref(), Some("tex dir/n.png"));
}
#[test]
fn a_file_brings_the_materials_beside_it() {
    let dir = std::env::temp_dir().join(format!("kiln_obj_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.obj"), format!("mtllib here.mtl\nmtllib gone.mtl\n{SLOPE}usemtl Red\nf 1 2 3\n")).unwrap();
    std::fs::write(dir.join("here.mtl"), "newmtl Red\nKd 1 0 0\n").unwrap();
    let file = open(&dir.join("a.obj"), "a").unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((file.parts.len(), file.missing.as_slice()), (1, &["gone.mtl".to_owned()][..]));
    assert_eq!(file.materials[0].colour, Some([1.0, 0.0, 0.0]));
}
#[test]
fn a_file_cannot_name_materials_somewhere_else() {
    let dir = std::env::temp_dir().join(format!("kiln_obj_full_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let library = dir.join("here.mtl");
    std::fs::write(&library, "newmtl Red\n").unwrap();
    std::fs::write(dir.join("a.obj"), format!("mtllib {}\n{SLOPE}f 1 2 3\n", library.display())).unwrap();
    let file = open(&dir.join("a.obj"), "a").unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((file.materials.len(), file.missing.len()), (0, 1));
}
