    use super::*;

    #[test]
    fn frame_cells_become_picture_slices() {
        let (path, uv, aspect) = cell_uv(&json!(["res://a.png", 64.0, 32.0, 32.0, 0.0, 32.0, 32.0])).unwrap();
        assert_eq!((path.as_str(), uv.min.x, uv.max.x, aspect), ("res://a.png", 0.5, 1.0, 1.0));
        assert!(cell_uv(&json!([])).is_none());
    }
