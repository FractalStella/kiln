    use super::md_to_outline;
    #[test] fn headings_and_bullets_become_an_indented_outline() {
        let o = md_to_outline("# Game\n\n## Loop\n- Collect\n  - Embers\n- Avoid\n## Cast\nSmith\n");
        assert_eq!(o, "- Game\n  - Loop\n    - Collect\n      - Embers\n    - Avoid\n  - Cast\n    - Smith\n");
    }
