use super::*;
use crate::modules::shared::ide::modern_reason;

#[test]
fn modern_codes_get_plain_reasons() {
    assert!(modern_reason("IDE0090").unwrap().contains("new()"));
    assert!(modern_reason("IDE0305").is_some());
    assert!(modern_reason("CS0103").is_none());
}

#[test]
fn editorconfig_is_written_once_and_keeps_old_lines() {
    let dir = std::env::temp_dir().join(format!("kiln_code_editorconfig_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(".editorconfig"), "root = true\n\n[*]\nindent_size = 2\n").unwrap();
    assert_eq!(write_editorconfig(&dir).unwrap(), true);
    let text = std::fs::read_to_string(dir.join(".editorconfig")).unwrap();
    assert!(text.contains("indent_size = 2"));
    assert!(text.contains("dotnet_diagnostic.IDE0161.severity = suggestion"));
    assert_eq!(text.matches("root = true").count(), 1);
    assert_eq!(write_editorconfig(&dir).unwrap(), false);
}
