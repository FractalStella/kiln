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
    f.set_mask('o', Some(letter_o()));
    let mut l = vec![0u8; CELL * CELL];
    line(&mut l, (256.0, 60.0), (256.0, 360.0), 15.0);
    f.set_mask('l', Some(l));
    let bytes = f.build_font().unwrap();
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
    f.set_mask('o', Some(letter_o()));
    f.doc.sets.push("e_smile".into());
    assert!(f.add_lig("fi"));
    assert!(!f.add_lig("fi"));
    assert!(f.add_lig("->"));
    assert!(!f.add_lig("x"));
    let (fi, arrow) = (f.doc.ligs[0].cp, f.doc.ligs[1].cp);
    assert_eq!(fi, '\u{FB01}');
    assert_eq!(arrow, '\u{E000}');
    f.set_mask(fi, Some(letter_o()));
    f.rebuild_list();
    assert_eq!(f.label(fi), "fi");
    assert_eq!(f.joined("fix"), vec![fi, 'x']);
    assert!(f.list.contains(&arrow));
    let font = ab_glyph::FontVec::try_from_vec(f.build_font().unwrap()).unwrap();
    assert_eq!(font.glyph_id('A').0, 0);
    assert_ne!(font.glyph_id(fi).0, 0);
    f.doc.fallback = true;
    let bytes = f.build_font().unwrap();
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
    let all = ab_glyph::FontVec::try_from_vec(f.build_font().unwrap()).unwrap();
    assert_ne!(all.glyph_id('Ω').0, 0);
    assert!(all.glyph_count() > 2000);
    if let Ok(p) = std::env::var("KILN_FONT_OUT2") {
        std::fs::write(p, &bytes).unwrap();
    }
}
#[test]
fn save_and_load_round_trip() {
    let mut f = FontTab::default();
    f.set_mask('é', Some(letter_o()));
    f.doc.name = "Round Trip".into();
    f.doc.adj.insert('é', [5, -3]);
    kern::add(&mut f.doc.kern, 'é', "A\u{1F600}".chars());
    f.doc.marks.insert('é', marks::Mark::Redraw);
    f.doc.sets.push("west".into());
    let doc = serde_json::to_vec(&f.doc).unwrap();
    let png = crate::imgfmt::png(CELL as u32, CELL as u32, &f.masks[&'é'], image::ExtendedColorType::L8).unwrap();
    let back: Doc = serde_json::from_slice(&doc).unwrap();
    assert_eq!(back, f.doc);
    assert_eq!(crate::imgfmt::load(&png).unwrap().to_luma8().into_raw(), f.masks[&'é']);
}
#[test]
fn fill_needs_a_closed_outline_and_undo_restores() {
    let mut f = FontTab::default();
    f.sel = 'o';
    f.set_mask('o', Some(letter_o()));
    f.tool = Tool::Fill;
    f.press(pos2(256.0, 270.0), false);
    assert!(f.masks[&'o'][270 * CELL + 256] == 255);
    f.step(true);
    assert!(f.masks[&'o'][270 * CELL + 256] == 0);
    f.step(false);
    assert!(f.masks[&'o'][270 * CELL + 256] == 255);
    let before = f.masks[&'o'].clone();
    f.press(pos2(20.0, 20.0), false);
    assert!(f.masks[&'o'] == before, "an open area was flooded");
}
#[test]
fn accents_are_built_from_letter_and_mark() {
    let mut f = FontTab::default();
    f.doc.sets.push("west".into());
    f.doc.sets.push("marks".into());
    let mut e = vec![0u8; CELL * CELL];
    line(&mut e, (200.0, 200.0), (300.0, 360.0), 14.0);
    f.set_mask('e', Some(e));
    let mut ac = vec![0u8; CELL * CELL];
    line(&mut ac, (240.0, 300.0), (270.0, 270.0), 8.0);
    f.set_mask('´', Some(ac));
    let mut i = vec![0u8; CELL * CELL];
    line(&mut i, (256.0, 220.0), (256.0, 360.0), 12.0);
    stamp(&mut i, 256.0, 170.0, 13.0, 13.0, 0.0, false);
    f.set_mask('i', Some(i));
    f.rebuild_list();
    assert!(f.build_accents() >= 2);
    let (eb, ea) = (ink_box(&f.masks[&'e']).unwrap(), ink_box(&f.masks[&'é']).unwrap());
    assert!(ea.1 < eb.1 && ea.3 == eb.3, "the mark goes above the letter");
    let ii = &f.masks[&'í'];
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
    assert!(f.add_lig("fi"));
    let fi = f.doc.ligs[0].cp;
    for c in ['o', 'x', fi] {
        f.set_mask(c, Some(letter_o()));
    }
    f.doc.kern = kern::Pairs::from([('o', BTreeMap::from([('x', -35), (fi, 12)]))]);
    let bytes = f.build_font().unwrap();
    let font = ab_glyph::FontRef::try_from_slice(&bytes).unwrap();
    let kern = |a: char, b: char| font.kern_unscaled(font.glyph_id(a), font.glyph_id(b));
    assert_eq!((kern('o', 'x'), kern('o', fi), kern('x', 'o')), (-35.0, 12.0, 0.0));
    f.doc.marks.insert(fi, marks::Mark::Checked);
    f.doc.forget(fi);
    assert_eq!(f.doc.kern[&'o'], BTreeMap::from([('x', -35)]));
    assert_eq!(f.mark(fi), None);
}
#[test]
fn only_a_drawn_character_has_its_mark() {
    let mut f = FontTab::default();
    f.doc.marks.insert('o', marks::Mark::Checked);
    assert_eq!(f.mark('o'), None);
    f.set_mask('o', Some(letter_o()));
    assert_eq!(f.mark('o'), Some(marks::Mark::Checked));
}
