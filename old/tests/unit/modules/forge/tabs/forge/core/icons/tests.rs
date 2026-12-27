use super::*;
#[test]
fn atlas_matches_names() {
    let img = image::load_from_memory(ATLAS).unwrap();
    assert_eq!(img.width() as usize, COLS * 32);
    assert!(NAMES.lines().count() <= COLS * (img.height() as usize / 32));
    for n in [
        "Node",
        "Node2D",
        "Node3D",
        "Control",
        "PackedScene",
        "GDScript",
        "Object",
        "File",
        "TextFile",
        "ImageTexture",
        "Folder",
        "GuiTreeArrowDown",
        "GuiTreeArrowRight",
        "GuiVisibilityVisible",
        "GuiVisibilityHidden",
        "Script",
    ] {
        assert!(has(n), "{n}");
    }
}
#[test]
fn every_mapped_file_icon_exists() {
    for e in ["tscn", "gd", "ember", "tres", "png", "gdshader", "ogg", "wav", "mp3", "ttf", "json", "zip", "xyz"] {
        let n = file_icon(Path::new(&format!("a.{e}")));
        assert!(has(n), "{n}");
    }
}
#[test]
fn folder_colors_keep_other_sections() {
    let t = "[editor_metadata]\n\nexecutable_path=\"x\"\n\n[folder_colors]\n\n\"res://art/\"=\"red\"\n";
    let mut m = parse_folder_colors(t);
    assert_eq!(m["res://art/"], "red");
    m.insert("res://art/sub/".into(), "blue".into());
    let w = write_folder_colors(t, &m);
    assert!(w.contains("[editor_metadata]") && w.contains("executable_path") && w.contains("\"res://art/sub/\"=\"blue\""));
    assert_eq!(parse_folder_colors(&w).len(), 2);
}
#[test]
fn the_project_root_has_its_own_colour_and_icon() {
    let mut f = FolderColors { proj: PathBuf::from("/p"), map: BTreeMap::new(), icons: BTreeMap::new() };
    f.map.insert("res://".into(), "green".into());
    f.icons.insert("res://".into(), "Heart".into());
    assert_eq!(f.color_of(Path::new("/p"), Path::new("/p")), palette_color("green").unwrap());
    assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/misc")), FOLDER_DEFAULT);
    assert_eq!(f.icon_of(Path::new("/p")), "Heart");
}
#[test]
fn subfolders_inherit_colour() {
    let mut f = FolderColors { proj: PathBuf::from("/p"), map: BTreeMap::new(), icons: BTreeMap::new() };
    f.map.insert("res://art/".into(), "green".into());
    assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/art/chars")), palette_color("green").unwrap());
    assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/misc")), FOLDER_DEFAULT);
}
#[test]
fn icons_are_found_by_folder_name_and_can_be_overridden() {
    let mut f = FolderColors { proj: PathBuf::from("/p"), map: BTreeMap::new(), icons: BTreeMap::new() };
    assert_eq!(f.icon_of(Path::new("/p/scenes")), "PackedScene");
    assert_eq!(f.icon_of(Path::new("/p/Audio")), "AudioStreamPlayer");
    assert_eq!(f.icon_of(Path::new("/p/misc")), "Folder");
    f.icons.insert("res://scenes/".into(), "Heart".into());
    assert_eq!(f.icon_of(Path::new("/p/scenes")), "Heart");
    f.icons.insert("res://scenes/".into(), "nope".into());
    assert_eq!(f.icon_of(Path::new("/p/scenes")), "PackedScene");
    for (name, _) in FOLDER_ICONS {
        assert!(has(name), "{name} is not in the icon atlas");
    }
}
#[test]
fn icons_and_colours_share_the_file_without_losing_other_sections() {
    let t = "[editor_metadata]\n\nexecutable_path=\"x\"\n";
    let mut c = BTreeMap::new();
    c.insert("res://art/".to_string(), "red".to_string());
    let mut i = BTreeMap::new();
    i.insert("res://art/".to_string(), "Heart".to_string());
    let w = write_sections(t, &[("folder_colors", &c), ("kiln_folder_icons", &i)]);
    assert!(w.contains("executable_path") && w.contains("[kiln_folder_icons]"));
    assert_eq!(parse_section(&w, "folder_colors")["res://art/"], "red");
    assert_eq!(parse_section(&w, "kiln_folder_icons")["res://art/"], "Heart");
    let again = write_sections(&w, &[("folder_colors", &c), ("kiln_folder_icons", &BTreeMap::new())]);
    assert!(!again.contains("kiln_folder_icons") && again.contains("folder_colors"));
}

#[test]
fn the_project_root_keeps_its_own_colour_and_icon() {
    let project = std::env::temp_dir().join(format!("kiln-root-colour-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(&project).unwrap();
    let mut folders = FolderColors::default();
    folders.ensure(&project);
    let colour = FOLDER_PALETTE[0].0;
    let icon = FOLDER_ICONS[1].0;
    folders.set(&project, Some(colour));
    folders.set_icon(&project, Some(icon));
    let mut again = FolderColors::default();
    again.ensure(&project);
    assert!(again.has_color_override(&project) && again.has_icon_override(&project));
    assert_eq!(again.icon_of(&project), icon);
    assert_eq!(again.color_of(&project, &project), palette_color(colour).unwrap());
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn folders_get_a_colour_and_icon_from_their_name_and_pass_it_down() {
    let f = FolderColors { proj: PathBuf::from("/p"), map: BTreeMap::new(), icons: BTreeMap::new() };
    assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/scenes")), icon_color("PackedScene").unwrap());
    assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/scenes/boss")), icon_color("PackedScene").unwrap());
    assert_eq!(f.color_of(Path::new("/p"), Path::new("/p/audio/music")), icon_color("AudioStreamPlayer").unwrap());
    assert_ne!(icon_color("PackedScene"), icon_color("ImageTexture"));
    assert_eq!(auto_icon("dialogue"), "PackedScene");
    assert_eq!(auto_icon("portraits"), "CharacterBody2D");
    assert_eq!(auto_icon("kiln_samples"), "Tools");
}
