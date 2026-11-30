    use super::*;
    fn ev(t: f32) -> SfxEvent { SfxEvent { id: 0, t, sound: 1, vol: 1.0, pitch: 0.0, rand: 0.0 } }
    #[test] fn crossing_and_wrap() {
        let e = vec![ev(0.0), ev(0.5), ev(1.0)];
        assert_eq!(crossed(&e, 0.4, 0.6, 1.0).count(), 1);
        assert_eq!(crossed(&e, 0.9, 0.1, 1.0).map(|x| x.t).collect::<Vec<_>>(), vec![0.0, 1.0]);
        assert_eq!(crossed(&e, -0.001, 0.0, 1.0).count(), 1);
    }
