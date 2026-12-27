use super::*;

/// A version 2 .gbr as the GIMP brush file description lays it out.
pub fn gbr(name: &str, w: u32, h: u32, depth: u32, px: &[u8]) -> Vec<u8> {
    let head = 28 + name.len() as u32 + 1;
    let mut b = Vec::new();
    for v in [head, 2, w, h, depth] {
        b.extend(v.to_be_bytes());
    }
    b.extend(b"GIMP");
    b.extend(25u32.to_be_bytes());
    b.extend(name.as_bytes());
    b.push(0);
    b.extend(px);
    b
}

#[test]
fn a_grey_gbr_paints_where_it_is_dark() {
    let g = parse_gbr(&gbr("Dot", 2, 1, 1, &[0, 255])).unwrap();
    assert_eq!((g.name.as_str(), g.spacing, g.mask.w, g.mask.h), ("Dot", 25, 2, 1));
    assert_eq!(g.mask.a, vec![255, 0]);
}

#[test]
fn a_colour_gbr_paints_where_it_has_alpha() {
    let g = parse_gbr(&gbr("Col", 2, 1, 4, &[9, 9, 9, 200, 9, 9, 9, 0])).unwrap();
    assert_eq!(g.mask.a, vec![200, 0]);
}

#[test]
fn a_cut_short_or_foreign_file_is_not_a_gbr() {
    let mut b = gbr("Dot", 2, 2, 1, &[0, 0, 0, 0]);
    b.truncate(b.len() - 1);
    assert!(parse_gbr(&b).is_none());
    assert!(parse_gbr(b"not a brush at all, just text").is_none());
    assert!(parse_gbr(&[]).is_none());
}

#[test]
fn a_huge_claimed_size_is_refused_without_allocating() {
    let mut b = gbr("Big", 2, 2, 1, &[0; 4]);
    b[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(parse_gbr(&b).is_none());
}

#[test]
fn a_gih_gives_every_frame_in_order() {
    let mut f = b"Rain\n3 ncells:3 dim:1\n".to_vec();
    for v in [0u8, 100, 200] {
        f.extend(gbr("f", 1, 1, 1, &[v]));
    }
    let (name, frames) = parse_gih(&f).unwrap();
    assert_eq!((name.as_str(), frames.len()), ("Rain", 3));
    assert_eq!(frames.iter().map(|g| g.mask.a[0]).collect::<Vec<_>>(), vec![255, 155, 55]);
}

#[test]
fn a_gih_that_promises_more_frames_than_it_holds_is_refused() {
    let mut f = b"Rain\n3 ncells:3\n".to_vec();
    f.extend(gbr("f", 1, 1, 1, &[0]));
    assert!(parse_gih(&f).is_none());
}

#[test]
fn text_becomes_a_tip_that_fits_the_limit() {
    let m = text_mask("Hi!").unwrap();
    assert!(m.w.max(m.h) <= TIP_MAX && m.a.iter().any(|v| *v > 200) && m.a.iter().any(|v| *v == 0));
    assert!(text_mask("   ").is_none());
}

#[test]
fn an_animation_keeps_its_frames_in_the_brush_and_in_its_file() {
    let frames: Vec<Mask> = (1..=3).map(|n| Mask { w: 2, h: 2, a: vec![n * 60; 4] }).collect();
    let mut b = Brush::default();
    use_as_tip(&mut b, &frames);
    assert_eq!(b.pics[0].frames.len(), 2);
    assert_eq!(b.vals.pick(key::TIP_ANIM), 1);
    let back = Brush::from_zip(&b.to_zip()).unwrap();
    assert_eq!(back.pics[0].frames, b.pics[0].frames);
    assert_eq!(super::super::tips::frames_of(&back.pics[0]).len(), 3);
}
