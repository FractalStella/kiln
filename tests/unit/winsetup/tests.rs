    use super::*;
    #[test] fn only_a_setup_file_or_a_clear_request_installs() {
        let a = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(asked(Path::new("/x/kiln-0.27-setup-x86_64.exe"), &a(&["k"])), Asked::Install);
        assert_eq!(asked(Path::new("/x/kiln-windows-x86_64.exe"), &a(&["k"])), Asked::Run);
        assert_eq!(asked(Path::new("/x/Kiln-Setup.exe"), &a(&["k", "game.kboard"])), Asked::Run, "opening a file never installs");
        assert_eq!(asked(Path::new("/x/kiln.exe"), &a(&["k", "--uninstall"])), Asked::Uninstall); assert_eq!(asked(Path::new("/x/kiln.exe"), &a(&["k", "--install"])), Asked::Install);
    }
    #[test] fn everything_stays_in_the_user_folder_and_paths_are_quoted_safely() {
        let p = places(Path::new("/u/Local"), Path::new("/u/Roaming"), Path::new("/u"));
        assert!(p.program.starts_with("/u/Local") && p.menu.starts_with("/u/Roaming") && p.desktop.starts_with("/u"));
        let s = shortcut_script(Path::new("/u/it's/Kiln.lnk"), &p.program); assert!(s.contains("it''s"), "{s}");
        let v = registry_values(&p, "1.2.3", 2048 * 1024); assert!(v.iter().any(|x| x[0] == "UninstallString" && x[2].ends_with("--uninstall"))); assert!(v.iter().any(|x| x[0] == "EstimatedSize" && x[2] == "2048"));
        assert!(KEY.starts_with("HKCU"), "never needs administrator rights");
    }
