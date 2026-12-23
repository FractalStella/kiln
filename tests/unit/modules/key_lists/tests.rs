use super::*;
use crate::ui::keymap;
use std::collections::HashSet;

fn lists() -> impl Iterator<Item = &'static KeyList> {
    TABLE.iter().flat_map(|(_, lists)| lists.iter().copied())
}

#[test]
fn ids_are_unique() {
    let mut seen = HashSet::new();
    for list in lists() {
        assert!(seen.insert(list.id), "two lists are called {}", list.id);
        let mut ids = HashSet::new();
        for action in list.actions() {
            assert!(ids.insert(action.id), "{}: two actions are called {}", list.id, action.id);
        }
    }
}

/// A default key names one action, or the tab would not know which one the user's own keys stand for.
#[test]
fn default_keys_are_unique_and_none_is_kilns() {
    const MAKES_ITS_OWN: [&str; 1] = ["notes"];
    for list in lists() {
        let mut seen = HashSet::new();
        for action in list.actions() {
            for keys in action.keys.iter().chain(action.also) {
                assert!(seen.insert((action.held, keymap::to_text(keys))), "{}: {} shares its keys", list.id, action.id);
                // Ctrl+N is the tab's own where `Tab::claims_new_key` says so (docs/design.md, Shortcuts).
                let kept = keymap::reserved_for(keys).filter(|what| !(MAKES_ITS_OWN.contains(&list.id) && *what == "new file"));
                assert_eq!(kept, None, "{}: {} is on a key Kiln keeps", list.id, action.id);
            }
        }
    }
}

/// A new module either lists its keys or stands here.
#[test]
fn every_visible_module_is_listed() {
    const NO_KEYS: [&str; 4] = ["brushes", "customize", "team", "projects"];
    for module in crate::suite::MODULES.iter().filter(|m| crate::suite::built(m.id) && !NO_KEYS.contains(&m.id)) {
        for tab in module.tabs {
            assert!(!of(tab).is_empty(), "{}: the tab {tab} lists no keys", module.id);
        }
    }
}
