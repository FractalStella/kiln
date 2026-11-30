    use super::*;
    #[test] fn a_click_on_a_sheet_picks_the_frame_under_it() {
        assert_eq!(frame_at((0.0, 0.0), 4, 2), 0); assert_eq!(frame_at((0.99, 0.99), 4, 2), 7); assert_eq!(frame_at((0.3, 0.6), 4, 2), 5); assert_eq!(frame_at((1.5, -1.0), 4, 2), 3);
        assert!(is_picture("res://a/B.PNG") && !is_picture("res://a.tscn") && !is_picture("part:hat"));
    }
