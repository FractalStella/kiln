    #[test] fn pins_default_to_what_is_on_the_wall_and_swap_when_full() {
        let wall = ["pixel", "engine", "story"];
        assert_eq!(super::shown_pins(None, &wall), ["engine", "pixel"]);
        assert!(super::shown_pins(Some(&[]), &wall).is_empty());
        let six: Vec<String> = ["a", "b", "c", "d", "e", "f"].map(String::from).to_vec();
        assert_eq!(super::place_pin(&six, "z", 2), ["a", "b", "z", "d", "e", "f"]);
        assert_eq!(super::place_pin(&six, "a", 3), ["b", "c", "d", "a", "e", "f"]);
        assert_eq!(super::place_pin(&six[..2], "z", 9), ["a", "b", "z"]);
    }
    #[test] fn every_group_has_a_column_at_any_width() {
        let count = |g: &str| crate::suite::MODULES.iter().filter(|m| m.group == g).count();
        for n in 1..=5 {
            let cols = super::columns(count, n, &[]); assert!(cols.len() <= n);
            for (g, _) in crate::suite::GROUPS { assert_eq!(cols.iter().flatten().filter(|x| *x == g).count(), 1, "{g} at {n} columns"); }
        }
    }
    #[test] fn the_project_row_lists_only_modules_with_files_in_wall_order() {
        let wall: Vec<&'static crate::suite::Module> = ["pixel", "model", "story", "team"].iter().map(|id| crate::suite::module(id).unwrap()).collect();
        let mut used = std::collections::BTreeMap::new();
        assert!(super::in_this_project(&wall, &used).is_empty());
        used.insert("story", 1usize); used.insert("pixel", 2);
        let row: Vec<(&str, usize)> = super::in_this_project(&wall, &used).iter().map(|(m, n)| (m.id, *n)).collect();
        assert_eq!(row, vec![("pixel", 2), ("story", 1)]);
        assert_eq!((super::file_count(1), super::file_count(3)), ("1 file".to_string(), "3 files".to_string()));
    }
    #[test] fn ago_reads_naturally() { let now = std::time::SystemTime::now(); assert_eq!(super::ago(now), "just now"); assert_eq!(super::ago(now - std::time::Duration::from_secs(7200)), "2 h ago"); assert_eq!(super::ago(now - std::time::Duration::from_secs(100_000)), "yesterday"); } 
