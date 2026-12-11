use super::*;

#[test]
fn every_ready_made_brush_draws_a_preview_and_sits_in_a_group() {
    for p in soft::PRESETS.iter() {
        assert!(soft::GROUPS.contains(&p.group), "{} has an unknown group", p.name);
        let b = preview_pixels(&p.brush, [255, 255, 255]);
        assert!(b.px.chunks(4).any(|c| c[3] > 0), "{} drew nothing", p.name);
    }
}

#[test]
fn saved_brushes_read_back() {
    let list = vec![Mine { name: "inker".into(), brush: Soft { size: 7.0, roundness: 0.3, angle: 20.0, ..Soft::default() } }];
    let back: Vec<Mine> = serde_json::from_slice(&serde_json::to_vec(&list).unwrap()).unwrap();
    assert_eq!(back, list);
}

/// Writes brush_strokes.png into KILN_SHOTS: hard round strokes at 2, 4, 8, 32 and 130 px, then every ready-made
/// brush, white on clear, to look at the edges (QA-0008).
#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn brush_strokes_png() {
    let Ok(dir) = std::env::var("KILN_SHOTS") else { return };
    let (w, h) = (900i32, 860i32);
    let mut b = PixBuf::new(w, h, vec![0; (w * h * 4) as usize]);
    b.begin();
    let line = |b: &mut PixBuf, brush: Soft, y: f32| {
        let brush = Soft { steady: 0.0, pressure_size: false, ..brush };
        let mut s = soft::Stroke::new((40.0, y), [255, 255, 255], false, false);
        s.dab(b, &brush, (40.0, y), 1.0, None);
        for k in 1..=80 {
            let x = 40.0 + k as f32 * 10.0;
            s.move_to(b, &brush, (x, y + (x / 60.0).sin() * 12.0), 1.0, None);
        }
    };
    let mut y = 20.0;
    for size in [2.0f32, 4.0, 8.0, 32.0, 130.0] {
        // Each stroke waves 12 px up and down, so it needs half its size plus that above and below.
        y += size / 2.0 + 14.0;
        line(&mut b, Soft { size, hardness: 0.85, ..Soft::default() }, y);
        y += size / 2.0 + 14.0;
    }
    for p in soft::PRESETS.iter() {
        line(&mut b, Soft { size: p.brush.size.min(30.0), ..p.brush }, y);
        y += 32.0;
    }
    let png = crate::imgfmt::png(w as u32, h as u32, &b.px, image::ExtendedColorType::Rgba8).unwrap();
    std::fs::write(std::path::Path::new(&dir).join("brush_strokes.png"), png).unwrap();
}
