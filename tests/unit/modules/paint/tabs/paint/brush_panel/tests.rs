use super::*;
use crate::gfx::brush::settings::key;

#[test]
fn every_built_in_brush_draws_a_preview_and_sits_in_a_group() {
    for b in kiln::builtins() {
        assert!(kiln::GROUPS.contains(&b.group.as_str()), "{} has an unknown group", b.name);
        let px = preview_pixels(b, [255, 255, 255], [PREVIEW_W, PREVIEW_H], PREVIEW_SIZE_MAX);
        assert!(px.px.chunks(4).any(|c| c[3] > 0), "{} drew nothing", b.name);
    }
}

#[test]
fn an_old_saved_brush_becomes_the_same_library_brush() {
    let old =
        kiln::OldSaved { name: "inker".into(), brush: kiln::Soft { size: 7.0, roundness: 0.3, angle: 20.0, ..kiln::Soft::default() } };
    let back: Vec<kiln::OldSaved> = serde_json::from_slice(&serde_json::to_vec(&vec![old.clone()]).unwrap()).unwrap();
    assert_eq!(back, vec![old.clone()]);
    let b = old.brush.brush(&old.name);
    let read = Brush::from_zip(&b.to_zip()).unwrap();
    assert_eq!(read, b);
    assert_eq!((read.vals.num(key::SIZE), read.vals.num(key::ROUNDNESS), read.vals.num(key::ANGLE)), (7.0, 30.0, 20.0));
}

/// Writes brush_strokes.png into KILN_SHOTS: hard round strokes at 2, 4, 8, 32 and 130 px, then every built-in
/// brush, white on clear, to look at the edges (QA-0008).
#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn brush_strokes_png() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    let (w, h) = (900i32, 1460i32);
    let mut b = PixBuf::new(w, h, vec![0; (w * h * 4) as usize]);
    b.begin();
    let line = |b: &mut PixBuf, brush: &Brush, y: f32| {
        let mut brush = brush.clone();
        brush.vals.set(key::STABILIZE, 0.0);
        let mut s = soft::Stroke::new(&brush, (40.0, y), [255, 255, 255], [255, 255, 255], false, false, &soft::Group::new());
        s.dab(b, (40.0, y), 1.0, None);
        for k in 1..=80 {
            let x = 40.0 + k as f32 * 10.0;
            s.move_to(b, (x, y + (x / 60.0).sin() * 12.0), 1.0, None, false);
        }
        s.finish(b, None);
    };
    let mut y = 20.0;
    for size in [2.0f32, 4.0, 8.0, 32.0, 130.0] {
        // Each stroke waves 12 px up and down, so it needs half its size plus that above and below.
        y += size / 2.0 + 14.0;
        line(&mut b, &kiln::Soft { size, hardness: 0.85, pressure_size: false, ..kiln::Soft::default() }.brush("round"), y);
        y += size / 2.0 + 14.0;
    }
    for p in kiln::builtins() {
        let mut p = p.clone();
        p.vals.set(key::SIZE, p.vals.num(key::SIZE).min(30.0));
        line(&mut b, &p, y);
        y += 32.0;
    }
    let png = crate::imgfmt::png(w as u32, h as u32, &b.px, image::ExtendedColorType::Rgba8).unwrap();
    std::fs::write(std::path::Path::new(&dir).join("brush_strokes.png"), png).unwrap();
}

#[test]
fn tilt_samples_follow_the_pen() {
    use crate::gfx::brush::settings::TILT;
    let samples: Vec<_> = kiln::builtins().iter().filter(|b| b.group == "Tilt").collect();
    assert_eq!(samples.len(), 3);
    for b in samples {
        assert!(
            [key::SIZE_DYN, key::ANGLE_DYN, key::FLOW_DYN].iter().any(|&id| b.vals.dynm(id).src & TILT != 0),
            "{} ignores tilt",
            b.name
        );
    }
}

#[test]
fn leaning_the_pen_widens_the_tilt_pencil() {
    let pencil = kiln::builtins().iter().find(|b| b.name == "Tilt pencil").expect("Tilt pencil");
    let painted = |tilt: f32| {
        let mut b = PixBuf::new(120, 60, vec![0; 120 * 60 * 4]);
        b.begin();
        let mut s = soft::Stroke::new(pencil, (10.0, 30.0), [0, 0, 0], [0, 0, 0], false, false, &soft::Group::new());
        s.lean(crate::platform::tablet::Lean { tilt, az: 0.0 });
        s.dab(&mut b, (10.0, 30.0), 1.0, None);
        s.move_to(&mut b, (110.0, 30.0), 1.0, None, false);
        s.finish(&mut b, None);
        b.end();
        b.px.chunks(4).filter(|p| p[3] > 0).count()
    };
    assert!(painted(0.9) > painted(0.0) * 2, "a leaning pen should draw a much wider line");
}

#[test]
fn smudge_and_blur_previews_show_the_smear_over_stripes() {
    for name in ["Smudge", "Blur"] {
        let b = kiln::builtins().iter().find(|b| b.name == name).unwrap();
        let px = preview_pixels(b, [255, 255, 255], [PREVIEW_W, PREVIEW_H], PREVIEW_SIZE_MAX);
        let plain = |x: usize, y: usize| px.get(x as i32, y as i32);
        let stripes = (0..PREVIEW_H).map(|y| plain(2, y)).collect::<std::collections::HashSet<_>>();
        assert!(stripes.len() >= 2, "{name}: two stripe colours at the edge");
        assert!((0..PREVIEW_W).any(|x| (0..PREVIEW_H).any(|y| !stripes.contains(&plain(x, y)))), "{name}: the stroke changed the stripes");
    }
}

#[test]
fn brush_samples_are_capped_keeping_the_recently_shown() {
    let ctx = egui::Context::default();
    let tex = |n: usize| ctx.load_texture(format!("t{n}"), egui::ColorImage::filled([1, 1], egui::Color32::WHITE), Default::default());
    let mut p = Previews::default();
    p.put("first".into(), tex(0));
    for n in 1..PREVIEWS_KEPT * 2 {
        p.put(format!("k{n}"), tex(n));
        // Shown every frame: it stays.
        assert!(p.get("first").is_some());
    }
    assert!(p.len() <= PREVIEWS_KEPT);
    assert!(p.get("k1").is_none(), "an old sample not shown since is let go");
}

/// Dither, Clone stamp and Healing brush are brushes: what they lay down is their brush's own setting, so a saved copy
/// of one does the same (card 225, audit item 1).
#[test]
fn the_pixel_pipeline_brushes_paint_their_way_and_so_do_their_copies() {
    for (id, paints) in [(kiln::DITHER, soft::Paints::Dither), (kiln::CLONE, soft::Paints::Clone), (kiln::HEAL, soft::Paints::Heal)] {
        let b = kiln::builtins().iter().find(|b| b.uuid == id).unwrap_or_else(|| panic!("{id} is not a built-in brush"));
        assert_eq!(soft::Paints::of(b), paints);
        let copy = Brush { uuid: "my-copy".into(), name: "My copy".into(), ..b.clone() };
        assert_eq!(soft::Paints::of(&copy), paints, "a saved copy of {} paints the same way", b.name);
    }
    assert_eq!(soft::Paints::of(&kiln::default_brush()), soft::Paints::Colour);
}
