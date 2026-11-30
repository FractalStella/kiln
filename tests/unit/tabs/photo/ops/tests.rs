    use super::*;
    fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage { RgbaImage::from_pixel(w, h, Rgba(c)) }
    #[test] fn layers_stack_crop_and_turn_without_moving_apart() {
        let mut p = Photo::from_image("base", solid(10, 6, [0, 0, 255, 255])); p.add(Layer::new("dot", solid(2, 2, [255, 0, 0, 255]), 7, 1));
        assert_eq!(p.flat().get_pixel(8, 2).0, [255, 0, 0, 255]);
        p.turn(true); assert_eq!((p.w, p.h), (6, 10)); assert_eq!(p.flat().get_pixel(3, 8).0, [255, 0, 0, 255], "x 8, y 2 turns to x 3, y 8");
        p.turn(false); assert_eq!(p.flat().get_pixel(8, 2).0, [255, 0, 0, 255]);
        p.flip(true); assert_eq!(p.flat().get_pixel(1, 2).0, [255, 0, 0, 255]); p.flip(true);
        assert!(p.crop(6, 0, 100, 4)); assert_eq!((p.w, p.h), (4, 4)); assert_eq!(p.flat().get_pixel(2, 2).0, [255, 0, 0, 255]); assert!(!p.crop(50, 50, 3, 3));
        assert!(p.resize(8, 8, false)); assert_eq!(p.flat().get_pixel(4, 4).0, [255, 0, 0, 255]); assert!(!p.resize(0, 5, true));
    }
    #[test] fn trim_cuts_the_see_through_edge() {
        let mut p = Photo { w: 20, h: 20, layers: vec![Layer::new("a", solid(3, 4, [1, 2, 3, 255]), 5, 6)] }; assert!(p.trim()); assert_eq!((p.w, p.h, p.layers[0].x, p.layers[0].y), (3, 4, 0, 0)); assert!(!p.trim());
    }
    #[test] fn adjusting_filters_and_hiding_work_on_pixels() {
        let base = solid(8, 8, [100, 150, 200, 255]);
        assert_eq!(Adjust::default().apply(&base), base); assert!(Adjust { brightness: 0.5, ..Default::default() }.pixel([100, 100, 100, 255])[0] > 150);
        let grey = Adjust { saturation: -1.0, ..Default::default() }.pixel([200, 40, 40, 255]); assert!(grey[0] == grey[1] && grey[1] == grey[2]);
        assert_eq!(filtered(&base, Filter::Invert).get_pixel(0, 0).0, [155, 105, 55, 255]);
        let mut checker = RgbaImage::from_fn(8, 8, |x, y| Rgba(if (x + y) % 2 == 0 { [255, 255, 255, 255] } else { [0, 0, 0, 255] })); pixelate(&mut checker, 0, 0, 4, 4, 4);
        assert_eq!(checker.get_pixel(0, 0), checker.get_pixel(3, 3)); assert_ne!(checker.get_pixel(5, 5), checker.get_pixel(6, 5), "outside the area nothing changes");
    }
    #[test] fn arrows_boxes_and_words_draw_smooth_edges() {
        let mut img = solid(60, 40, [0, 0, 0, 0]); stroke(&mut img, &arrow_lines((5.0, 20.0), (50.0, 22.0), 3.0), 3.0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(25, 20).0[3], 255); assert!(img.pixels().any(|p| p.0[3] > 0 && p.0[3] < 255), "edges are anti-aliased");
        assert_eq!(box_lines((0.0, 0.0), (4.0, 4.0)).len(), 4); assert!(arrow_lines((1.0, 1.0), (1.0, 1.2), 3.0).is_empty());
        let words = text("Hi\nthere", 24.0, [255, 255, 255, 255]).unwrap(); assert!(words.height() > 48 && words.pixels().any(|p| p.0[3] > 200)); assert!(text("   ", 24.0, [0; 4]).is_none());
    }
