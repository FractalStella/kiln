    use super::*;

    #[test]
    fn edges_sit_on_the_box_outline() {
        let centre: Pos2 = pos2(100.0, 100.0);
        let right: Pos2 = edge_point(centre, pos2(300.0, 100.0));
        assert!((right.x - 175.0).abs() < 0.01 && (right.y - 100.0).abs() < 0.01);
        let below: Pos2 = edge_point(centre, pos2(100.0, 300.0));
        assert!((below.y - 124.0).abs() < 0.01);
        assert_eq!(edge_point(centre, centre), centre);
    }

    #[test]
    fn new_states_never_land_on_old_ones() {
        let mut taken = vec![(200.0, 100.0), (900.0, 100.0)];
        for _ in 0..8 {
            let spot = free_spot(&taken, 700.0);
            assert!(taken.iter().all(|o: &(f32, f32)| (o.0 - spot.0).abs() >= BOX.x || (o.1 - spot.1).abs() >= BOX.y), "{spot:?}");
            taken.push(spot);
        }
    }

    #[test]
    fn arrow_heads_point_at_the_target() {
        let head: [Pos2; 3] = arrow_head(pos2(0.0, 0.0), pos2(50.0, 0.0));
        assert_eq!(head[0], pos2(50.0, 0.0));
        assert!(head[1].x < 50.0 && head[2].x < 50.0);
    }
