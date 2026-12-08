use super::*;
use crate::gfx::scene3d::{emesh::make_box, model::BuildScene};
use crate::texgen::anim::{QuickOpts, build_quick};
fn setup() -> (Shared, BuildScene, HashMap<u32, Arc<Graph>>, Vec<Item>) {
    let mut s = Shared::default();
    let a = s.add_texture("Brick wall", 8, 8, vec![200; 256]);
    let _b = s.add_texture("Brick wall", 4, 4, vec![100; 64]);
    let mut sc = BuildScene::default();
    let m = sc.new_material("wall mat", Some(a));
    let id = sc.add_mesh_object("Crate", make_box(1.0, 1.0, 1.0));
    for f in sc.obj_mut(id).unwrap().mesh_mut().faces.iter_mut() {
        f.m = Some(m);
    }
    let mut an = HashMap::new();
    an.insert(a, Arc::new(build_quick(&QuickOpts { kind: "scroll".into(), ..Default::default() }).unwrap()));
    let ids: HashMap<u32, String> = an.keys().map(|k| (*k, "scroll".to_string())).collect();
    let items = super::super::items::build_items(&s, &sc, &ids, &[], &[]);
    (s, sc, an, items)
}
#[test]
fn provided_resources_get_project_paths() {
    let root = std::env::temp_dir().join("kiln-respath");
    let b = with_res_paths(&root, "textures/a.tres", b"path=\"{{RES}}a.png\"");
    assert_eq!(String::from_utf8(b).unwrap(), "path=\"res://textures/a.png\"");
    assert_eq!(with_res_paths(&root, "x/y.png", b"{{RES}}"), b"{{RES}}".to_vec());
    assert_eq!(String::from_utf8(with_res_paths(&root, "ui/m.tscn", b"p=\"{{RES}}/m.gd\"")).unwrap(), "p=\"res://ui/m.gd\"");
}
#[test]
fn plan_layout_and_unique_names() {
    let (s, sc, an, items) = setup();
    let mut p = Plan::new(&s, &sc, &an, ExportOpts::default());
    for it in &items {
        p.add_item(it, &[]);
    }
    p.add_level();
    let paths: Vec<&str> = p.entries.iter().map(|e| e.path.as_str()).collect();
    assert!(paths.contains(&"textures/Brick_wall.png") && paths.contains(&"textures/Brick_wall_2.png"), "{paths:?}");
    assert!(
        paths.iter().any(|p| p.starts_with("textures/animated/Brick_wall_sheet_4x4"))
            && paths.contains(&"shaders/Brick_wall_anim.gdshader")
            && paths.contains(&"materials/wall_mat.tres")
            && paths.contains(&"models/Crate.glb")
    );
    let set: HashSet<&&str> = paths.iter().collect();
    assert_eq!(set.len(), paths.len());
    assert!(paths.iter().any(|p| p.starts_with("levels/")));
}
#[test]
fn run_writes_files_and_index() {
    let (s, sc, an, items) = setup();
    let mut o = ExportOpts::default();
    o.sheet = false;
    o.frames = false;
    o.res = "res://assets".into();
    let mut p = Plan::new(&s, &sc, &an, o);
    for it in &items {
        p.add_item(it, &[]);
    }
    p.add_level();
    let dir = std::env::temp_dir().join(format!("kiln_lib_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for e in &p.entries {
        if e.src.needs_gpu() {
            continue;
        }
        let g = generate(&e.src, None, &p.scene, &p.textures).unwrap();
        assert!(!g.is_empty(), "{}", e.path);
        for (suffix, b) in g {
            assert!(!b.is_empty());
            let rel = if suffix.is_empty() { e.path.clone() } else { format!("{}/{}", e.path, suffix) };
            write(&dir, &rel, &b).unwrap();
        }
    }
    assert!(
        dir.join("models/Crate.glb").exists()
            && dir.join("materials/wall_mat.tres").exists()
            && dir.join("textures/Brick_wall.png").exists()
    );
    let tres = std::fs::read_to_string(dir.join("materials/wall_mat.tres")).unwrap();
    assert!(
        tres.contains("ShaderMaterial") && tres.contains("res://assets/shaders/wall_mat_anim.gdshader") && tres.contains("alpha_cutoff"),
        "{tres}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn tres_variants() {
    let mut m = Material::new(1, "m", Some(1));
    m.alpha = AlphaMode::Cutout;
    m.double_sided = true;
    let t = crate::gfx::scene3d::glb::material_tres(&m, "res://a", Some("textures/x.png"), None);
    assert!(
        t.contains("StandardMaterial3D")
            && t.contains("alpha_scissor_threshold")
            && t.contains("cull_mode = 2")
            && t.contains("res://a/textures/x.png")
    );
    let t = crate::gfx::scene3d::glb::material_tres(&m, "res://a", None, None);
    assert!(!t.contains("albedo_texture"));
}
#[test]
fn crop_cells() {
    let px: Vec<u8> = (0..4 * 4 * 4).map(|i| (i / 4) as u8).collect();
    let c = crop(&px, 4, 2, 2, 2);
    assert_eq!(c[0], 10);
    assert_eq!(c.len(), 16);
}
