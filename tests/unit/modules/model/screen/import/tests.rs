use super::*;

fn file(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kiln_model_import_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_file_without_names_gives_its_own() {
    let stl = b"solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid x\n";
    let read = read(&file("Roof tile.STL", stl)).unwrap();
    assert_eq!(read.doc.objects()[0].name, "Roof tile");
}
#[test]
fn a_file_says_that_its_materials_are_missing() {
    let read = read(&file("Hut.obj", b"mtllib hut.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl Wood\nf 1 2 3\n")).unwrap();
    assert_eq!(read.left_out.len(), 1);
    assert!(read.left_out[0].contains("hut.mtl"));
}
#[test]
fn every_kind_that_it_reads_is_refused_when_broken() {
    // The engine reads the others, and tests have none.
    for kind in READS.iter().filter(|kind| !["fbx", "dae"].contains(kind)) {
        assert!(read(&file(&format!("broken.{kind}"), b"nonsense")).is_err(), "{kind}");
    }
}
