    use super::*;

    #[test]
    fn times_snap_to_the_step() {
        assert!((snapped(0.234, 0.1, true) - 0.2).abs() < 1e-5);
        assert_eq!(snapped(0.234, 0.1, false), 0.234);
    }
