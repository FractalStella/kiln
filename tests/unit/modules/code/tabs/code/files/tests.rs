use super::*;

#[test]
fn file_kinds_get_badges() {
    assert_eq!(badge_of("Program.cs").0, "C#");
    assert_eq!(badge_of("Tally.csproj").0, "PRJ");
    assert_eq!(badge_of("Dockerfile").0, "DK");
    assert_eq!(badge_of(".gitignore").0, "GIT");
    assert_eq!(badge_of("appsettings.json").0, "{}");
    assert_eq!(badge_of("photo.PNG").0, "IMG");
    assert_eq!(badge_of("noext").0, "·");
}

#[test]
fn the_filter_keeps_folders_that_hold_a_match() {
    let file = |n: &str| tree::Entry { path: PathBuf::from(n), name: n.into(), dir: false, children: vec![] };
    let dir = tree::Entry { path: PathBuf::from("src"), name: "src".into(), dir: true, children: vec![file("Lexer.cs"), file("a.txt")] };
    assert!(matches(&dir, "lex"));
    assert!(!matches(&dir, "zzz"));
    assert!(matches(&dir, ""));
}

#[test]
fn folders_show_the_strongest_change_inside() {
    let mut s = HashMap::new();
    s.insert(PathBuf::from("/p/src/a.cs"), 'A');
    s.insert(PathBuf::from("/p/src/b.cs"), 'M');
    assert_eq!(dir_has(&s, Path::new("/p/src")), Some('M'));
    assert_eq!(dir_has(&s, Path::new("/p/other")), None);
}

#[test]
fn a_file_tab_shows_a_page_or_the_shader_icon() {
    assert_eq!(tab_glyph("player.gd"), "note");
    assert_eq!(tab_glyph("wet_floor.GDSHADER"), "shaders");
}
