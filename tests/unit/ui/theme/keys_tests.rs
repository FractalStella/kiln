//! QA-0057: a shortcut at the end of a label is drawn as key caps, not as part of the label.
use super::*;

#[test]
fn a_shortcut_after_two_spaces_is_split_from_the_label() {
    assert_eq!(split_keys("Search  Ctrl+K"), ("Search", "Ctrl+K"));
    assert_eq!(split_keys("Duplicate          Ctrl+D"), ("Duplicate", "Ctrl+D"));
    assert_eq!(split_keys("Ungroup   Ctrl+Shift+G"), ("Ungroup", "Ctrl+Shift+G"));
    assert_eq!(split_keys("Quick open…  Ctrl+Shift+O"), ("Quick open…", "Ctrl+Shift+O"));
    assert_eq!(split_keys("Rename  F2"), ("Rename", "F2"));
    assert_eq!(split_keys("Frame it   F"), ("Frame it", "F"));
    assert_eq!(split_keys("Reset the camera   Home"), ("Reset the camera", "Home"));
}

#[test]
fn a_label_without_a_shortcut_stays_whole() {
    assert_eq!(split_keys("Search"), ("Search", ""));
    assert_eq!(split_keys("Send to the bank  "), ("Send to the bank", ""));
    assert_eq!(split_keys("New to making games?"), ("New to making games?", ""));
    assert_eq!(split_keys("Two  spaces in words"), ("Two  spaces in words", ""));
    assert_eq!(split_keys("Fill  Free"), ("Fill  Free", ""));
    assert_eq!(split_keys("Step  a"), ("Step  a", ""));
    assert_eq!(split_keys("3   Delete Sprite2D"), ("3   Delete Sprite2D", ""));
    assert_eq!(split_keys("1   Space Shooter"), ("1   Space Shooter", ""));
}

#[test]
fn each_key_of_a_shortcut_gets_its_own_cap() {
    assert_eq!(key_names("Ctrl+Shift+G"), ["Ctrl", "Shift", "G"]);
    assert_eq!(key_names("Ctrl K"), ["Ctrl", "K"]);
    assert_eq!(key_names("Ctrl+Num +"), ["Ctrl", "Num", "+"]);
    assert_eq!(split_keys("Frame selected  Numpad ."), ("Frame selected", "Numpad ."));
    assert!(key_names("").is_empty());
    assert!(is_shortcut("Shift+F12") && is_shortcut("Del") && is_shortcut("Ctrl+."));
    assert!(!is_shortcut("F12  or  Ctrl+click") && !is_shortcut(""));
}

#[test]
fn several_shortcuts_can_stand_in_one_text() {
    assert_eq!(split_keys("Delete  Delete / X"), ("Delete", "Delete / X"));
    assert!(is_shortcut("R / O / L") && is_shortcut("Ctrl+/"));
    assert!(!is_shortcut("Delete / "));
}
