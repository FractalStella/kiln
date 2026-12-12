use super::*;

#[test]
fn ids_are_unique_and_keys_do_not_clash() {
    let mut ids: Vec<_> = ACTIONS.iter().map(|a| a.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), ACTIONS.len());
    let keyed: Vec<_> = ACTIONS.iter().filter_map(|a| a.keys.map(|k| (k, a.id))).collect();
    for (n, (k, id)) in keyed.iter().enumerate() {
        assert!(keyed[n + 1..].iter().all(|(o, _)| o != k), "{id} shares its keys");
        assert!(crate::ui::keymap::reserved_for(k).is_none(), "{id} uses a key Kiln keeps");
    }
}

#[test]
fn each_tool_has_the_action_with_its_old_key() {
    for (tool, _, key) in TOOLS {
        let a = tool_action(tool);
        assert_eq!(a.keys.map(|k| k.logical_key.name()), Some(key.to_string().as_str()), "{}", a.id);
    }
}
