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
