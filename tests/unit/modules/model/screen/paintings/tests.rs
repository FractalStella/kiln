use super::*;
use crate::gfx::gfx3d::render::material::AlphaMode;
use crate::modules::model::doc::work::Work;

/// A material on a sheet of 16 x 16.
fn scene() -> (Work, Id) {
    let mut doc = Doc::default();
    let m = doc.add_material("Wood");
    let material = doc.material_mut(m).unwrap();
    (material.colour, material.roughness, material.metal) = ([0.0, 1.0, 0.0], 0.6, 0.0);
    let sheet = doc.add_sheet(m, [16, 16]).unwrap();
    (Work::new(doc), sheet)
}
/// One stroke over a single pixel, as the screen does it.
fn stroke(work: &mut Work, all: &mut Paintings, id: Id, colour: Option<[u8; 4]>, map: Option<(Map, [u8; 4])>) {
    let p = all.get_mut(id).unwrap();
    p.live.begin();
    if let Some(c) = colour {
        p.live.put(5, 5, c);
    }
    if let Some((map, c)) = map {
        p.open(map).put(5, 5, c);
    }
    p.end_stroke();
    let at = p.at();
    work.change("Paint", |s| s.doc.sheet_mut(id).unwrap().painted = at);
    all.follow(work.doc());
}
fn pixel(all: &Paintings, picture: Option<u32>, x: usize, y: usize) -> [u8; 4] {
    let t = all.picture(picture.unwrap()).unwrap();
    let i = (y * t.w as usize + x) * 4;
    t.rgba[i..i + 4].try_into().unwrap()
}

/// Bumps that lean to the right everywhere.
fn leaning() -> Normals {
    Normals::new(Arc::new([218, 128, 218, 255].repeat(16 * 16)))
}

#[test]
fn baked_bumps_lie_under_the_painted_ones_and_undo_takes_them_back() {
    let (mut work, id) = scene();
    let mut all = Paintings::default();
    all.follow(work.doc());
    work.change("Bake", |s| s.doc.sheet_mut(id).unwrap().under = Some(leaning()));
    all.follow(work.doc());
    let bumps = all.pictures_of(id)[2];
    assert!(pixel(&all, bumps, 9, 9)[0] > 200);
    stroke(&mut work, &mut all, id, None, Some((Map::Bumps, [255; 4])));
    assert_ne!(pixel(&all, bumps, 6, 5), pixel(&all, bumps, 9, 9));
    assert!(work.step(false) && work.step(false));
    all.follow(work.doc());
    // The map that the stroke opened stays, but says nothing.
    assert!(pixel(&all, all.pictures_of(id)[2], 9, 9)[..2].iter().all(|v| v.abs_diff(128) <= 1));
}

#[test]
fn an_empty_sheet_looks_like_its_material_and_paint_goes_over_that() {
    let (mut work, id) = scene();
    let mut all = Paintings::default();
    all.follow(work.doc());
    assert_eq!(all.pictures_of(id).map(|p| p.is_some()), [true, false, false]);
    let colour = Some(id);
    assert_eq!(pixel(&all, colour, 5, 5), [0, 255, 0, 255]);
    assert_eq!(all.numbers_of(id), Some((0.6, 0.0)));
    stroke(&mut work, &mut all, id, Some([255, 0, 0, 128]), Some((Map::Metal, [255; 4])));
    let c = pixel(&all, colour, 5, 5);
    assert!(c[0].abs_diff(128) <= 1 && c[1].abs_diff(127) <= 1 && c[3] == 255, "{c:?}");
    let surface = all.pictures_of(id)[1];
    assert_eq!((pixel(&all, surface, 5, 5), pixel(&all, surface, 6, 5)), ([255, 153, 255, 255], [255, 153, 0, 255]));
    assert_eq!(all.numbers_of(id), Some((1.0, 1.0)));
    // Glass is as see-through as it is painted.
    work.change("Glass", |s| s.doc.materials[0].alpha = AlphaMode::Blend);
    all.follow(work.doc());
    assert_eq!(pixel(&all, colour, 5, 5), [255, 0, 0, 128]);
}

