    use super::*;
    #[test] fn files_go_to_the_right_place_and_have_their_own_colours() {
        assert_eq!(module_of(Path::new("a/tale.ink")), Some("story")); assert_eq!(module_of(Path::new("x.csv")), Some("database")); assert_eq!(module_of(Path::new("notes.md")), None);
        assert!(is_text(Path::new("README.md")) && is_text(Path::new("x/.gitignore")) && !is_text(Path::new("a.png")));
        assert_ne!(tint(Path::new("a.png")), tint(Path::new("a.wav"))); assert_ne!(tint(Path::new("a.gd")), tint(Path::new("a.cs")));
    }
