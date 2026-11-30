    use super::*;
    #[test] fn dragging_a_handle_bends_the_curve_and_mirrors_the_other_side() {
        let mut keys = vec![Key::new(0.0, [0.0; 3], Ease::Bezier), Key::new(1.0, [1.0, 0.0, 0.0], Ease::Bezier), Key::new(2.0, [0.0; 3], Ease::Linear)];
        let before = sample_keys(&keys, 0.5, false).unwrap()[0]; assert!((before - 0.5).abs() < 1e-3, "flat handles meet in the middle");
        set_handle(&mut keys, 1, 0, false, [-0.5, -0.5], true);
        assert!(sample_keys(&keys, 0.8, false).unwrap()[0] < 0.8);
        let b = keys[1].b.unwrap(); assert!(b.after[0][1] > 0.0 && b.after[0][0] > 0.0, "the other side keeps the line straight: {b:?}");
        set_handle(&mut keys, 1, 0, true, [-3.0, 0.0], false); assert_eq!(keys[1].b.unwrap().after[0][0], 0.0, "a handle cannot go back in time");
        for key in &keys { assert!((sample_keys(&keys, key.t, false).unwrap()[0] - key.v[0]).abs() < 1e-4); }
    }
