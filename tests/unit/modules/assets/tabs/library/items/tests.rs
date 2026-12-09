use super::*;
use crate::project::assets::{provide, provided_snapshot};
fn shared(n: usize) -> Shared {
    let mut s = Shared::default();
    for i in 0..n {
        s.add_texture(&format!("tex{i}"), 4, 4, vec![255; 64]);
    }
    s
}
#[test]
fn classify_exts() {
    assert_eq!(classify("PNG"), None);
    assert_eq!(classify("wav"), Some(Kind::Audio));
    assert_eq!(classify("glb"), Some(Kind::Model));
    assert_eq!(classify("gdshader"), Some(Kind::Shader));
    assert_eq!(classify("zzz"), Some(Kind::Other));
}
#[test]
fn items_filter_sort() {
    let s = shared(5);
    let mut anims = HashMap::new();
    anims.insert(2u32, "scroll".to_string());
    let files = vec![SharedFile { id: 1, name: "boom".into(), ext: "wav".into(), bytes: Arc::new(vec![0; 10]), rev: 1 }];
    let items = build_items(&s, &BuildScene::default(), &anims, &files, &[]);
    assert_eq!(items.len(), 6);
    let (c, a) = count_by_kind(&items, false);
    assert_eq!(c[Kind::Tex.idx()], 5);
    assert_eq!(c[Kind::Audio.idx()], 1);
    assert_eq!(a, 1);
    assert_eq!(apply(&items, &Filter { anim_only: true, ..Default::default() }).len(), 1);
    assert_eq!(apply(&items, &Filter { kind: Some(Kind::Audio), ..Default::default() }).len(), 1);
    let v = apply(&items, &Filter { q: "tex3".into(), ..Default::default() });
    assert_eq!(v.len(), 1);
    assert_eq!(items[v[0]].name, "tex3");
    let v = apply(&items, &Filter { sort: Sort::Newest, kind: Some(Kind::Tex), ..Default::default() });
    assert_eq!(items[v[0]].name, "tex4");
}
#[test]
fn signature_changes() {
    let mut s = shared(3);
    let a = signature(&s, 1, &[], 0, &[]);
    assert_eq!(a, signature(&s, 1, &[], 0, &[]));
    s.rename_texture(1, "zzz");
    assert_ne!(a, signature(&s, 1, &[], 0, &[]));
    assert_ne!(a, signature(&shared(3), 2, &[], 0, &[]));
}
#[test]
fn filter_20k_is_fast() {
    let s = shared(20000);
    let items = build_items(&s, &BuildScene::default(), &HashMap::new(), &[], &[]);
    let t = std::time::Instant::now();
    let v = apply(&items, &Filter { q: "tex1".into(), ..Default::default() });
    let dt = t.elapsed();
    assert!(!v.is_empty());
    assert!(dt.as_millis() < 200, "{dt:?}");
}
#[test]
fn provide_registry() {
    provide(
        "unit-test",
        vec![Provided {
            source: "unit-test".into(),
            kind: Kind::Audio,
            name: "song".into(),
            detail: "d".into(),
            files: Arc::new(|| vec![("a.wav".into(), vec![1])]),
        }],
    );
    assert!(provided_snapshot().1.iter().any(|p| p.source == "unit-test"));
    provide("unit-test", vec![]);
    assert!(!provided_snapshot().1.iter().any(|p| p.source == "unit-test"));
}