#[test]
fn one_undo_goes_through_strokes_and_the_scene() {
    let (mut work, id) = scene();
    let mut all = Paintings::default();
    all.follow(work.doc());
    let red = |all: &Paintings| pixel(all, Some(id), 5, 5)[0];
    stroke(&mut work, &mut all, id, Some([200, 0, 0, 255]), None);
    work.change("Rename", |s| s.doc.sheet_mut(id).unwrap().name = "Other".into());
    stroke(&mut work, &mut all, id, Some([100, 0, 0, 255]), Some((Map::Bumps, [255; 4])));
    assert!(all.pictures_of(id)[2].is_some());
    for want in [200, 200, 0] {
        assert!(work.step(false));
        all.follow(work.doc());
        assert_eq!(red(&all), want);
    }
    for want in [200, 200, 100] {
        assert!(work.step(true));
        all.follow(work.doc());
        assert_eq!(red(&all), want);
    }
}

#[test]
fn only_the_part_that_was_painted_is_sent_again() {
    let (mut work, id) = scene();
    let mut all = Paintings::default();
    all.follow(work.doc());
    let before = all.picture(id).unwrap().rev;
    all.follow(work.doc());
    assert_eq!(all.picture(id).unwrap().rev, before, "nothing changed");
    stroke(&mut work, &mut all, id, Some([200, 0, 0, 255]), None);
    assert_eq!(all.touched(id), Some(Touched { since: before, area: [5, 5, 1, 1] }));
}

#[test]
fn a_file_brings_the_paintings_back() {
    let (mut work, id) = scene();
    let mut all = Paintings::default();
    all.follow(work.doc());
    stroke(&mut work, &mut all, id, Some([200, 0, 0, 255]), Some((Map::Rough, [50, 50, 50, 255])));
    work.change("Bake", |s| s.doc.sheet_mut(id).unwrap().under = Some(leaning()));
    all.follow(work.doc());
    let mut out = Entries::new();
    work.doc().save(&mut out);
    let pictures = all.save(work.doc())();
    let names = |files: &[(String, Vec<u8>)]| files.iter().map(|f| f.0.clone()).collect::<Vec<_>>();
    assert_eq!(names(&all.save(work.doc())()), names(&pictures), "kept files are written again");
    let files: HashMap<String, Vec<u8>> = out.into_vec().into_iter().chain(pictures).collect();
    let from = Loaded(&files);
    let mut doc = Doc::load(&from).unwrap();
    let mut again = Paintings::load(&mut doc, &from);
    again.follow(&doc);
    assert_eq!(again.skins(&doc), all.skins(work.doc()));
}

#[test]
fn the_pictures_of_an_imported_file_go_out_as_they_came() {
    let (work, id) = scene();
    let px = |v: u8| Arc::new((0..16 * 16 * 4).map(|i| if i % 4 == 3 { 255 } else { v.wrapping_add(i as u8) }).collect::<Vec<u8>>());
    let surface: Vec<u8> = px(70).chunks(4).flat_map(|p| [255, p[1], p[2], 255]).collect();
    let skin = Skin { size: [16, 16], colour: px(3), surface: Some(Arc::new(surface)), roughness: 1.0, metal: 1.0, normal: None };
    let mut all = Paintings::default();
    all.add(id, &skin);
    all.follow(work.doc());
    let out = &all.skins(work.doc())[&id];
    assert_eq!((&out.colour, &out.surface, &out.normal), (&skin.colour, &skin.surface, &None));
}

