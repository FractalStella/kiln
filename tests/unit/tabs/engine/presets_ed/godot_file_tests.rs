    use super::*;

    fn resaved_by_the_engine(folder: &Path, text: &str) -> String {
        let engine: String = std::env::var("KILN_GODOT").expect("KILN_GODOT");
        std::fs::write(folder.join("project.godot"), "config_version=5\n").unwrap();
        std::fs::write(folder.join("in.cfg"), text).unwrap();
        std::fs::write(folder.join("resave.gd"), "extends SceneTree\nfunc _initialize():\n\tvar file := ConfigFile.new()\n\tif file.load(\"res://in.cfg\") != OK:\n\t\tquit(1)\n\t\treturn\n\tfile.save(\"res://out.cfg\")\n\tquit()\n").unwrap();
        let status = crate::engine_command::engine_command(engine).arg("--headless").arg("--path").arg(folder).args(["--script", "res://resave.gd"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap();
        assert!(status.success(), "the engine could not load what Kiln wrote");
        std::fs::read_to_string(folder.join("out.cfg")).unwrap()
    }

    #[test]
    #[ignore]
    fn preset_files_survive_the_engine_both_ways() {
        let folder: PathBuf = std::env::temp_dir().join(format!("kiln-presets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut list: Vec<Preset> = vec![];
        for (platform, _, _) in export::PLATFORMS.iter() {
            if let Some(mut preset) = new_preset(&list, platform) {
                preset.features = "demo,steam".into();
                preset.exclude = "*.psd, notes/\"quoted\"".into();
                preset.extra.push(("encrypt_pck".into(), "false".into()));
                preset.extra.push(("export_files".into(), "PackedStringArray(\"res://a.tscn\", \"res://b.png\")".into()));
                list.push(preset);
            }
        }
        assert!(list.len() >= 3);
        let ours: String = write("", &list);
        let theirs: String = resaved_by_the_engine(&folder, &ours);
        let back: Vec<Preset> = read(&theirs);
        assert_eq!(back.len(), list.len());
        for (a, b) in list.iter().zip(&back) {
            assert_eq!((&a.name, &a.platform, a.runnable, &a.filter, &a.exclude, &a.features, &a.path), (&b.name, &b.platform, b.runnable, &b.filter, &b.exclude, &b.features, &b.path));
            for (key, value) in &a.options {
                assert_eq!(b.options.iter().find(|o| &o.0 == key).map(|o| &o.1), Some(value), "{} {key}", a.platform);
            }
            for (key, value) in &a.extra {
                assert_eq!(b.extra.iter().find(|o| &o.0 == key).map(|o| &o.1), Some(value), "{} {key}", a.platform);
            }
        }
        let ours_again: String = write(&theirs, &back);
        let settled: String = resaved_by_the_engine(&folder, &ours_again);
        assert_eq!(settled, theirs, "saving in Kiln and again in the engine changed the file");
        println!("byte difference between Kiln's save and the engine's: {}", if ours_again == theirs { "none" } else { "layout only" });
        if ours_again != theirs {
            for (a, b) in ours_again.lines().zip(theirs.lines()).filter(|(a, b)| a != b).take(6) {
                println!("kiln:   {a}\nengine: {b}");
            }
            println!("lines {} vs {}", ours_again.lines().count(), theirs.lines().count());
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
