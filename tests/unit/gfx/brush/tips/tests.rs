use super::*;
use crate::gfx::brush::settings::key;

fn rgba_png(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let px: Vec<u8> = (0..w * h).flat_map(|i| f(i % w, i / w)).collect();
    crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap()
}

#[test]
fn a_big_mask_is_shrunk_to_the_limit_and_keeps_its_shape() {
    let m = Mask { w: 1000, h: 500, a: vec![200; 500_000] };
    let s = m.shrunk(250);
    assert_eq!((s.w, s.h), (250, 125));
    assert!(s.a.iter().all(|v| *v == 200));
}

#[test]
fn a_small_mask_is_left_alone() {
    let m = Mask { w: 8, h: 4, a: vec![9; 32] };
    assert_eq!(m.shrunk(256), m);
}

#[test]
fn an_opaque_picture_paints_where_it_is_dark() {
    let file = rgba_png(4, 4, |x, _| if x < 2 { [0, 0, 0, 255] } else { [255, 255, 255, 255] });
    let tip = Mask::from_png(&import_tip(&file).unwrap()).unwrap();
    assert!(tip.a[0] > 240 && tip.a[3] < 15);
}

#[test]
fn a_transparent_picture_paints_where_it_has_alpha() {
    let file = rgba_png(4, 4, |x, _| if x < 2 { [255, 255, 255, 255] } else { [255, 255, 255, 0] });
    let tip = Mask::from_png(&import_tip(&file).unwrap()).unwrap();
    assert!(tip.a[0] > 240 && tip.a[3] < 15);
}

#[test]
fn an_unreadable_file_is_refused() {
    assert!(import_tip(b"not a picture").is_none());
}

#[test]
fn a_large_import_is_stored_small() {
    let file = rgba_png(600, 300, |_, _| [0, 0, 0, 255]);
    let tip = Mask::from_png(&import_tip(&file).unwrap()).unwrap();
    assert_eq!((tip.w, tip.h), (256, 128));
}

#[test]
fn every_built_in_tip_and_grain_makes_a_mask_with_some_paint_and_some_gap() {
    for t in TIPS {
        let m = builtin_tip(t);
        assert!(m.a.iter().any(|&v| v > 200), "{t} has no paint");
        assert!(m.a.iter().any(|&v| v < 128), "{t} has no gap");
    }
    for g in GRAINS {
        let m = builtin_grain(g);
        assert!(m.a.iter().any(|&v| v > 150) && m.a.iter().any(|&v| v < 100), "{g} is flat");
    }
}

#[test]
fn the_textured_presets_use_tips_and_grains_that_exist() {
    for b in super::super::kiln::builtins() {
        if b.vals.on(key::GRAIN_ON) {
            assert!(GRAINS.contains(&b.pics[1].builtin.as_str()), "{}: {}", b.name, b.pics[1].builtin);
        }
        if b.vals.num(key::TIP_KIND) < 0.5 {
            assert!(TIPS.contains(&b.pics[0].builtin.as_str()), "{}: {}", b.name, b.pics[0].builtin);
        }
    }
}

#[test]
fn mips_halve_down_to_one_pixel_and_keep_the_average() {
    let m = Mask { w: 4, h: 2, a: vec![0, 255, 0, 255, 255, 0, 255, 0] };
    let mips = Mips::new(m.clone());
    assert_eq!(mips.full(), &m);
    // Read at its own size, the picture is read as it is; drawn at an eighth (a level sharper than
    // its size), it is its average.
    assert_eq!(mips.sample(0.125, 0.25, false, 2.0), m.sample(0.125, 0.25, false));
    assert!((mips.sample(0.5, 0.5, true, 8.0) - 0.5).abs() < 0.01);
}

#[test]
fn a_coloured_tip_import_keeps_colours_and_is_shrunk() {
    let px: Vec<u8> = (0..400 * 100).flat_map(|_| [200, 30, 60, 255]).collect();
    let file = crate::imgfmt::png(400, 100, &px, image::ExtendedColorType::Rgba8).expect("png");
    let out = import_tip_coloured(&file).expect("readable");
    let (w, h, back) = crate::imgfmt::decode_rgba(&out).expect("a png again");
    assert_eq!((w as usize, h as usize), (TIP_MAX, 64));
    assert_eq!(&back[..4], &[200, 30, 60, 255]);
}
