use super::super::symmetry::{Sym, Symmetry};
use super::super::tool_kit::Tip;
use super::*;
/// No symmetry: the stroke only.
fn none() -> Sym {
    Sym::of(&Symmetry::default(), 32.0, 32.0)
}
fn buf() -> PixBuf {
    PixBuf::new(32, 32, vec![0; 32 * 32 * 4])
}
#[test]
fn fast_stroke_has_no_gaps() {
    let o = Opts::default();
    let mut b = buf();
    let mut c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    brush_at(&mut b, &mut c, Tool::Pencil, 0, 0, [255; 4]);
    brush_line(&mut b, &mut c, Tool::Pencil, (0, 0), (31, 20), [255; 4]);
    let n = (0..32 * 32).filter(|i| b.px[i * 4 + 3] == 255).count();
    assert_eq!(n, 32);
}
#[test]
fn mirror_and_selection_clip() {
    let o = Opts::default();
    let mirror = Symmetry { x: true, ..Symmetry::default() };
    let mut b = buf();
    {
        let mut c = Ctx {
            o: &o,
            sym: Sym::of(&mirror, b.w as f32, b.h as f32),
            sel: None,
            tip: Tip::default(),
            space: crate::util::color::BlendSpace::Gamma,
        };
        put(&mut b, &c, 2, 3, [9; 4], false);
        let _ = &mut c;
    }
    assert_eq!(b.get(2, 3), [9; 4]);
    assert_eq!(b.get(29, 3), [9; 4]);
    let c =
        Ctx { o: &o, sym: none(), sel: Some(Rect::new(0, 0, 10, 10)), tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    put(&mut b, &c, 5, 5, [7; 4], false);
    assert_eq!(b.get(5, 5), [7; 4]);
    assert_eq!(b.get(26, 5), [0; 4]);
}
#[test]
fn gradient_endpoints() {
    let mut o = Opts::default();
    o.gdither = false;
    let mut b = buf();
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    gradient(&mut b, &c, 0, 0, 31, 0, [0, 0, 0, 255], [255, 255, 255, 255]);
    assert_eq!(b.get(0, 5)[0], 0);
    assert_eq!(b.get(31, 5)[0], 255);
    assert!(b.end());
}
#[test]
fn fill_is_undoable() {
    let o = Opts::default();
    let mut b = buf();
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    flood_seen(&mut b, None, &c, 3, 3, [1, 2, 3, 255]);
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
    let mut b = buf();
    b.begin();
    b.put(31, 5, [10, 20, 30, 255]);
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    gradient(&mut b, &c, 0, 0, 31, 0, [200, 0, 0, 255], [0, 0, 200, 255]);
    assert_eq!(b.get(0, 5), [200, 0, 0, 255], "the start of the gradient covers what was there");
    assert_eq!(b.get(31, 5), [10, 20, 30, 255], "the invisible end leaves the drawing alone");
    o.gmode = Fade::Colours;
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    gradient(&mut b, &c, 0, 0, 31, 0, [200, 0, 0, 255], [0, 0, 200, 255]);
    assert_eq!(b.get(31, 5), [0, 0, 200, 255], "colour to colour covers it");
}

#[test]
fn halfway_to_invisible_is_half_covered_with_no_colour_shift() {
    use super::super::gradient::{Fade, ends};
    use crate::ui::gradient::mix;
    let (a, z) = ends(Fade::ToClear, [200, 40, 10, 255], [0, 0, 0, 255]);
    let m = mix(a, z, 0.5);
    assert!((m[3] as i32 - 128).abs() <= 1, "about half alpha, got {}", m[3]);
    assert_eq!(&m[..3], &[200, 40, 10], "no grey from the clear end");
    // On a white layer the middle is the colour mixed halfway with white.
    let mut o = Opts::default();
    o.gdither = false;
    o.gmode = Fade::ToClear;
    let mut b = PixBuf::new(33, 3, vec![255; 33 * 3 * 4]);
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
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
    let mut b = buf();
    let c =
        Ctx { o: &o, sym: none(), sel: Some(Rect::new(0, 0, 16, 32)), tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    gradient(&mut b, &c, 0, 0, 15, 0, [9, 9, 9, 255], [0; 4]);
    assert_eq!(b.get(15, 4), [9, 9, 9, 255]);
    assert_eq!(b.get(20, 4), [0; 4], "outside the selection is untouched");
    assert_eq!(b.get(0, 4)[3], 0, "the invisible start adds nothing");
}

#[test]
fn a_half_clear_gradient_blends_with_what_is_under_it() {
    let mut o = Opts::default();
    o.gdither = false;
    let mut b = buf();
    b.begin();
    b.put(3, 3, [0, 0, 255, 255]);
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    gradient(&mut b, &c, 0, 0, 31, 0, [255, 0, 0, 128], [255, 0, 0, 128]);
    let p = b.get(3, 3);
    assert!(p[0] > 100 && p[2] > 100 && p[3] == 255, "red and blue mixed, still opaque: {p:?}");
}

/// QA-0038: a fill reaches into the soft pixels along a line instead of leaving a pale outline.
#[test]
fn a_fill_covers_the_soft_edge_of_a_line_but_not_the_line() {
    let o = Opts::default();
    let mut b = PixBuf::new(16, 8, [255, 255, 255, 255].repeat(16 * 8));
    b.begin();
    for y in 0..8 {
        b.put(8, y, [0, 0, 0, 255]);
        b.put(7, y, [128, 128, 128, 255]);
        b.put(9, y, [128, 128, 128, 255]);
    }
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    flood_seen(&mut b, None, &c, 2, 4, [255, 0, 0, 255]);
    assert_eq!(b.get(2, 4), [255, 0, 0, 255]);
    assert!(b.get(7, 4)[0] > 150 && b.get(7, 4)[1] < 128, "the soft edge takes on the fill: {:?}", b.get(7, 4));
    assert_eq!(b.get(8, 4), [0, 0, 0, 255], "the line itself stays");
    assert_eq!(b.get(12, 4), [255, 255, 255, 255], "the other side is not filled");
}

#[test]
fn a_fill_goes_behind_a_see_through_line_edge() {
    let o = Opts::default();
    let mut b = buf();
    b.begin();
    for y in 0..32 {
        b.put(10, y, [0, 0, 0, 255]);
        b.put(9, y, [0, 0, 0, 100]);
    }
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    flood_seen(&mut b, None, &c, 2, 4, [255, 0, 0, 255]);
    let edge = b.get(9, 4);
    assert_eq!(edge[3], 255, "the edge is solid now, over the fill");
    assert!(edge[0] > 100 && edge[0] < 200, "black mixed with red by its alpha: {edge:?}");
}

/// QA-0045: the transparent colour erases with the pixel tools and a fill.
#[test]
fn a_transparent_colour_erases_with_the_pencil_and_the_fill() {
    let o = Opts::default();
    let mut b = PixBuf::new(16, 8, [255, 255, 255, 255].repeat(16 * 8));
    b.begin();
    let mut c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    brush_at(&mut b, &mut c, Tool::Pencil, 3, 3, [0; 4]);
    assert_eq!(b.get(3, 3), [0; 4]);
    for y in 0..8 {
        b.put(8, y, [0, 0, 0, 255]);
        b.put(9, y, [128, 128, 128, 255]);
    }
    flood_seen(&mut b, None, &c, 12, 4, [0; 4]);
    assert_eq!(b.get(12, 4), [0; 4], "the filled area is cleared");
    assert!(b.get(9, 4)[3] < 255 && b.get(9, 4)[0] == 128, "the soft edge fades without turning dark: {:?}", b.get(9, 4));
    assert_eq!(b.get(8, 4), [0, 0, 0, 255], "the line stays");
    assert_eq!(b.get(2, 4), [255, 255, 255, 255], "the other side stays");
}
#[test]
fn paper_is_off_until_switched_on_and_falls_back_to_plain_paper() {
    let mut o = Opts::default();
    assert!(o.paper().is_none());
    o.paper = true;
    o.paper_kind = "No such grain".into();
    o.paper_scale = 10_000.0;
    let p = o.paper().expect("paper on");
    assert!((p.depth - 0.6).abs() < 1e-5);
    assert!((p.scale - PAPER_SCALE.1 / 100.0).abs() < 1e-5);
    o.paper_depth = 0.0;
    assert!(o.paper().is_none());
}

/// A fill at tolerance 0 leaves the edge of a neighbouring flat shape alone, however close its colour.
#[test]
fn a_fill_leaves_the_edge_of_a_neighbouring_flat_shape_alone() {
    let o = Opts::default();
    let grey = [240, 240, 240, 255];
    let mut b = PixBuf::new(16, 8, [255, 255, 255, 255].repeat(16 * 8));
    b.begin();
    for y in 0..8 {
        for x in 8..16 {
            b.put(x, y, grey);
        }
    }
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    flood_seen(&mut b, None, &c, 2, 4, [255, 0, 0, 255]);
    assert_eq!(b.get(7, 4), [255, 0, 0, 255]);
    assert_eq!(b.get(8, 4), grey, "the neighbouring shape's edge keeps its colour");
}

/// A copy turned by an angle that is not a right angle has no pinholes.
#[test]
fn a_radial_copy_at_an_angle_is_solid() {
    let mut o = Opts::default();
    let radial = Symmetry { kind: super::super::symmetry::Kind::Radial, n: 8, at: (0.5, 0.5), ..Symmetry::default() };
    o.fill_shape = true;
    let mut b = PixBuf::new(64, 64, vec![0; 64 * 64 * 4]);
    let mut c =
        Ctx { o: &o, sym: Sym::of(&radial, 64.0, 64.0), sel: None, tip: Tip::default(), space: crate::util::color::BlendSpace::Gamma };
    shape(&mut b, &mut c, Outline::Rect, 44, 28, 52, 36, [255; 4], false);
    // The middle of the square (48.5, 32.5) turned 45° about (32, 32) lands near (43.3, 44.0).
    for y in 42..=46 {
        for x in 41..=45 {
            assert_eq!(b.get(x, y)[3], 255, "hole at {x}, {y}");
        }
    }
}

#[test]
fn every_tool_has_one_spec_with_a_unique_action() {
    let all = [
        Tool::Brush,
        Tool::Pencil,
        Tool::Eraser,
        Tool::Fill,
        Tool::Line,
        Tool::Shape,
        Tool::Gradient,
        Tool::Pick,
        Tool::Select,
        Tool::Lasso,
        Tool::Text,
        Tool::Move,
        Tool::Wand,
        Tool::ColourRange,
        Tool::Rotate,
        Tool::Crop,
    ];
    assert_eq!(all.len(), SPECS.len());
    for t in all {
        assert_eq!(SPECS.iter().filter(|s| s.tool == t).count(), 1, "{t:?}");
    }
    for (n, a) in SPECS.iter().enumerate() {
        assert!(SPECS[n + 1..].iter().all(|b| b.action.id != a.action.id), "{} twice", a.action.id);
    }
}

#[test]
fn capabilities_come_from_the_kind() {
    assert!(Tool::Wand.selects() && Tool::Wand.spec().click && !Tool::Wand.snaps());
    assert!(Tool::Crop.snaps() && !Tool::Crop.selects() && !Tool::Crop.spec().symmetry && !Tool::Crop.sized());
    assert!(Tool::Lasso.snaps() && Tool::Shape.snaps() && !Tool::Brush.snaps());
    assert!(Tool::Brush.freehand() && Tool::Eraser.freehand() && !Tool::Line.freehand());
    assert!(Tool::Line.sized() && !Tool::Fill.sized());
    assert!(Tool::Pencil.spec().symmetry && !Tool::Fill.spec().symmetry);
    assert!(!Tool::Eraser.spec().lays_colour && Tool::Gradient.spec().lays_colour);
    assert!(Tool::Eraser.spec().smooth && Tool::Shape.spec().smooth && !Tool::Pencil.spec().smooth);
}

#[test]
fn the_shape_tool_draws_what_the_bar_says() {
    let mut o = Opts::default();
    assert_eq!(Tool::Shape.outline(&o), Some(Outline::Rect));
    o.ellipse = true;
    assert_eq!(Tool::Shape.outline(&o), Some(Outline::Ellipse));
    assert_eq!(Tool::Line.outline(&o), Some(Outline::Line));
    assert_eq!(Tool::Brush.outline(&o), None);
    for was in ["\"Rect\"", "\"Ellipse\""] {
        assert_eq!(serde_json::from_str::<Tool>(was).unwrap(), Tool::Shape, "a saved {was} opens as the Shape tool");
    }
}

#[test]
fn hidden_parts_stay_out_of_sight() {
    assert!(hidden(Hidden::TextTool) && !Tool::Text.shown());
    assert!(hidden(Hidden::HoldSnap));
    assert!(Tool::Brush.shown());
    assert!(!Tool::Rotate.spec().symmetry && !Tool::Rotate.spec().lays_colour);
}

#[test]
fn the_tools_that_became_brushes_load_as_the_brush() {
    for old in ["Smudge", "Blur", "Spray", "Dither", "Clone", "Heal"] {
        assert_eq!(serde_json::from_str::<Tool>(&format!("\"{old}\"")).unwrap(), Tool::Brush);
    }
}

#[test]
fn only_the_picker_and_rotate_view_spring_back() {
    assert!(Tool::Pick.springs());
    assert!(Tool::Rotate.springs());
    assert!(!Tool::Brush.springs());
    assert!(!Tool::Eraser.springs());
}

#[test]
fn an_arrow_line_has_a_head_and_a_plain_one_does_not() {
    let drawn = |arrow: bool| {
        let mut b = buf();
        let o = Opts { arrow, ..Opts::default() };
        let tip = Tip { size: 1, round: true };
        let mut c = Ctx { o: &o, sym: none(), sel: None, tip, space: Default::default() };
        shape(&mut b, &mut c, Outline::Line, 5, 16, 26, 16, [255; 4], false);
        b.px.chunks(4).filter(|p| p[3] > 0).count()
    };
    assert!(drawn(true) > drawn(false));
    assert_eq!(line_parts(true, (3.0, 3.0), (3.0, 3.0), 2.0), vec![((3.0, 3.0), (3.0, 3.0))], "a click still leaves its dot");
}

#[test]
fn a_see_through_fill_behind_a_line_edge_adds_up_like_layers() {
    let o = Opts::default();
    let mut b = buf();
    b.begin();
    for y in 0..32 {
        b.put(10, y, [0, 0, 0, 255]);
        b.put(9, y, [0, 0, 0, 100]);
    }
    let space = crate::util::color::BlendSpace::Gamma;
    let c = Ctx { o: &o, sym: none(), sel: None, tip: Tip::default(), space };
    flood_seen(&mut b, None, &c, 2, 4, [255, 0, 0, 100]);
    assert_eq!(b.get(9, 4), crate::gfx::brush::live::over([255, 0, 0, 100], [0, 0, 0], 100.0 / 255.0, false, space));
}
