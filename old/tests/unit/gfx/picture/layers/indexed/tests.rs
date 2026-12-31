use super::*;

const RED: [u8; 3] = [255, 0, 0];
const BLACK: [u8; 3] = [0, 0, 0];

fn canvas(px: [u8; 4]) -> (Stack, PixBuf) {
    (Stack::default(), PixBuf::new(70, 4, px.repeat(70 * 4)))
}
fn index(s: &mut Stack, b: &mut PixBuf, to: Option<Arc<Slots>>) {
    s.repaint(b, ("swatches", "Lock"), to.clone(), |i| {
        if let Some(l) = &to {
            l.snap(i);
        }
    });
}

#[test]
fn indexing_snaps_every_layer_and_undoes_as_one_step() {
    let (mut s, mut b) = canvas([200, 10, 10, 255]);
    s.add(&mut b, Some([20, 20, 20, 90].repeat(70 * 4)), None);
    s.resync();
    let to = Slots::new(&[RED, BLACK, RED], None);
    assert_eq!(to.as_ref().unwrap().colours, [RED, BLACK], "each colour once");
    index(&mut s, &mut b, to.clone());
    assert_eq!(b.get(3, 3), [0, 0, 0, 90], "alpha stays");
    assert_eq!(s.pixels(0, &b).get(3, 3), [255, 0, 0, 255]);
    assert!(s.undo(&mut b));
    assert_eq!((b.get(3, 3), s.pixels(0, &b).get(3, 3)), ([20, 20, 20, 90], [200, 10, 10, 255]));
    assert!(s.colours.is_none() && b.colours.is_none(), "undo lets go too");
    assert!(s.redo(&mut b));
    assert_eq!((s.colours.clone(), b.get(3, 3)), (to, [0, 0, 0, 90]));
}

#[test]
fn strokes_on_an_indexed_canvas_use_its_colours() {
    let (mut s, mut b) = canvas([0; 4]);
    index(&mut s, &mut b, Slots::new(&[RED, BLACK], None));
    b.begin();
    b.put(68, 1, [180, 60, 60, 255]);
    assert!(b.end());
    assert_eq!(b.get(68, 1), [255, 0, 0, 255]);
    s.wrote();
    assert!(s.undo(&mut b));
    assert_eq!(b.get(68, 1), [0; 4]);
    // The next layer drawn on keeps to them too.
    s.add(&mut b, None, None);
    b.begin();
    b.put(1, 1, [30, 10, 10, 255]);
    b.end();
    assert_eq!(b.get(1, 1), [0, 0, 0, 255]);
}

#[test]
fn a_mask_is_not_snapped() {
    let (mut s, mut b) = canvas([255, 0, 0, 255]);
    s.colours = Slots::new(&[RED], None);
    s.lend_colours(&mut b);
    assert!(b.colours.is_some());
    s.add_mask(&mut b, None);
    s.edit_mask(&mut b, true);
    s.lend_colours(&mut b);
    assert!(b.colours.is_none());
}

#[test]
fn a_machine_limits_colours_and_alpha() {
    let (s, b) = canvas([90, 120, 30, 255]);
    let gb = s.fitted(&b, &[], retro::machine("Game Boy").unwrap()).unwrap();
    assert_eq!(gb.colours.len(), 4, "a small fixed set is there whole");
    assert_eq!(gb.nearest([15, 60, 15, 100])[3], 0, "half-clear pixels go");
    assert_eq!(gb.nearest([15, 60, 15, 200]), [15, 56, 15, 255]);
    let (s, b) = canvas([0; 4]);
    let nes = s.fitted(&b, &[RED, BLACK], retro::machine("NES").unwrap()).unwrap();
    assert!(!nes.colours.is_empty() && nes.colours.len() <= 3, "an empty canvas takes the palette's colours");
}

#[test]
fn the_slots_are_saved_with_the_layers() {
    let (mut s, mut b) = canvas([255, 0, 0, 255]);
    assert!(s.flat_keeps_all());
    index(&mut s, &mut b, Slots::new(&[RED, BLACK], retro::machine("PICO-8")));
    let (meta, pictures) = s.save(&b).unwrap().expect("an indexed canvas is more than its picture");
    let (back, live) = Stack::load(&meta, &pictures, &b.px, b.w, b.h).unwrap();
    assert_eq!((back.colours, live.colours), (s.colours.clone(), s.colours), "the buffer drawn on keeps to them at once");
}

