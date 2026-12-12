use super::*;
fn buf() -> PixBuf {
    PixBuf::new(32, 32, vec![0; 32 * 32 * 4])
}
#[test]
fn fast_stroke_has_no_gaps() {
    let o = Opts::default();
    let mut rng = 1;
    let mut b = buf();
    let mut c = Ctx { o: &o, sel: None, rng: &mut rng };
    brush_at(&mut b, &mut c, Tool::Pencil, 0, 0, [255; 4], [0; 4]);
    brush_line(&mut b, &mut c, Tool::Pencil, (0, 0), (31, 20), [255; 4], [0; 4]);
    let n = (0..32 * 32).filter(|i| b.px[i * 4 + 3] == 255).count();
    assert_eq!(n, 32);
}
#[test]
fn mirror_and_selection_clip() {
    let mut o = Opts::default();
    o.sym_x = true;
    let mut rng = 1;
    let mut b = buf();
    {
        let mut c = Ctx { o: &o, sel: None, rng: &mut rng };
        put(&mut b, &c, 2, 3, [9; 4], false);
        let _ = &mut c;
    }
    assert_eq!(b.get(2, 3), [9; 4]);
    assert_eq!(b.get(29, 3), [9; 4]);
    let c = Ctx { o: &o, sel: Some(Rect::new(0, 0, 10, 10)), rng: &mut rng };
    put(&mut b, &c, 5, 5, [7; 4], false);
    assert_eq!(b.get(5, 5), [7; 4]);
    assert_eq!(b.get(26, 5), [0; 4]);
}
#[test]
fn gradient_endpoints() {
    let mut o = Opts::default();
    o.gdither = false;
    let mut rng = 1;
    let mut b = buf();
    let c = Ctx { o: &o, sel: None, rng: &mut rng };
    gradient(&mut b, &c, 0, 0, 31, 0, [0, 0, 0, 255], [255, 255, 255, 255]);
    assert_eq!(b.get(0, 5)[0], 0);
    assert_eq!(b.get(31, 5)[0], 255);
    assert!(b.end());
}
#[test]
fn fill_is_undoable() {
    let o = Opts::default();
    let mut rng = 1;
    let mut b = buf();
    let c = Ctx { o: &o, sel: None, rng: &mut rng };
    flood(&mut b, &c, 3, 3, [1, 2, 3, 255]);
    b.end();
    assert_eq!(b.get(31, 31), [1, 2, 3, 255]);
    b.undo();
    assert_eq!(b.get(31, 31), [0; 4]);
}

/// QA-0036: a gradient is laid over the drawing, not poured over it; an invisible end leaves the drawing alone.
#[test]
fn an_invisible_end_leaves_the_drawing_and_an_opaque_gradient_covers_it() {
    use super::super::gradient::Fade;
    let mut o = Opts::default();
    o.gdither = false;
    o.gmode = Fade::ToClear;
    let mut rng = 1;
    let mut b = buf();
    b.begin();
    b.put(31, 5, [10, 20, 30, 255]);
    let c = Ctx { o: &o, sel: None, rng: &mut rng };
    gradient(&mut b, &c, 0, 0, 31, 0, [200, 0, 0, 255], [0, 0, 200, 255]);
    assert_eq!(b.get(0, 5), [200, 0, 0, 255], "the start of the gradient covers what was there");
    assert_eq!(b.get(31, 5), [10, 20, 30, 255], "the invisible end leaves the drawing alone");
    o.gmode = Fade::Colours;
    let c = Ctx { o: &o, sel: None, rng: &mut rng };
    gradient(&mut b, &c, 0, 0, 31, 0, [200, 0, 0, 255], [0, 0, 200, 255]);
    assert_eq!(b.get(31, 5), [0, 0, 200, 255], "colour to colour covers it");
}

#[test]
fn halfway_to_invisible_is_half_covered_with_no_colour_shift() {
    use super::super::gradient::{Fade, ends, mix};
    let (a, z) = ends(Fade::ToClear, [200, 40, 10, 255], [0, 0, 0, 255]);
    let m = mix(a, z, 0.5);
    assert!((m[3] as i32 - 128).abs() <= 1, "about half alpha, got {}", m[3]);
    assert_eq!(&m[..3], &[200, 40, 10], "no grey from the clear end");
    // On a white layer the middle is the colour mixed halfway with white.
    let mut o = Opts::default();
    o.gdither = false;
    o.gmode = Fade::ToClear;
    let mut rng = 1;
    let mut b = PixBuf::new(33, 3, vec![255; 33 * 3 * 4]);
    let c = Ctx { o: &o, sel: None, rng: &mut rng };
    gradient(&mut b, &c, 0, 0, 32, 0, [200, 40, 10, 255], [0, 0, 0, 255]);
    let p = b.get(16, 1);
    assert!((p[0] as i32 - 228).abs() <= 2 && (p[1] as i32 - 147).abs() <= 2 && (p[2] as i32 - 132).abs() <= 2, "{p:?}");
    assert_eq!(p[3], 255);
}

