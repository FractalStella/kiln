use super::super::super::ops;
use super::*;
use crate::gfx::booklet::pages::Role;

/// A clear picture with a box of one colour from `at`, `size` large.
fn sprite(name: &str, [w, h]: [u32; 2], at: [u32; 2], size: [u32; 2], c: u8) -> Pic {
    let on = |x: u32, y: u32| (at[0]..at[0] + size[0]).contains(&x) && (at[1]..at[1] + size[1]).contains(&y);
    let rgba = (0..w * h).flat_map(|i| if on(i % w, i / w) { [c, c, c, 255] } else { [0; 4] }).collect();
    Pic { id: 1, name: name.into(), w, h, dpi: 72, role: Role::Page, places: None, rgba: Arc::new(rgba) }
}
fn at(p: &Pic, x: u32, y: u32) -> [u8; 4] {
    p.rgba[((y * p.w + x) * 4) as usize..][..4].try_into().unwrap()
}

#[test]
fn a_sheet_is_trimmed_and_says_where_each_sprite_is() {
    let (a, b) = (sprite("hero", [20, 20], [4, 6], [10, 12], 50), sprite("hero", [8, 8], [0, 0], [8, 8], 90));
    let how = Layout { pivot: Pivot::Feet, trim: true, space: 1, even: false };
    let out = sheet(&[&a, &b], &how).unwrap();
    let places = &out.places.as_ref().unwrap().0;
    assert_eq!(places.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["hero", "hero 2"]);
    assert_eq!((places[0].size, places[0].off, places[0].whole), ([10, 12], [4, 6], [20, 20]));
    assert_eq!(places[0].pivot, [5.0, 12.0], "its feet");
    for (p, c) in places.iter().zip([50, 90]) {
        for (x, y) in [(0, 0), (p.size[0] - 1, p.size[1] - 1)] {
            assert_eq!(at(&out, p.at[0] + x, p.at[1] + y), [c, c, c, 255]);
        }
        assert_eq!(at(&out, p.at[0] - 1, p.at[1])[3], 0, "free round it");
    }
    let twice: serde_json::Value = serde_json::from_str(&out.places.unwrap().json(2)).unwrap();
    assert_eq!((&twice["frames"][0]["w"], &twice["frames"][0]["pivot_y"]), (&20.into(), &24.0.into()));
    assert!(sheet(&[], &how).is_none());
}

#[test]
fn places_of_one_size_keep_the_feet_together() {
    let (a, b) = (sprite("a", [20, 20], [4, 6], [10, 12], 50), sprite("b", [20, 20], [8, 2], [4, 16], 90));
    let out = sheet(&[&a, &b], &Layout { pivot: Pivot::Feet, trim: true, space: 0, even: true }).unwrap();
    assert_eq!((out.w, out.h), (20, 16));
    let places = &out.places.as_ref().unwrap().0;
    assert_eq!((places[0].at, places[1].at, places[0].size), ([0, 0], [10, 0], [10, 16]));
    assert_eq!((at(&out, 0, 15)[0], at(&out, 13, 15)[0], at(&out, 12, 15)[3]), (50, 90, 0));
}

#[test]
fn a_sheet_is_cut_into_the_pieces_that_have_something() {
    let one = sprite("s", [32, 16], [20, 2], [4, 4], 70);
    let pieces = slice(&one, [16, 16]);
    assert_eq!((pieces.len(), pieces[0].name.as_str(), pieces[0].w), (1, "s 1", 16));
    assert_eq!(at(&pieces[0], 4, 2), [70, 70, 70, 255]);
    assert!(slice(&one, [64, 64]).is_empty());
}

#[test]
fn a_sprite_is_turned_round_and_a_relief_has_normals() {
    let one = sprite("s", [9, 3], [0, 0], [2, 3], 200);
    let mut back = one.img();
    ops::flip_h(&mut back);
    assert_eq!((back.d[8 * 4], back.d[3]), (200, 0));
    let n = normals(&one, 0.5);
    assert_eq!((n.d.len(), n.d[3], n.d[8 * 4 + 3]), (one.rgba.len(), 255, 0));
}

#[test]
fn a_tileset_has_the_size_of_its_middle() {
    let (m, e) = (sprite("m", [16, 16], [0, 0], [16, 16], 9), sprite("e", [32, 32], [0, 4], [32, 28], 5));
    let out = tileset(&m, &e, None);
    assert_eq!((out.w, out.h), (128, 96));
}
