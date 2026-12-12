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

#[test]
fn no_real_build_asks_for_the_test_data_folder() {
    fn walk(dir: &Path, found: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, found);
            } else if p.extension().is_some_and(|x| x == "rs") && std::fs::read_to_string(&p).unwrap_or_default().contains("data_dir(true)")
            {
                found.push(p.display().to_string());
            }
        }
    }
    let mut found = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    assert!(found.is_empty(), "data_dir(true) is always None outside tests: {found:?}");
}
