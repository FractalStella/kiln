use super::*;
#[test]
fn table_is_consistent() {
    let mut ids: Vec<&str> = MODULES.iter().map(|m| m.id).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    let mut exts: Vec<&str> = MODULES.iter().map(|m| m.ext).filter(|e| !e.is_empty()).collect();
    let en = exts.len();
    exts.sort();
    exts.dedup();
    assert_eq!(exts.len(), en, "two modules share a file extension");
    for m in MODULES {
        assert!(GROUPS.iter().any(|g| g.0 == m.group), "{} has no shelf", m.id);
        assert!(m.tagline.len() <= 21, "{} tagline too long for its brick", m.id);
        assert!(!m.tabs.is_empty());
        for t in m.tabs {
            assert!(ALL_TABS.contains(t), "{t}");
        }
    }
    for t in ALL_TABS {
        assert!(MODULES.iter().any(|m| m.tabs.contains(t)), "{t} belongs to no module");
    }
    assert_eq!(tab_ids().len(), ALL_TABS.len());
    assert!(is_project(Path::new("a.KILN")));
    assert!(is_project(Path::new("x.kfont")));
    assert!(!is_project(Path::new("a.png")));
    assert_eq!(module_for(Path::new("a.KRIG")).map(|m| m.id), Some("rig"));
    assert_eq!(module_for(Path::new("walk.kanim")).map(|m| m.id), Some("model"));
    assert_eq!(module("animate").map(|m| m.id), Some("model"));
    assert_eq!(module("pose").map(|m| m.id), Some("model"));
    assert_eq!(tab_for(Path::new("a.KROOM")), Some("rooms"));
    if cfg!(feature = "m-audio") {
        assert_eq!(module_for(Path::new("jump.ksfx")).map(|m| m.id), Some("audio"));
    }
}