#[test]
fn strokes_that_are_no_longer_kept_are_told_from_what_undo_can_still_do() {
    let (mut work, id) = scene();
    let mut all = Paintings::default();
    all.follow(work.doc());
    // A picture keeps a hundred steps.
    for k in 0..=100 {
        stroke(&mut work, &mut all, id, Some([k + 1, 0, 0, 255]), None);
    }
    assert_eq!(all.get(id).unwrap().oldest(), 1);
    let back = |work: &mut Work, all: &mut Paintings| {
        let was = work.doc().clone();
        assert!(work.step(false));
        all.follow(work.doc());
        (all.is_lost(&was, work.doc()), pixel(all, Some(id), 5, 5)[0])
    };
    for k in (1..=100).rev() {
        assert_eq!(back(&mut work, &mut all), (false, k));
    }
    assert_eq!(back(&mut work, &mut all), (true, 1));
}

#[test]
fn rough_and_metal_change_as_one() {
    let (mut work, id) = scene();
    let mut all = Paintings::default();
    all.follow(work.doc());
    stroke(&mut work, &mut all, id, None, Some((Map::Rough, [50, 50, 50, 255])));
    stroke(&mut work, &mut all, id, None, Some((Map::Metal, [255; 4])));
    let surface = all.pictures_of(id)[1].unwrap();
    let was = all.picture(surface).unwrap().rev;
    let p = all.get_mut(id).unwrap();
    p.live.begin();
    p.open(Map::Rough).put(2, 2, [90, 90, 90, 255]);
    p.open(Map::Metal).put(8, 8, [10, 10, 10, 255]);
    all.follow(work.doc());
    assert_eq!(all.touched(surface).unwrap().since, was);
    assert_eq!((pixel(&all, Some(surface), 2, 2)[1], pixel(&all, Some(surface), 8, 8)[2]), (90, 10));
}

#[test]
fn a_new_sheet_with_the_number_of_an_undone_one_begins_empty() {
    let mut doc = Doc::default();
    let m = doc.add_material("Wood");
    let mut work = Work::new(doc);
    let mut all = Paintings::default();
    let id = work.change("New sheet", |s| s.doc.add_sheet(m, [16, 16])).unwrap();
    all.follow(work.doc());
    stroke(&mut work, &mut all, id, Some([200, 0, 0, 255]), None);
    assert!(work.step(false) && work.step(false));
    assert_eq!(work.change("New sheet", |s| s.doc.add_sheet(m, [32, 32])), Some(id));
    all.begin(work.doc().sheet(id).unwrap());
    all.follow(work.doc());
    assert_eq!((all.get(id).unwrap().size(), all.get(id).unwrap().at()), ((32, 32), 0));
}

#[test]
fn one_map_shows_alone_as_greys() {
    let (mut work, id) = scene();
    let mut all = Paintings { shows: Shows::One(Map::Rough), ..Default::default() };
    all.follow(work.doc());
    let flat = Some(all.flat_of(id));
    assert_ne!(flat, Some(id));
    assert_eq!(pixel(&all, flat, 5, 5), [153, 153, 153, 255]);
    stroke(&mut work, &mut all, id, None, Some((Map::Rough, [255; 4])));
    assert_eq!((pixel(&all, flat, 5, 5), pixel(&all, flat, 6, 5)), ([255; 4], [153, 153, 153, 255]));
    // The next stroke only sends what it painted.
    stroke(&mut work, &mut all, id, None, Some((Map::Rough, [0, 0, 0, 255])));
    assert_eq!(pixel(&all, flat, 5, 5), [0, 0, 0, 255]);
    assert_eq!(all.touched(flat.unwrap()).unwrap().area, [5, 5, 1, 1]);
    all.shows = Shows::One(Map::Bumps);
    all.follow(work.doc());
    assert_eq!(pixel(&all, flat, 5, 5), [LEVEL, LEVEL, LEVEL, 255]);
    all.shows = Shows::Colour;
    all.follow(work.doc());
    assert_eq!((all.flat_of(id), all.picture(flat.unwrap()).is_some()), (id, false));
}
