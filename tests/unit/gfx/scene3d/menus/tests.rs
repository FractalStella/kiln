use super::*;
use crate::gfx::scene3d::model_keys::Needs;
use crate::test_support::bar::height_at;

fn tab(kind: Kind) -> (BuildTab, BuildScene) {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut tab = new_with(&gpu, &rs, Arc::new(RwLock::new(BuildScene::default())));
    tab.kind = kind;
    let mut scene = BuildScene::default();
    let id = scene.add_mesh_object("Box", emesh::make_box(1.0, 1.0, 1.0));
    tab.sel.set_objs(vec![id], &scene);
    (tab, scene)
}

const LISTS: [MenuKind; 20] = [
    MenuKind::Object,
    MenuKind::Select,
    MenuKind::VertexMenu,
    MenuKind::EdgeMenu,
    MenuKind::FaceMenu,
    MenuKind::Shade,
    MenuKind::Apply,
    MenuKind::Origin,
    MenuKind::Snap,
    MenuKind::Mirror,
    MenuKind::Parent,
    MenuKind::Combine,
    MenuKind::Marks,
    MenuKind::Merge,
    MenuKind::Separate,
    MenuKind::Normals,
    MenuKind::MeshTools,
    MenuKind::Delete,
    MenuKind::SelectTools,
    MenuKind::Extrude,
];

#[test]
fn a_menu_names_every_row_once() {
    for kind in LISTS {
        let rows = groups(kind).concat();
        assert!(!rows.is_empty(), "{kind:?}");
        for (i, (name, _, cmd)) in rows.iter().enumerate() {
            assert!(matches!(cmd, Cmd::Menu(_)) || info(*cmd).is_some(), "{cmd:?} is missing from the command list");
            assert!(rows[..i].iter().all(|r| r.0 != *name && r.2 != *cmd), "{kind:?} repeats {name}");
        }
    }
}

/// The ☰, the outliner and a right click draw one list, so it is enough that each tab has every row it should.
#[test]
fn the_object_menu_is_the_same_in_model_and_level_but_for_what_level_lacks() {
    let rows = |kind: Kind| -> Vec<&str> { groups(MenuKind::Object).concat().iter().filter(|e| fits(kind, e.2)).map(|e| e.0).collect() };
    let (model, level) = (rows(Kind::Model), rows(Kind::Level));
    let only = |a: &[&'static str], b: &[&str]| -> Vec<&str> { a.iter().filter(|r| !b.contains(r)).copied().collect() };
    assert_eq!(only(&model, &level), ["Move to collection…"]);
    assert_eq!(only(&level, &model), ["Subtract (carve)", "Hollow"]);
}

#[test]
fn a_menu_fits_a_small_window() {
    for kind in [Kind::Model, Kind::Level] {
        let (mut tab, scene) = tab(kind);
        for mode in [Mode::Object, Mode::Vertex, Mode::Edge, Mode::Face] {
            tab.sel.mode = mode;
            let high = height_at(1024.0, |ui| {
                tab.menu_rows(ui, &scene, mesh_menu(mode));
            });
            assert!(high < 640.0, "{mode:?} is {high} high");
        }
    }
}

/// The keys written in Level's rows are the ones of its key list.
#[test]
fn level_shows_its_own_keys() {
    let list = &key_lists::LEVEL;
    let known: Vec<String> = list.actions().filter_map(|a| a.keys).map(|k| crate::ui::keymap::label(&k)).collect();
    for kind in LISTS {
        for (_, _, cmd) in groups(kind).concat() {
            // The key list has this one as an action that waits for its keys, without keys of its own.
            if cmd == Cmd::ParentActive {
                continue;
            }
            let keys = level_keys(cmd).replace(' ', "+");
            assert!(keys.is_empty() || known.contains(&keys), "{cmd:?}: {keys}");
        }
    }
}

#[test]
fn everything_to_add_stands_under_one_heading_with_an_icon() {
    let scene = BuildScene::default();
    for kind in [Kind::Model, Kind::Level] {
        let list = add_list(kind, &scene, &[]);
        let mut groups: Vec<&str> = list.iter().map(|r| r.group).collect();
        groups.dedup();
        let headings = groups.len();
        groups.sort_unstable();
        groups.dedup();
        assert_eq!(headings, groups.len(), "a heading comes twice");
        assert!(list.iter().all(|r| !r.icon.is_empty() && !r.name.is_empty()));
        for p in emesh::PRIMS {
            assert_eq!(list.iter().filter(|r| r.what == Add::Shape(p.key)).count(), 1, "{}", p.key);
        }
    }
}

#[test]
fn isolate_and_combining_say_what_they_need() {
    let (mut tab, mut scene) = tab(Kind::Model);
    assert!(tab.missing(&scene, Needs::Isolate).is_none());
    assert!(tab.missing(&scene, Needs::TwoMeshes).is_some());
    assert!(tab.missing(&scene, Needs::HasModifiers).is_some());
    // A light picked last does not grey what still acts on the picked mesh.
    let (mesh, light) = (tab.sel.objs[0], scene.add_object("Light", ObjKind::Light));
    tab.sel.set_objs(vec![mesh, light], &scene);
    assert!(tab.missing(&scene, Needs::AnyMesh).is_none());
    assert!(tab.missing(&scene, Needs::Mesh).is_some());
    tab.sel.set_objs(vec![mesh], &scene);
    let other = scene.add_mesh_object("Other", emesh::make_box(1.0, 1.0, 1.0));
    let first = tab.sel.objs[0];
    tab.sel.set_objs(vec![first, other], &scene);
    assert!(tab.missing(&scene, Needs::TwoMeshes).is_none());
    tab.sel.set_objs(vec![], &scene);
    assert!(tab.missing(&scene, Needs::Isolate).is_some());
}
