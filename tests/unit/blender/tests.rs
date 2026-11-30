    use super::*;
    #[test] fn progress_lines_are_read() {
        assert_eq!(progress_line("KILN_PROGRESS 0.35 Baking"), Some((0.35, "Baking".to_string())));
        assert_eq!(progress_line("Fra:1 Mem:12M"), None);
    }
