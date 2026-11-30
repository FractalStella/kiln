    use super::*;

    #[test]
    fn a_project_root_is_the_nearest_folder_with_project_godot() {
        let root: PathBuf = std::env::temp_dir().join(format!("kiln-worker-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("scripts/deep")).unwrap();
        std::fs::write(root.join("project.godot"), "config_version=5\n").unwrap();
        assert_eq!(project_root(&root.join("scripts/deep/a.gd")), Some(root.clone()));
        assert_eq!(project_root(Path::new("/definitely/not/a/project/a.gd")), None);
        assert_eq!(resource_path(&root, &root.join("scripts/deep/a.gd")), "res://scripts/deep/a.gd");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore]
    fn the_worker_answers_validate_complete_hint_and_lookup_with_a_real_engine() {
        let Some(engine) = engine_binary() else { return };
        let root: PathBuf = std::env::temp_dir().join(format!("kiln-worker-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"worker\"\n").unwrap();
        let mut worker: LintWorker = LintWorker::start(&engine, &root).expect("the worker starts");
        let source: &str = "extends Node\nfunc f():\n\tvar unused = 1\n\tvar wrong: int = \"x\"\n";
        let found: Value = worker.call("validate", json!([source, "res://a.gd"]), Duration::from_secs(20)).unwrap();
        let messages: Vec<String> = found.as_array().unwrap().iter().map(|entry| entry["message"].as_str().unwrap_or("").to_string()).collect();
        assert!(messages.iter().any(|message| message.contains("never used")), "{messages:?}");
        assert!(messages.iter().any(|message| message.contains("Cannot assign a value of type String")), "{messages:?}");
        let completion: Value = worker.call("complete", json!(["extends Node\nfunc f():\n\tvar speed := 1\n\tsp\n", "res://a.gd", 3, 3]), Duration::from_secs(20)).unwrap();
        assert!(completion["items"].as_array().unwrap().iter().any(|item| item["display"] == "speed"), "{completion}");
        let hint: Value = worker.call("hint", json!(["extends Node\nfunc f():\n\tprint(1, \n", "res://a.gd", 2, 11]), Duration::from_secs(20)).unwrap();
        assert!(hint.as_str().unwrap_or("").contains("print"), "{hint}");
        let lookup: Value = worker.call("lookup", json!(["extends Node\nfunc f():\n\tadd_child(null)\n", "res://a.gd", 2, 3, "add_child"]), Duration::from_secs(20)).unwrap();
        assert_eq!(lookup["class_member"], "add_child", "{lookup}");
        assert!(worker.is_alive());
        drop(worker);
        let _ = std::fs::remove_dir_all(&root);
    }
