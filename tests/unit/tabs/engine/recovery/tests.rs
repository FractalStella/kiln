    use super::*;
    #[test] fn a_recovery_copy_is_offered_only_when_newer_than_the_scene() {
        let dir = std::env::temp_dir().join(format!("kiln-recovery-{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".kiln/recovery")).unwrap(); std::fs::create_dir_all(dir.join("scenes")).unwrap();
        assert_eq!(copy_res("res://scenes/a.tscn"), "res://.kiln/recovery/scenes__a.tscn");
        std::fs::write(dir.join("scenes/a.tscn"), "saved").unwrap();
        assert!(!newer_copy(&dir, "res://scenes/a.tscn"));
        std::thread::sleep(Duration::from_millis(20)); std::fs::write(dir.join(".kiln/recovery/scenes__a.tscn"), "copy").unwrap();
        assert!(newer_copy(&dir, "res://scenes/a.tscn"));
        std::thread::sleep(Duration::from_millis(20)); std::fs::write(dir.join("scenes/a.tscn"), "saved again").unwrap();
        assert!(!newer_copy(&dir, "res://scenes/a.tscn"));
        let _ = std::fs::remove_dir_all(&dir);
    }
