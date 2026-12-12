use super::*;

#[test]
fn every_built_in_brush_draws_a_preview_and_sits_in_a_group() {
    for b in kiln::builtins() {
        assert!(kiln::GROUPS.contains(&b.group.as_str()), "{} has an unknown group", b.name);
        let px = preview_pixels(b, [255, 255, 255]);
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
    assert_eq!((read.vals.num("size"), read.vals.num("roundness"), read.vals.num("angle")), (7.0, 30.0, 20.0));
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
        brush.vals.set("stabilize", 0.0);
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
        p.vals.set("size", p.vals.num("size").min(30.0));
        line(&mut b, &p, y);
        y += 32.0;
    }
    let png = crate::imgfmt::png(w as u32, h as u32, &b.px, image::ExtendedColorType::Rgba8).unwrap();
    std::fs::write(std::path::Path::new(&dir).join("brush_strokes.png"), png).unwrap();
}