#[test]
fn a_smooth_resize_and_a_new_layer_stay_in_the_colours() {
    let (mut s, mut b) = canvas([0, 0, 0, 255]);
    b.px[..4].copy_from_slice(&[255, 0, 0, 255]);
    index(&mut s, &mut b, Slots::new(&[RED, BLACK], None));
    s.reshape(&mut b, ("fit", "Resize"), super::super::Remap::framed((1.0, 1.0), (0, 0)), |i| {
        super::super::super::ops::resize_bicubic(i, 150, 9)
    });
    let known = |b: &PixBuf| b.px.chunks(4).all(|p| p[3] == 0 || p[..3] == RED || p[..3] == BLACK);
    assert!(known(&b));
    s.add(&mut b, Some([90, 80, 70, 255].repeat(150 * 9)), None);
    assert!(known(&b));
}

#[test]
fn the_slots_follow_in_and_out_of_a_mask() {
    let (mut s, mut b) = canvas([255, 0, 0, 255]);
    index(&mut s, &mut b, Slots::new(&[RED], None));
    s.add_mask(&mut b, None);
    s.edit_mask(&mut b, true);
    index(&mut s, &mut b, None);
    s.edit_mask(&mut b, false);
    assert!(b.colours.is_none(), "let go while on the mask");
}

fn paint(s: &mut Stack, b: &mut PixBuf, x: i32, c: [u8; 3]) {
    b.begin();
    b.put(x, 0, [c[0], c[1], c[2], 255]);
    b.end();
    s.wrote();
}
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255; 3];

#[test]
fn a_changed_colour_recolours_every_layer_and_its_fill() {
    let (mut s, mut b) = canvas([255, 0, 0, 255]);
    let fill = super::super::Fill { kind: super::super::FillKind::Solid, ink: [250, 0, 0, 255], paper: [0; 4], cell: 1, at: [0; 2] };
    index(&mut s, &mut b, Slots::new(&[RED, BLACK], None));
    s.add_fill(&mut b, fill);
    s.resync();
    let was = s.colours.clone().unwrap();
    s.recolour(&mut b, ("swatches", "Change a colour"), Arc::new(was.with_colour(0, WHITE).unwrap()), false);
    s.recolour(&mut b, ("swatches", "Change a colour"), Arc::new(was.with_colour(0, BLUE).unwrap()), true);
    let seen = |s: &Stack, b: &PixBuf| (s.list[1].fill.unwrap().ink, s.pixels(1, b).get(0, 0), s.pixels(0, b).get(0, 0));
    assert_eq!(seen(&s, &b), ([0, 0, 255, 255], [0, 0, 255, 255], [0, 0, 255, 255]));
    assert!(s.undo(&mut b));
    assert_eq!(seen(&s, &b), ([250, 0, 0, 255], [255, 0, 0, 255], [255, 0, 0, 255]), "a drag in the picker is one step");
    assert!(s.redo(&mut b));
    assert_eq!(seen(&s, &b).2, [0, 0, 255, 255]);
}

#[test]
fn undo_after_the_palette_changed_brings_paint_back_in_its_new_colours() {
    let (mut s, mut b) = canvas([255, 0, 0, 255]);
    index(&mut s, &mut b, Slots::new(&[RED, BLACK], None));
    paint(&mut s, &mut b, 3, BLACK);
    s.reshape(&mut b, ("fit", "Flip"), super::super::Remap::framed((1.0, 1.0), (0, 0)), |i| Img { w: i.w, h: i.h, d: i.d.clone() });
    let to = s.colours.clone().unwrap().placed(&[BLUE, WHITE]).unwrap();
    assert!(s.follow(&mut b, &to).is_some());
    assert!(s.follow(&mut b, &to).is_none(), "only once");
    assert_eq!((b.get(3, 0), b.get(4, 0)), ([255; 4], [0, 0, 255, 255]));
    assert!(s.undo(&mut b), "the flip");
    assert_eq!((b.get(3, 0), b.get(4, 0)), ([255; 4], [0, 0, 255, 255]));
    assert!(s.undo(&mut b), "the stroke");
    assert_eq!(b.get(3, 0), [0, 0, 255, 255]);
    assert!(s.redo(&mut b));
    assert_eq!(b.get(3, 0), [255; 4]);
}
