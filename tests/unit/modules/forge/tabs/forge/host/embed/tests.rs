use super::*;

#[test]
fn an_embedded_editor_counts_as_unsaved_until_it_is_written() {
    assert!(!pending(false, false, Some(3), Some(3)));
    assert!(pending(false, false, Some(4), Some(3)));
    assert!(pending(false, true, None, Some(3)));
    assert!(pending(true, false, Some(3), Some(3)));
    assert!(!pending(false, false, None, Some(9)));
}

#[test]
fn the_entry_stamp_ignores_order_and_sees_changes() {
    let a = vec![("a".to_string(), vec![1u8]), ("b".to_string(), vec![2u8])];
    let mut b = a.clone();
    b.reverse();
    assert_eq!(entries_stamp(&a), entries_stamp(&b));
    b[0].1.push(3);
    assert_ne!(entries_stamp(&a), entries_stamp(&b));
}

#[test]
fn a_model_file_opens_in_the_model_editor_and_writes_back_as_glb() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = crate::modules::Shared::default();
    let dir = std::env::temp_dir().join(format!("kiln-asset-model-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let obj = dir.join("tri.obj");
    std::fs::write(&obj, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let mut tab = crate::shell::make_tab_id("model", &gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    assert!(tab.open(&obj, crate::modules::OpenAs::InPlace, &mut cx));
    let first = tab.asset_bytes("glb", &mut cx).unwrap().unwrap();
    assert_eq!(&first[..4], b"glTF");
    let glb = dir.join("tri.glb");
    std::fs::write(&glb, &first).unwrap();
    let mut again = crate::shell::make_tab_id("model", &gpu, &rs);
    assert!(again.open(&glb, crate::modules::OpenAs::InPlace, &mut cx));
    let stamp = stamp_tab(again.as_ref(), &mut cx);
    assert_eq!(stamp, stamp_tab(again.as_ref(), &mut cx));
    let second = again.asset_bytes("glb", &mut cx).unwrap().unwrap();
    let mut fresh = crate::shell::make_tab_id("model", &gpu, &rs);
    let kept = dir.join("again.glb");
    std::fs::write(&kept, &second).unwrap();
    assert!(fresh.open(&kept, crate::modules::OpenAs::InPlace, &mut cx));
    let third = fresh.asset_bytes("glb", &mut cx).unwrap().unwrap();

    assert_eq!(third.len(), second.len());
    keep_original(&glb).unwrap();
    std::fs::write(&glb, b"changed").unwrap();
    keep_original(&glb).unwrap();
    assert_eq!(std::fs::read(dir.join("tri.glb.orig")).unwrap(), first);
    assert_eq!(editor_for(&glb), Some(("Model".to_string(), "model", true)));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn every_addable_editor_gets_a_new_file_it_can_edit() {
    let dir = std::env::temp_dir().join(format!("kiln-add-editor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let list = addable_editors();
    assert!(list.len() > 8, "{list:?}");
    for (title, ext) in &list {
        let path = new_editor_file(&dir, title, ext).unwrap();
        let again = new_editor_file(&dir, title, ext).unwrap();
        assert_ne!(path, again);
        let (module, _, writes) = editor_for(&path).unwrap_or_else(|| panic!("no editor for {ext}"));
        assert!(writes, "{module} cannot write {ext}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

struct PictureAndSheet;

impl Tab for PictureAndSheet {
    fn id(&self) -> &'static str {
        "paint"
    }
    fn ui(&mut self, _ui: &mut egui::Ui, _cx: &mut TabCtx) {}
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        vec![crate::project::assets::Provided {
            source: "paint".into(),
            kind: crate::project::assets::Kind::Tex,
            name: "walk".into(),
            detail: String::new(),
            files: std::sync::Arc::new(|| vec![("walk_sheet.png".into(), b"sheet".to_vec())]),
        }]
    }
    fn asset_bytes(&mut self, ext: &str, _cx: &mut TabCtx) -> Option<anyhow::Result<Vec<u8>>> {
        (ext == "png").then(|| Ok(b"picture".to_vec()))
    }
}

#[test]
fn writing_back_a_png_saves_the_edited_picture_not_a_library_one() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut shared = crate::modules::Shared::default();
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let dir = std::env::temp_dir().join(format!("kiln-asset-png-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("hero.png");
    write_back(&mut PictureAndSheet, &mut cx, &png).unwrap();
    assert_eq!(std::fs::read(&png).unwrap(), b"picture");
    std::fs::remove_dir_all(&dir).ok();
}
