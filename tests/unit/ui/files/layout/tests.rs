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
#[test]
fn the_projects_own_folders_win() {
    let project = temp("own");
    assert_eq!(default_folder(&project, "sfx"), "assets/audio/sfx");
    assert_eq!(default_folder(&project, "docs"), "docs");
    std::fs::create_dir_all(project.join("Assets/Sprites")).unwrap();
    assert_eq!(default_folder(&project, "sprites"), "Assets/Sprites", "folders that exist keep their spelling");
    let about = workspace::About {
        name: "P".into(),
        folders: [("sprites".to_string(), "art/characters/".to_string()), ("meshes".to_string(), "../outside".to_string())].into(),
        ..Default::default()
    };
    std::fs::write(project.join(workspace::MARK), serde_json::to_vec(&about).unwrap()).unwrap();
    let own = overrides(&project);
    assert_eq!(folder(&project, "sprites", &own), "art/characters");
    assert_eq!(folder(&project, "meshes", &own), "Assets/meshes", "a folder outside the project is ignored");
    assert!(!String::from_utf8(serde_json::to_vec(&workspace::About::default()).unwrap()).unwrap().contains("folders"));
    let _ = std::fs::remove_dir_all(project);
}
#[test]
fn in_a_game_project_assets_go_inside_and_sources_are_hidden_from_it() {
    let project = temp("game");
    std::fs::create_dir_all(project.join("Game")).unwrap();
    std::fs::write(project.join("Game/game.kgame"), "config_version=5\n").unwrap();
    assert_eq!(default_folder(&project, "sprites"), "Game/assets/sprites");
    assert_eq!(default_folder(&project, "source_art"), "source/art");
    assert_eq!(
        newly_made_outside_the_game(&project, &project.join("source/art")),
        None,
        "the game is in its own folder, so nothing to hide"
    );
    std::fs::write(project.join("game.kgame"), "config_version=5\n").unwrap();
    assert_eq!(newly_made_outside_the_game(&project, &project.join("source/art")), Some(project.join("source")));
    std::fs::create_dir_all(project.join("docs")).unwrap();
    assert_eq!(newly_made_outside_the_game(&project, &project.join("docs/x")), None, "a folder that was already there is left alone");
    assert_eq!(newly_made_outside_the_game(&project, &project.join("assets/ui")), None);
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn only_what_godot_reads_counts_as_in_the_game() {
    let project = temp("in-game");
    let game = |games: &[PathBuf], folder: &str| in_a_game(&project, games, &project.join(folder));
    std::fs::create_dir_all(project.join("Game/hidden")).unwrap();
    std::fs::write(project.join("Game/hidden/.gdignore"), "").unwrap();
    let own = [project.join("Game")];
    assert!(game(&own, "Game/assets/sprites") && game(&own, "Game"));
    for outside in ["source/art", "", "Game/hidden/art", "Game/.cache"] {
        assert!(!game(&own, outside), "{outside}");
    }
    assert!(!game(&[], "assets"), "no game at all");
    // A game that is the project itself: the sources folder is hidden from it, also before it is made.
    std::fs::write(project.join("game.kgame"), "config_version=5\n").unwrap();
    let root = [project.clone()];
    assert!(game(&root, "assets/sprites"));
    assert!(!game(&root, "source/art"));
    let _ = std::fs::remove_dir_all(project);
}
