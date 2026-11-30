    use super::*;
    #[test] fn builds_land_in_the_project_and_never_wipe_someone_elses_folder() {
        let project = std::env::temp_dir().join(format!("kiln-builds-{}", std::process::id())); let _ = std::fs::remove_dir_all(&project); std::fs::create_dir_all(&project).unwrap();
        let preset = Preset { name: "Linux".into(), platform: "Linux".into() };
        let out = project_build_dir(&project, &preset); assert_eq!(out, project.join("builds/linux"));
        clean_build_dir(&out, Some(&project)).unwrap(); std::fs::write(out.join("game"), "x").unwrap();
        assert!(project.join("builds/.gdignore").is_file() && project.join("builds/.gitignore").is_file());
        assert_eq!(project_build_dir(&project, &preset), out, "Kiln's own build folder is reused");
        clean_build_dir(&out, Some(&project)).unwrap(); assert!(!out.join("game").exists());
        std::fs::remove_file(out.join(BUILD_MARK)).unwrap(); std::fs::write(out.join("mine.txt"), "keep").unwrap();
        let other = project_build_dir(&project, &preset); assert_eq!(other, project.join("builds/linux-kiln")); clean_build_dir(&other, Some(&project)).unwrap();
        assert_eq!(std::fs::read_to_string(out.join("mine.txt")).unwrap(), "keep");
        let _ = std::fs::remove_dir_all(project);
    }
