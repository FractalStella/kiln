    use super::*;

    #[test]
    fn unsafe_names_are_left_out() {
        for bad in ["../x", "/etc/passwd", "a/../../b", ".git/config", "a\\b", ""] {
            assert!(safe_relative(bad).is_none(), "{bad}");
        }
        assert!(safe_relative("addons/tool/plugin.cfg").is_some());
    }

    #[test]
    fn the_wrapping_folder_is_removed_but_addons_stays() {
        let wrapped: Vec<String> = ["tool-main/", "tool-main/addons/t/plugin.cfg", "tool-main/project.godot"].iter().map(|s| s.to_string()).collect();
        assert_eq!(install_paths(&wrapped).into_iter().map(|p| p.1).collect::<Vec<_>>(), vec![PathBuf::from("addons/t/plugin.cfg")]);
        let plain: Vec<String> = ["addons/t/a.gd".to_string()].to_vec();
        assert_eq!(install_paths(&plain)[0].1, PathBuf::from("addons/t/a.gd"));
    }
