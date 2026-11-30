    use super::*;
    fn near(a: f32, b: f32) -> bool { (a - b).abs() < 0.01 }
    #[test] fn hit_tests_follow_shape_and_rotation() {
        let mut o = Obj::shape(1, Kind::Rect, [100.0, 100.0, 200.0, 50.0]);
        assert!(o.hit([110.0, 110.0], 0.0) && !o.hit([90.0, 110.0], 0.0) && o.hit([95.0, 110.0], 6.0));
        o.rot = 90.0; assert!(o.hit([200.0, 30.0], 0.0) && !o.hit([110.0, 110.0], 0.0));
        let e = Obj::shape(2, Kind::Ellipse, [0.0, 0.0, 100.0, 100.0]); assert!(e.hit([50.0, 50.0], 0.0) && !e.hit([3.0, 3.0], 0.0));
        let mut l = Obj::shape(3, Kind::Line, [0.0; 4]); l.set_ends([100.0, 100.0], [0.0, 200.0]); let (a, b) = l.ends();
        assert_eq!((a, b), ([100.0, 100.0], [0.0, 200.0])); assert!(l.hit([50.0, 150.0], 0.0) && !l.hit([50.0, 100.0], 4.0));
        let objs = vec![Obj::shape(1, Kind::Rect, [0.0, 0.0, 100.0, 100.0]), Obj::shape(2, Kind::Rect, [50.0, 50.0, 100.0, 100.0])];
        assert_eq!(hit_top(&objs, [60.0, 60.0], 0.0), Some(1)); assert_eq!(hit_top(&objs, [10.0, 10.0], 0.0), Some(0)); assert_eq!(hit_top(&objs, [500.0, 10.0], 0.0), None);
        assert_eq!(marquee(&objs, [120.0, 120.0, 0.0, 0.0]), vec![1, 2]); assert_eq!(marquee(&objs, [140.0, 140.0, 300.0, 300.0]), vec![2]);
    }
    #[test] fn snapping_finds_centres_and_edges() {
        let objs = vec![Obj::shape(1, Kind::Rect, [100.0, 100.0, 200.0, 100.0]), Obj::shape(2, Kind::Rect, [0.0, 0.0, 10.0, 10.0])];
        let (xs, ys) = snap_targets(&objs, &[2]);
        let (dx, dy, g) = snap_box([SW / 2.0 - 52.0, 197.0, SW / 2.0 + 48.0, 297.0], &xs, &ys, 6.0);
        assert!(near(dx, 2.0) && near(dy, 3.0)); assert!(g.contains(&Guide { vertical: true, at: SW / 2.0 }) && g.contains(&Guide { vertical: false, at: 200.0 }));
        let (dx, _, g) = snap_box([500.0, 500.0, 600.0, 600.0], &xs, &ys, 6.0); assert!(dx == 0.0 && g.is_empty());
        assert_eq!(snap1(303.0, &xs, 6.0), Some(300.0));
    }
    #[test] fn resize_keeps_the_opposite_corner() {
        let o = Obj::shape(1, Kind::Rect, [100.0, 100.0, 200.0, 100.0]);
        let n = resize(&o, 4, [400.0, 300.0], false); assert!(near(n.x, 100.0) && near(n.y, 100.0) && near(n.w, 300.0) && near(n.h, 200.0));
        let n = resize(&o, 0, [150.0, 150.0], true); assert!(near(n.x + n.w, 300.0) && near(n.y + n.h, 200.0) && near(n.w / n.h, 2.0));
        let n = resize(&o, 3, [50.0, 0.0], false); assert!(near(n.w, MIN) && near(n.x, 100.0));
        let mut r = o.clone(); r.rot = 30.0; let fixed = r.to_world([-100.0, -50.0]);
        let n = resize(&r, 4, r.to_world([150.0, 90.0]), false); let after = n.to_world([-n.w / 2.0, -n.h / 2.0]);
        assert!(near(fixed[0], after[0]) && near(fixed[1], after[1]) && near(n.w, 250.0) && near(n.h, 140.0));
    }
    #[test] fn arrange_align_distribute_group() {
        let mut objs: Vec<Obj> = (1..=3).map(|i| Obj::shape(i, Kind::Rect, [i as f32 * 100.0, i as f32 * 10.0, 50.0, 50.0])).collect();
        objs[2].x = 1000.0; distribute(&mut objs, &[1, 2, 3], false); assert!(near(objs[1].x, 550.0));
        align(&mut objs, &[1, 2], 3); assert!(near(objs[1].y, 10.0)); align(&mut objs, &[3], 1); assert!(near(objs[2].x, SW / 2.0 - 25.0));
        reorder(&mut objs, &[1], 1); assert_eq!(objs.iter().map(|o| o.id).collect::<Vec<_>>(), vec![2, 1, 3]); reorder(&mut objs, &[3], -2); assert_eq!(objs[0].id, 3); reorder(&mut objs, &[3, 2], 2); assert_eq!(objs[0].id, 1);
        objs[0].group = 9; objs[1].group = 9; assert_eq!(with_groups(&objs, &[objs[0].id]).len(), 2);
        let mut next = 20; let d = duplicate(&objs, &[objs[0].id, objs[1].id], &mut next, 10.0); assert!(d.iter().all(|o| o.id > 20 && o.group == d[0].group && o.group != 9));
    }
    #[test] fn old_markdown_decks_become_text_boxes() {
        let old = r##"{"slides":[{"text":"# Ferry Lights\n\nA visual novel pitch","notes":"hi","layout":0},{"text":"# The hook\n\n- One night\n  - inner\n- Gifts","notes":"","layout":1},{"text":"Just **words**\nmore","notes":"","layout":2}],"theme":2}"##;
        let mut d: Deck = serde_json::from_str(old).unwrap(); assert_eq!(d.v, 0); d.migrate();
        assert_eq!(d.theme, 2); assert_eq!(d.slides[0].notes, "hi"); let s0 = &d.slides[0].objs; assert_eq!((s0[0].text.as_str(), s0[0].ph, s0[1].text.as_str()), ("Ferry Lights", 1, "A visual novel pitch"));
        let b = &d.slides[1].objs[1]; assert_eq!((b.list, b.text.as_str()), (1, "One night\n\tinner\nGifts"));
        assert_eq!(d.slides[2].objs.len(), 1); assert_eq!(d.slides[2].objs[0].text, "Just **words** more");
        let ids: Vec<u64> = d.slides.iter().flat_map(|s| s.objs.iter().map(|o| o.id)).collect(); assert!(ids.iter().all(|i| *i <= d.next_id));
        let again = serde_json::to_string(&d).unwrap(); let mut d2: Deck = serde_json::from_str(&again).unwrap(); d2.migrate(); assert_eq!(d2, d);
        assert_eq!(spans("a **b** *c*"), vec![("a ".into(), 0), ("b".into(), 1), (" ".into(), 0), ("c".into(), 2)]);
    }
    #[test] fn layouts_keep_text_when_switching() {
        let mut d = Deck::default(); let mut s = d.slide_from_layout(1); s.objs[0].text = "Hello".into();
        let mut n = d.next_id; apply_layout(&mut s, 5, &mut n); assert_eq!(s.objs.len(), 1); apply_layout(&mut s, 3, &mut n);
        assert_eq!(s.objs.iter().filter(|o| o.ph == 3).count(), 2); assert_eq!(s.objs.iter().find(|o| o.ph == 1).unwrap().text, "Hello");
    }
