    use super::*;

    #[test]
    fn steps_follow_the_zoom() {
        assert_eq!(step_for(1.0), 50.0);
        assert_eq!(step_for(4.0), 10.0);
        assert_eq!(step_for(0.1), 500.0);
        assert!(step_for(100.0) * 100.0 >= 36.0);
    }

    #[test]
    fn rulers_hit_test() {
        let area: Rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(400.0, 300.0));
        assert_eq!(ruler_under(area, pos2(100.0, 15.0)), Some(false));
        assert_eq!(ruler_under(area, pos2(15.0, 100.0)), Some(true));
        assert_eq!(ruler_under(area, pos2(200.0, 150.0)), None);
    }

    #[test]
    fn nearest_guide_within_reach_is_grabbed() {
        let mapper: Mapper = Mapper { origin_x: 0.0, origin_y: 0.0, k: 1.0, zoom: 1.0, offset_x: 0.0, offset_y: 0.0 };
        let guides: Vec<Guide> = vec![Guide { vertical: true, at: 100.0 }, Guide { vertical: false, at: 100.0 }, Guide { vertical: true, at: 104.0 }];
        assert_eq!(guide_hit(&mapper, &guides, pos2(103.0, 500.0), 6.0), Some(2));
        assert_eq!(guide_hit(&mapper, &guides, pos2(500.0, 98.0), 6.0), Some(1));
        assert_eq!(guide_hit(&mapper, &guides, pos2(300.0, 300.0), 6.0), None);
        assert_eq!(guide_hit(&mapper, &[], pos2(100.0, 100.0), 6.0), None);
    }

    #[test]
    fn guides_land_in_world_units() {
        let mapper: Mapper = Mapper { origin_x: 0.0, origin_y: 0.0, k: 1.0, zoom: 2.0, offset_x: 100.0, offset_y: 0.0 };
        let guide: Guide = guide_at(&mapper, true, pos2(300.0, 40.0));
        assert!(guide.vertical && (guide.at - 100.0).abs() < 1e-4);
    }
