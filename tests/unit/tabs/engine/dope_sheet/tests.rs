    use super::*;

    #[test]
    fn easing_matches_the_standard_shapes() {
        assert_eq!(ease_curve(0.5, 1.0), 0.5);
        assert!(ease_curve(0.5, 2.0) < 0.5);
        assert!(ease_curve(0.5, 0.5) > 0.5);
        assert_eq!(ease_curve(0.3, 0.0), 0.0);
        assert!((ease_curve(0.5, -2.0) - 0.5).abs() < 1e-5);
        assert!(ease_curve(0.25, -2.0) < 0.25);
        assert_eq!(ease_curve(1.0, 2.0), 1.0);
        assert_eq!(ease_curve(0.0, 3.0), 0.0);
    }

    #[test]
    fn ruler_steps_keep_labels_apart() {
        assert_eq!(nice_step(1000.0), 0.1);
        assert_eq!(nice_step(100.0), 1.0);
        assert_eq!(nice_step(20.0), 5.0);
        assert!(nice_step(0.1) >= 30.0);
    }
