use super::*;

#[test]
fn editor_settings_get_the_sdk_and_java_paths() {
    let fresh = with_paths("", Path::new("/sdk"), Some(Path::new("/jdk")));
    assert!(fresh.starts_with("[gd_resource type=\"EditorSettings\""));
    assert!(fresh.contains("export/android/android_sdk_path = \"/sdk\"") && fresh.contains("export/android/java_sdk_path = \"/jdk\""));
    let again = with_paths(&fresh, Path::new("/other"), None);
    assert_eq!(again.matches("android_sdk_path").count(), 1);
    assert!(again.contains("\"/other\"") && again.contains("\"/jdk\""));
    assert!(editor_settings("4.8.beta").is_some_and(|p| p.ends_with("editor_settings-4.8.tres")));
}
