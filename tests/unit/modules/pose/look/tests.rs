use super::*;
use crate::modules::pose::*;

fn woman() -> Prop {
    Prop { kind: 0, figure: 1, color: [214, 168, 130], ..Default::default() }
}

#[test]
fn face_sliders_move_the_head_and_nothing_below_it() {
    let mut p = woman();
    let h = body_of(&p).expect("the built-in figures load in tests");
    let plain = bulged(&p, h);
    p.look.face = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
    let shaped = bulged(&p, h);
    let moved: Vec<usize> = (0..plain.len()).filter(|i| plain[*i].distance(shaped[*i]) > 0.0005).collect();
    assert!(!moved.is_empty());
    assert!(moved.iter().all(|i| h.w[*i][0].0 == 4));
}

#[test]
fn every_creator_choice_makes_pieces_with_sound_indices() {
    let mut p = woman();
    let h = body_of(&p).expect("the built-in figures load in tests");
    p.look.mouth_on = true;
    p.look.eyes_on = true;
    p.look.nails = true;
    p.look.accessories = (1 << detail::ACCESSORIES.len()) - 1;
    p.look.lipstick = true;
    p.look.blush = true;
    p.look.eyeshadow = true;
    p.look.freckles = true;
    p.look.body_hair = 3;
    for i in 0..12u8 {
        p.look.hair_style = i;
        p.look.expression = i % 9;
        p.look.hands = [i % 8, (i + 3) % 8];
        p.look.outer = i % 4;
        p.look.socks = i % 3;
        p.look.gloves = i % 3;
        p.look.pattern = [i % 5, (i + 2) % 5];
        p.look.top = i % 6;
        p.look.bottom = i % 6;
        p.look.tattoo = i % 5;
        let rest = bulged(&p, h);
        for piece in pieces(&p, h, &rest) {
            assert!(piece.t.iter().flatten().all(|k| (*k as usize) < piece.v.len()), "{}", piece.name);
            assert_eq!(piece.v.len(), piece.w.len(), "{}", piece.name);
            assert_eq!(piece.v.len(), piece.n.len(), "{}", piece.name);
            assert_eq!(piece.t.len(), piece.src.len(), "{}", piece.name);
            assert!(piece.v.iter().all(|v| v.is_finite()), "{}", piece.name);
        }
    }
}

#[test]
fn finger_hands_replace_the_block_hand_and_curl() {
    let mut p = woman();
    let h = body_of(&p).expect("the built-in figures load in tests");
    p.look.hands = [2, 0];
    assert!((0..h.t.len()).any(|k| detail::replaces(&p.look, h, k)));
    let reach = |pose: u8| {
        let hand = detail::finger_hand(h, detail::HAND_L, pose, [200, 150, 120], None, None);
        let wrist = h.inv_bind[detail::HAND_L].inverse().w_axis.truncate();
        hand[0].v.iter().map(|v| v.distance(wrist)).fold(0.0f32, f32::max)
    };
    assert!(reach(3) < reach(2) * 0.85, "a fist is shorter than a flat hand");
}

#[test]
fn a_pattern_keeps_every_triangle_in_one_of_two_colours() {
    let mut p = woman();
    let h = body_of(&p).expect("the built-in figures load in tests");
    p.look.top = 3;
    let rest = bulged(&p, h);
    let count = |p: &Prop| pieces(p, h, &rest).iter().filter(|c| c.name.starts_with("top")).map(|c| c.t.len()).sum::<usize>();
    let plain = count(&p);
    p.look.pattern = [2, 0];
    assert_eq!(count(&p), plain * 16);
    assert!(pieces(&p, h, &rest).iter().any(|c| c.name == "top_pattern"));
}

#[test]
fn presets_and_seeded_bodies_are_repeatable() {
    let (mut a, mut b) = (woman(), woman());
    detail::random_body(&mut a, 12);
    detail::random_body(&mut b, 12);
    assert_eq!(a, b);
    detail::random_body(&mut b, 13);
    assert_ne!(a, b);
    detail::age(&mut a, 0);
    assert!(a.height < 1.3 && a.body.head > 1.2);
    for i in 0..detail::OUTFITS.len() {
        detail::outfit(&mut a.look, i);
        assert!(a.look.top > 0 && a.look.bottom > 0);
    }
}

