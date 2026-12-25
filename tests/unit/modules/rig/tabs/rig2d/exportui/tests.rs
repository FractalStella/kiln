use super::*;

const NOTHING: fn(&str) -> bool = |_| false;

#[test]
fn a_godot_export_is_called_like_its_rig() {
    assert_eq!(model_name(&[], None, "hero", NOTHING), "hero");
    assert_eq!(model_name(&["cat"], None, "hero", NOTHING), "hero");
}

#[test]
fn an_export_made_again_keeps_its_name() {
    assert_eq!(model_name(&["cat"], Some("hero"), "knight", |name| name == "hero"), "hero");
}

#[test]
fn two_rigs_never_share_a_name_in_one_folder() {
    assert_eq!(model_name(&["Hero", "cat"], None, "hero", NOTHING), "hero_2");
    // Both were written as rig2d by an older version: the next one exported gets a name of its own.
    assert_eq!(model_name(&["rig2d"], Some("rig2d"), "cat", NOTHING), "cat");
}

#[test]
fn a_file_the_rig_did_not_write_is_left_alone() {
    assert_eq!(model_name(&["hero_2"], None, "hero", |name| name == "hero"), "hero_3");
}

#[test]
fn a_rig_has_a_name_in_each_folder() {
    let to = super::super::ext::ExportTo { kind: 0, dest: "/old".into(), on_save: true };
    let names = Names::from([("/new".to_string(), "hero".to_string())]);
    let mut rig = Remembered { to: Some(to), used: Used::default(), names };
    assert_eq!((rig.name_in("/new"), rig.name_in("/old"), rig.name_in("/other")), (Some("hero"), Some("rig2d"), None));
    (rig.names, rig.to) = (rig.all_names(), None);
    assert_eq!(rig.name_in("/old"), Some("rig2d"), "also once the export is forgotten");
    let kept = serde_json::to_string(&rig).unwrap();
    let again: Remembered = serde_json::from_str(&kept).unwrap();
    assert!(again.to.is_none() && again.name_in("/new") == Some("hero"));
}
