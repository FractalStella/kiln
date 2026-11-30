use super::*;
#[test]
fn progress_lines_are_read() {
    assert_eq!(progress_line("KILN_PROGRESS 0.35 Baking"), Some((0.35, "Baking".to_string())));
    assert_eq!(progress_line("Fra:1 Mem:12M"), None);
}

#[test]
fn an_old_blender_is_named_before_a_bake() {
    assert_eq!(too_old("Blender 3.6.11"), Some("Baking needs Blender 4.2 or newer. This one is 3.6".to_string()));
    assert_eq!(too_old("Blender 4.1.0"), Some("Baking needs Blender 4.2 or newer. This one is 4.1".to_string()));
    for fine in ["Blender 4.2.0 LTS", "Blender 5.2.5", "Blender 5.3.0", "something else"] {
        assert_eq!(too_old(fine), None, "{fine}");
    }
}
