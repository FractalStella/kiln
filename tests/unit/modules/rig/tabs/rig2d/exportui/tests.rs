use super::*;

const HERE: &str = "/game/characters";

/// The remembered Godot exports of rigs: file, folder, and what the files are called ("" as older versions kept it).
fn exported(list: &[(&str, &str, &str)]) -> std::collections::BTreeMap<String, Remembered> {
    let one = |(rig, dest, model): &(&str, &str, &str)| {
        let to = super::super::ext::ExportTo { kind: 0, dest: dest.to_string(), on_save: true };
        (rig.to_string(), Remembered { to, used: Used { model: model.to_string(), ..Default::default() } })
    };
    list.iter().map(one).collect()
}

#[test]
fn a_godot_export_is_called_like_its_rig() {
    assert_eq!(model_name(&exported(&[]), None, HERE, "hero"), "hero");
    assert_eq!(model_name(&exported(&[("cat.krig", HERE, "cat")]), Some("hero.krig"), HERE, "hero"), "hero");
}

#[test]
fn an_export_made_again_keeps_its_name() {
    let all = exported(&[("knight.krig", HERE, "hero"), ("old.krig", "/game/old", "")]);
    assert_eq!(model_name(&all, Some("knight.krig"), HERE, "knight"), "hero");
    assert_eq!(model_name(&all, Some("old.krig"), "/game/old", "old"), "rig2d");
}

#[test]
fn two_rigs_never_share_a_name_in_one_folder() {
    let all = exported(&[("a/hero.krig", HERE, "Hero"), ("cat.krig", HERE, ""), ("dog.krig", HERE, "")]);
    assert_eq!(model_name(&all, Some("b/hero.krig"), HERE, "hero"), "hero_2");
    // Both were written as rig2d by an older version: the next one exported gets a name of its own.
    assert_eq!(model_name(&all, Some("cat.krig"), HERE, "cat"), "cat");
}
