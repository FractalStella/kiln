    use super::*;

    #[test]
    fn colours_round_trip_through_text() {
        let parsed: [f32; 4] = parse_color("Color(0.2, 0.4, 0.6, 0.8)").unwrap();
        assert_eq!(parsed, [0.2, 0.4, 0.6, 0.8]);
        assert_eq!(parse_color("Color(1, 0, 0)").unwrap(), [1.0, 0.0, 0.0, 1.0]);
        assert!(parse_color("Vector3(1, 2, 3)").is_none());
        assert_eq!(color_text([1.0, 0.5, 0.0, 1.0]), "Color(1.0000, 0.5000, 0.0000, 1.0000)");
    }

    #[test]
    fn the_anchor_grid_covers_nine_spots() {
        let all: Vec<i64> = ANCHOR_GRID.iter().flatten().map(|entry| entry.0).collect();
        assert_eq!(all.len(), 9);
        assert!(all.iter().all(|preset| (0..=8).contains(preset)));
    }