#[test]
fn a_kept_character_has_a_file_and_a_picture_and_old_looks_still_load() {
    let dir = std::env::temp_dir().join(format!("kiln-characters-{}", std::process::id()));
    let mut p = woman();
    assert!(body_of(&p).is_some(), "the built-in figures load in tests");
    detail::outfit(&mut p.look, 2);
    let file = library::keep(&dir, "Test / one", &p).unwrap();
    assert!(file.exists() && file.with_extension("png").exists());
    assert_eq!(library::list(&dir), vec![file.clone()]);
    let picture = image::open(file.with_extension("png")).unwrap().to_rgba8();
    assert!(picture.pixels().any(|c| c.0 != [34, 30, 28, 255]));
    let old: Look = serde_json::from_str("{\"hair_style\":2,\"top\":1}").unwrap();
    assert_eq!((old.hair_style, old.top, old.accessories), (2, 1, 0));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
#[ignore]
fn picture_sheet_of_the_creator() {
    let Ok(out) = std::env::var("KILN_SHOT_DIR") else { return };
    let (w, h) = (360u32, 600u32);
    let mut sheet = image::RgbaImage::new(w * 6, h * 2);
    for i in 0..12u8 {
        let mut p = woman();
        detail::outfit(&mut p.look, (i % 7) as usize);
        p.look.hair_style = i % 12;
        p.look.eyes_on = true;
        p.look.mouth_on = true;
        p.look.expression = i % 9;
        p.look.hands = [1 + i % 7, 1 + (i + 2) % 7];
        p.look.pattern = [i % 5, 0];
        p.look.lipstick = i % 2 == 0;
        let human = body_of(&p).unwrap();
        let (body, body_n) = skin(&p, human);
        let rest = bulged(&p, human);
        let (_, mats) = human_mats(&p, human);
        let mut tris: Vec<([Vec3; 3], Vec3, [f32; 3])> = vec![];
        for (k, t) in human.t.iter().enumerate() {
            if detail::replaces(&p.look, human, k) {
                continue;
            }
            tris.push((t.map(|v| body[v as usize]), body_n[t[0] as usize], rgbf(p.color)));
        }
        for piece in pieces(&p, human, &rest) {
            let (v, n) = piece.posed(&mats);
            for t in &piece.t {
                tris.push((t.map(|i| v[i as usize]), n[t[0] as usize], piece.color));
            }
        }
        let shot = library::raster(&tris, w, h);
        image::imageops::overlay(&mut sheet, &shot, ((i % 6) as u32 * w) as i64, ((i / 6) as u32 * h) as i64);
    }
    sheet.save(std::path::Path::new(&out).join("creator.png")).unwrap();
    let mut close = image::RgbaImage::new(500 * 4, 500);
    for (k, (hair, face)) in [(2u8, 0u8), (7, 1), (11, 4), (9, 7)].into_iter().enumerate() {
        let mut p = woman();
        p.look.hair_style = hair;
        p.look.expression = face;
        p.look.eyes_on = true;
        p.look.mouth_on = true;
        p.look.accessories = if k == 1 { 1 } else { 0 };
        let human = body_of(&p).unwrap();
        let (body, body_n) = skin(&p, human);
        let rest = bulged(&p, human);
        let (_, mats) = human_mats(&p, human);
        let low = rest.iter().map(|v| v.y).fold(f32::MIN, f32::max) - 0.36;
        let mut tris: Vec<([Vec3; 3], Vec3, [f32; 3])> = vec![];
        for t in &human.t {
            if t.iter().all(|v| body[*v as usize].y > low) {
                tris.push((t.map(|v| body[v as usize]), body_n[t[0] as usize], rgbf(p.color)));
            }
        }
        for piece in pieces(&p, human, &rest) {
            let (v, n) = piece.posed(&mats);
            for t in &piece.t {
                if t.iter().all(|i| v[*i as usize].y > low) {
                    tris.push((t.map(|i| v[i as usize]), n[t[0] as usize], piece.color));
                }
            }
        }
        image::imageops::overlay(&mut close, &library::raster(&tris, 500, 500), k as i64 * 500, 0);
    }
    close.save(std::path::Path::new(&out).join("faces.png")).unwrap();
}
