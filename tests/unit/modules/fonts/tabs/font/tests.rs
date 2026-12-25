use super::*;
use ab_glyph::Font;
fn line(m: &mut [u8], a: (f32, f32), b: (f32, f32), r: f32) {
    for i in 0..=80 {
        let t = i as f32 / 80.0;
        stamp(m, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r, r, 0.0, false);
    }
}
fn letter_o() -> Vec<u8> {
    let mut m = vec![0u8; CELL * CELL];
    for i in 0..200 {
        let t = i as f32 / 200.0 * std::f32::consts::TAU;
        stamp(&mut m, 256.0 + t.cos() * 70.0, 270.0 + t.sin() * 90.0, 16.0, 16.0, 0.0, false);
    }
    m
}
#[test]
fn drawn_glyphs_become_a_font_that_parses() {
    let mut f = FontTab::default();
    f.doc.draw('o', letter_o());
    let mut l = vec![0u8; CELL * CELL];
    line(&mut l, (256.0, 60.0), (256.0, 360.0), 15.0);
    f.doc.draw('l', l);
    let bytes = f.making().build().unwrap().bytes;
    let font = ab_glyph::FontRef::try_from_slice(&bytes).expect("parses");
    let o = font.outline(font.glyph_id('o')).expect("o has an outline");
    assert!((o.bounds.min.x - 40.0).abs() < 4.0, "{:?}", o.bounds);
    assert!((o.bounds.max.x - o.bounds.min.x - 172.0 * UNIT).abs() < 8.0, "{:?}", o.bounds);
    assert!(o.bounds.max.y < 0.0 && o.bounds.max.y > -50.0 && (o.bounds.min.y - 490.0).abs() < 6.0, "{:?}", o.bounds);
    let g = font.glyph_id('o').with_scale_and_position(200.0, ab_glyph::point(0.0, 160.0));
    let og = font.outline_glyph(g).unwrap();
    let b = og.px_bounds();
    let (w, h) = (b.width() as usize, b.height() as usize);
    let mut px = vec![0f32; w * h];
    og.draw(|x, y, c| px[y as usize * w + x as usize] = c);
    assert!(px[h / 2 * w + w / 2] < 0.1, "counter is filled");
    assert!(px[h / 2 * w + 3] > 0.8 || px[h / 2 * w + 5] > 0.8, "ring is missing");
    assert!(font.outline(font.glyph_id('l')).is_some());
    assert!(font.h_advance_unscaled(font.glyph_id(' ')) == 280.0);
}
#[test]
fn fallback_and_ligatures_reach_the_font() {
    let mut f = FontTab::default();
    f.doc.draw('o', letter_o());
    f.doc.sets.push("e_smile".into());
    for typed in ["fi", "fi", "->", "x"] {
        f.add_lig(typed);
    }
    assert_eq!(f.doc.ligs.len(), 2);
    let (fi, arrow) = (f.doc.ligs[0].cp, f.doc.ligs[1].cp);
    assert_eq!(fi, '\u{FB01}');
    assert_eq!(arrow, '\u{E000}');
    f.doc.draw(fi, letter_o());
    f.rebuild_list();
    assert_eq!(f.doc.label(fi), "fi");
    // As in the font: f and i are not in it, so nothing can be joined, until the fallback has them.
    assert_eq!(f.doc.joined("fix", |c| f.covers(c)), vec!['f', 'i', 'x']);
    f.doc.fallback = true;
    assert_eq!(f.doc.joined("fix", |c| f.covers(c)), vec![fi, 'x']);
    f.doc.fallback = false;
    assert!(f.list.contains(&arrow));
    let font = ab_glyph::FontVec::try_from_vec(f.making().build().unwrap().bytes).unwrap();
    assert_eq!(font.glyph_id('A').0, 0);
    assert_ne!(font.glyph_id(fi).0, 0);
    f.doc.fallback = true;
    let bytes = f.making().build().unwrap().bytes;
    let font = ab_glyph::FontRef::try_from_slice(&bytes).unwrap();
    for c in ['A', 'z', '7', '?', 'f', 'i', '\u{1F600}'] {
        assert_ne!(font.glyph_id(c).0, 0, "{c}");
        assert!(font.outline(font.glyph_id(c)).is_some(), "{c}");
    }
    assert_eq!(font.glyph_id('Ω').0, 0);
    assert_eq!(font.glyph_id(arrow).0, 0);
    assert!(bytes.windows(4).any(|w| w == b"GSUB"));
    let h = font.outline(font.glyph_id('H')).unwrap().bounds;
    assert!((h.max.y.max(h.min.y) - 700.0).abs() < 3.0);
    f.doc.fallback_all = true;
    let all = ab_glyph::FontVec::try_from_vec(f.making().build().unwrap().bytes).unwrap();
    assert_ne!(all.glyph_id('Ω').0, 0);
    assert!(all.glyph_count() > 2000);
    if let Ok(p) = std::env::var("KILN_FONT_OUT2") {
        std::fs::write(p, &bytes).unwrap();
    }
}
/// Everything of a font comes back from its project, also what this Kiln cannot read.
#[test]
fn save_and_load_round_trip() {
    let mut f = FontTab::default();
    assert!(f.entries().is_empty());
    f.doc.draw('é', letter_o());
    f.doc.name = "Round Trip".into();
    f.doc.adj.insert('é', [5, -3]);
    kern::add(&mut f.doc.kern, 'é', "A\u{1F600}".chars());
    f.doc.marks.insert('é', marks::Mark::Redraw);
    f.pages = Pages { next_batch: 3, layouts: vec![sheet::paginate(&['é'], 0, sheet::BOXES[1].1, 2)] };
    let mut saved: HashMap<String, Vec<u8>> = f.entries().into_iter().collect();
    saved.insert("g/0041.png".into(), b"broken".to_vec());
    let mut back = FontTab::default();
    back.load(&saved);
    assert_eq!((&back.doc, &back.pages), (&f.doc, &f.pages));
    assert_eq!(back.entries().into_iter().collect::<HashMap<_, _>>(), saved);
    saved.insert("font.json".into(), b"{".to_vec());
    back.load(&saved);
    assert_eq!(back.doc.name, Doc::default().name);
    assert!(back.entries().contains(&(UNREAD_DOC.into(), b"{".to_vec())));
}
#[test]
fn fill_needs_a_closed_outline_and_undo_restores() {
    let mut f = FontTab::default();
    f.sel = 'o';
    f.doc.draw('o', letter_o());
    f.keep_step();
    f.tool = Tool::Fill;
    f.press(pos2(256.0, 270.0), false);
    assert!(f.doc.drawings[&'o'][270 * CELL + 256] == 255);
    f.undo_step(false);
    assert!(f.doc.drawings[&'o'][270 * CELL + 256] == 0);
    f.undo_step(true);
    assert!(f.doc.drawings[&'o'][270 * CELL + 256] == 255);
    let before = f.doc.drawings[&'o'].clone();
    f.press(pos2(20.0, 20.0), false);
    assert!(f.doc.drawings[&'o'] == before, "an open area was flooded");
}
#[test]
fn accents_are_built_from_letter_and_mark() {
    let mut f = FontTab::default();
    f.doc.sets.push("west".into());
    f.doc.sets.push("marks".into());
    let mut e = vec![0u8; CELL * CELL];
    line(&mut e, (200.0, 200.0), (300.0, 360.0), 14.0);
    f.doc.draw('e', e);
    let mut ac = vec![0u8; CELL * CELL];
    line(&mut ac, (240.0, 300.0), (270.0, 270.0), 8.0);
    f.doc.draw('´', ac);
    let mut i = vec![0u8; CELL * CELL];
    line(&mut i, (256.0, 220.0), (256.0, 360.0), 12.0);
    stamp(&mut i, 256.0, 170.0, 13.0, 13.0, 0.0, false);
    f.doc.draw('i', i);
    f.rebuild_list();
    let list = f.list.clone();
    assert!(f.doc.build_accents(&list) >= 2);
    let (eb, ea) = (ink_box(&f.doc.drawings[&'e']).unwrap(), ink_box(&f.doc.drawings[&'é']).unwrap());
    assert!(ea.1 < eb.1 && ea.3 == eb.3, "the mark goes above the letter");
    let ii = &f.doc.drawings[&'í'];
    assert_eq!(trace::contours(ii, CELL, CELL).len(), 2);
}
/// A file from before kerning and marks has neither, and keeps the rest.
#[test]
fn an_older_file_still_loads() {
    let mut old = serde_json::to_value(Doc { name: "Old".into(), cap: 650, ..Doc::default() }).unwrap();
    let fields = old.as_object_mut().unwrap();
    assert!(fields.remove("kern").is_some() && fields.remove("marks").is_some());
    let back: Doc = serde_json::from_value(old).unwrap();
    assert_eq!(back, Doc { name: "Old".into(), cap: 650, ..Doc::default() });
}
#[test]
fn kerning_reaches_the_font_and_goes_with_its_ligature() {
    let mut f = FontTab::default();
    f.add_lig("fi");
    let fi = f.doc.ligs[0].cp;
    for c in ['o', 'x', fi] {
        f.doc.draw(c, letter_o());
    }
    f.doc.kern = kern::Pairs::from([('o', BTreeMap::from([('x', -35), (fi, 12)]))]);
    let bytes = f.making().build().unwrap().bytes;
    let font = ab_glyph::FontRef::try_from_slice(&bytes).unwrap();
    let kern = |a: char, b: char| font.kern_unscaled(font.glyph_id(a), font.glyph_id(b));
    assert_eq!((kern('o', 'x'), kern('o', fi), kern('x', 'o')), (-35.0, 12.0, 0.0));
    f.doc.marks.insert(fi, marks::Mark::Checked);
    f.doc.forget(fi);
    assert_eq!(f.doc.kern[&'o'], BTreeMap::from([('x', -35)]));
    assert_eq!(f.doc.mark(fi), None);
}
#[test]
fn only_a_drawn_character_has_its_mark() {
    let mut f = FontTab::default();
    f.doc.marks.insert('o', marks::Mark::Checked);
    assert_eq!(f.doc.mark('o'), None);
    f.doc.draw('o', letter_o());
    assert_eq!(f.doc.mark('o'), Some(marks::Mark::Checked));
}
/// Undo covers all of the font; a stroke is one step, and a click that changes nothing is none.
#[test]
fn every_change_is_a_step() {
    let mut f = FontTab::default();
    f.sel = 'o';
    f.press(pos2(200.0, 200.0), false);
    assert!(f.drawing_now());
    f.undo_step(false);
    assert!(f.doc.is_drawn('o'), "nothing is undone under the pen");
    f.release();
    f.keep_step();
    f.tool = Tool::Eraser;
    f.press(pos2(20.0, 20.0), false);
    f.release();
    f.doc.kern = kern::Pairs::from([('o', BTreeMap::from([('x', -35)]))]);
    assert_eq!(f.undo_next(false), UndoNext::Step("kerning".into()));
    f.keep_step();
    f.pages.next_batch = 4;
    f.undo_step(false);
    assert!(f.doc.kern.is_empty() && f.doc.is_drawn('o'));
    assert_eq!(f.undo_next(false), UndoNext::Step("change to o".into()));
    f.undo_step(false);
    assert!(!f.doc.is_drawn('o'));
    assert_eq!((f.undo_next(false), f.pages.next_batch), (UndoNext::Nothing, 4));
}
/// A drawing moved out of its box is gone, not an empty one.
#[test]
fn a_drawing_moved_out_is_not_kept_empty() {
    let mut f = FontTab::default();
    f.sel = 'o';
    f.doc.draw('o', letter_o());
    f.tool = Tool::Move;
    f.press(pos2(0.0, 0.0), false);
    f.move_to(pos2(600.0, 0.0));
    f.release();
    assert!(!f.doc.is_drawn('o'));
}
