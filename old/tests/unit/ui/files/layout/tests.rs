use super::*;
fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-layout-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn what_a_file_is_decides_its_folder_whatever_made_it() {
    for module in ["paint", "vector"] {
        let list = candidates(module, "png", "Export", false);
        assert!(list.contains(&"sprites") && list.contains(&"ui"), "{module}: {list:?}");
    }
    assert_eq!(candidates("sfx", "wav", "Export the sound", false)[0], "sfx");
    assert_eq!(candidates("audio", "wav", "Export clips to this folder", false)[0], "voice");
    assert_eq!(candidates("model", "glb", "", false)[0], "meshes");
    assert_eq!(candidates("fonts", "ttf", "", false), ["fonts"]);
    assert_eq!(candidates("cut", "mp4", "", false), ["video"]);
    assert_eq!(candidates("texture", "gdshader", "", false), ["materials"]);
    assert_eq!(candidates("scribe", "docx", "", false), ["docs"]);
    assert_eq!(candidates("story", "ink", "", false), ["dialogue"]);
    assert_eq!(candidates("particles", "", "Folder in your Godot project for the effect", true), ["effects"]);
    for module in crate::suite::MODULES.iter().filter(|m| !m.ext.is_empty()) {
        let list = candidates("paint", module.ext, "", false);
        assert_eq!(list.len(), 1);
        assert!(list[0] == "docs" || list[0].starts_with("source_"), "{} saves its own file to {}", module.id, list[0]);
    }
    for module in crate::suite::MODULES {
        for ext in ["png", "wav", "glb", "json", "zip", "", "tres", "svg", "gif"] {
            for key in candidates(module.id, ext, "", ext.is_empty()) {
                assert!(kind(key).is_some(), "{key}");
            }
        }
    }
    let mut keys: Vec<&str> = KINDS.iter().map(|k| k.key).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), KINDS.len());
}