#[test]
fn a_gradient_with_an_invisible_end_stays_inside_the_selection() {
    use super::super::gradient::Fade;
    let mut o = Opts::default();
    o.gdither = false;
    o.gmode = Fade::FromClear;
    let mut rng = 1;
    let mut b = buf();
    let c = Ctx { o: &o, sel: Some(Rect::new(0, 0, 16, 32)), rng: &mut rng };
    gradient(&mut b, &c, 0, 0, 15, 0, [9, 9, 9, 255], [0; 4]);
    assert_eq!(b.get(15, 4), [9, 9, 9, 255]);
    assert_eq!(b.get(20, 4), [0; 4], "outside the selection is untouched");
    assert_eq!(b.get(0, 4)[3], 0, "the invisible start adds nothing");
}

#[test]
fn a_half_clear_gradient_blends_with_what_is_under_it() {
    let mut o = Opts::default();
    o.gdither = false;
    let mut rng = 1;
    let mut b = buf();
    b.begin();
    b.put(3, 3, [0, 0, 255, 255]);
    let c = Ctx { o: &o, sel: None, rng: &mut rng };
    gradient(&mut b, &c, 0, 0, 31, 0, [255, 0, 0, 128], [255, 0, 0, 128]);
    let p = b.get(3, 3);
    assert!(p[0] > 100 && p[2] > 100 && p[3] == 255, "red and blue mixed, still opaque: {p:?}");
}

/// QA-0038: a fill reaches into the soft pixels along a line instead of leaving a pale outline.
#[test]
fn a_fill_covers_the_soft_edge_of_a_line_but_not_the_line() {
    let o = Opts::default();
    let mut rng = 1;
    let mut b = PixBuf::new(16, 8, [255, 255, 255, 255].repeat(16 * 8));
    b.begin();
    for y in 0..8 {
        b.put(8, y, [0, 0, 0, 255]);
        b.put(7, y, [128, 128, 128, 255]);
        b.put(9, y, [128, 128, 128, 255]);
    }
    let c = Ctx { o: &o, sel: None, rng: &mut rng };
    flood(&mut b, &c, 2, 4, [255, 0, 0, 255]);
    assert_eq!(b.get(2, 4), [255, 0, 0, 255]);
    assert!(b.get(7, 4)[0] > 150 && b.get(7, 4)[1] < 128, "the soft edge takes on the fill: {:?}", b.get(7, 4));
    assert_eq!(b.get(8, 4), [0, 0, 0, 255], "the line itself stays");
    assert_eq!(b.get(12, 4), [255, 255, 255, 255], "the other side is not filled");
}

#[test]
fn a_fill_goes_behind_a_see_through_line_edge() {
    let o = Opts::default();
    let mut rng = 1;
    let mut b = buf();
    b.begin();
    for y in 0..32 {
        b.put(10, y, [0, 0, 0, 255]);
        b.put(9, y, [0, 0, 0, 100]);
    }
    let c = Ctx { o: &o, sel: None, rng: &mut rng };
    flood(&mut b, &c, 2, 4, [255, 0, 0, 255]);
    let edge = b.get(9, 4);
    assert_eq!(edge[3], 255, "the edge is solid now, over the fill");
    assert!(edge[0] > 100 && edge[0] < 200, "black mixed with red by its alpha: {edge:?}");
}

/// QA-0045: the transparent colour erases with the pixel tools and a fill.
#[test]
fn a_transparent_colour_erases_with_the_pencil_and_the_fill() {
    let o = Opts::default();
    let mut rng = 1;
    let mut b = PixBuf::new(16, 8, [255, 255, 255, 255].repeat(16 * 8));
    b.begin();
    let mut c = Ctx { o: &o, sel: None, rng: &mut rng };
    brush_at(&mut b, &mut c, Tool::Pencil, 3, 3, [0; 4], [0; 4]);
    assert_eq!(b.get(3, 3), [0; 4]);
    for y in 0..8 {
        b.put(8, y, [0, 0, 0, 255]);
        b.put(9, y, [128, 128, 128, 255]);
    }
    flood(&mut b, &c, 12, 4, [0; 4]);
    assert_eq!(b.get(12, 4), [0; 4], "the filled area is cleared");
    assert!(b.get(9, 4)[3] < 255 && b.get(9, 4)[0] == 128, "the soft edge fades without turning dark: {:?}", b.get(9, 4));
    assert_eq!(b.get(8, 4), [0, 0, 0, 255], "the line stays");
    assert_eq!(b.get(2, 4), [255, 255, 255, 255], "the other side stays");
}

/// QA-0140: the eraser keeps its own size when the brush's changes, and the other way round.
#[test]
fn each_tool_keeps_its_own_size() {
    let mut o = Opts::default();
    o.size = 3;
    o.brush.vals.set("size", 20.0);
    o.switch_sizes(Tool::Brush, Tool::Eraser);
    o.size = 9;
    o.brush.vals.set("size", 80.0);
    o.switch_sizes(Tool::Eraser, Tool::Brush);
    assert_eq!((o.size, o.brush.vals.num("size")), (3, 20.0));
    o.switch_sizes(Tool::Brush, Tool::Eraser);
    assert_eq!((o.size, o.brush.vals.num("size")), (9, 80.0));
}
