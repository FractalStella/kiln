use super::*;
#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn generate_settings_can_be_undone() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut p = PatternsTab::new(&gpu, &rs);
    p.mode = Mode::Generate;
    p.gen_remember();
    let first = p.gen_look();
    p.g.sel = 3;
    p.g.tiles = 4;
    p.gen_remember();
    let second = p.gen_look();
    assert_ne!(first, second);
    assert!(p.undo_step(false));
    assert_eq!((p.gen_look(), p.g.tiles), (first, 2));
    assert!(p.undo_step(true));
    assert_eq!(p.gen_look(), second);
}
#[test]
fn output_matches_canvas_and_tiles() {
    let mut d = Design::new();
    let n = 12u32;
    d.n = n;
    d.img = (0..n * n).flat_map(|i| [(i % 251) as u8, (i / 7) as u8, (i * 13 % 256) as u8, 255]).collect();
    for layout in 0..D_LAYOUTS.len() as u32 {
        for vary in 0..VARY.len() as u32 {
            for bake in [1u32, 3, 5] {
                d.layout = layout;
                d.vary = vary;
                d.bake = bake;
                let (sz, out) = d.bake_image();
                let s = sz as i32;
                assert_eq!(d.bake_k() % d.period(), 0, "layout {layout} vary {vary}");
                for y in 0..s {
                    for x in 0..s {
                        let (cx, cy) = d.cell_of(x, y);
                        let a = ((cy * n as i32 + cx) * 4) as usize;
                        let o = ((y * s + x) * 4) as usize;
                        assert_eq!(&out[o..o + 4], &d.img[a..a + 4], "layout {layout} vary {vary} bake {bake} at {x},{y}");
                        assert_eq!(d.cell_of(x + s, y), (cx, cy));
                        assert_eq!(d.cell_of(x, y - s), (cx, cy));
                    }
                }
            }
        }
    }
}
#[test]
fn hd_shapes_and_patterns() {
    let (cs, cols) = (72usize, 8usize);
    let rows = (hd::HD.len() + hd::PATS.len() + cols - 1) / cols;
    let mut sheet = vec![30u8; cs * cols * cs * rows * 4];
    for i in 0..hd::HD.len() {
        let r = hd::render(i, 64, 0.0, false, 2);
        let a: f32 = r.px.iter().map(|p| p.2).sum::<f32>() / (64.0 * 64.0);
        assert!(a > 0.04 && a < 0.97, "{} covers {a}", hd::HD[i].0);
        let (ox, oy) = ((i % cols) * cs + cs / 2, (i / cols) * cs + cs / 2);
        for &(dx, dy, cv) in &r.outline {
            let (x, y) = ((ox as i32 + dx) as usize, (oy as i32 + dy) as usize);
            let k = (y * cs * cols + x) * 4;
            for c in 0..3 {
                sheet[k + c] = (30.0 + (200.0 - 30.0) * cv) as u8;
            }
        }
        for &(dx, dy, cv, dt) in &r.px {
            let (x, y) = ((ox as i32 + dx) as usize, (oy as i32 + dy) as usize);
            let k = (y * cs * cols + x) * 4;
            let col = [255.0 - 200.0 * dt, 170.0 - 120.0 * dt, 60.0 + 100.0 * dt];
            for c in 0..3 {
                sheet[k + c] = (sheet[k + c] as f32 * (1.0 - cv) + col[c] * cv) as u8;
            }
        }
    }
    for j in 0..hd::PATS.len() {
        let i = hd::HD.len() + j;
        let (ox, oy) = ((i % cols) * cs, (i / cols) * cs);
        let n = 64;
        let k = hd::repeats(j, n, 16);
        let mut sum = 0.0;
        for y in 0..n {
            for x in 0..n {
                let pc = hd::pattern(j, x, y, n, k, 0.5);
                sum += pc;
                let kk = ((oy + 4 + y as usize) * cs * cols + ox + 4 + x as usize) * 4;
                for c in 0..3 {
                    sheet[kk + c] = (30.0 + 200.0 * pc) as u8;
                }
            }
        }
        let a = sum / (n * n) as f32;
        assert!(a > 0.03 && a < 0.97, "{} covers {a}", hd::PATS[j].0);
    }
    for p in sheet.chunks_exact_mut(4) {
        p[3] = 255;
    }
    if let Ok(f) = crate::dev_env("KILN_SHEET") {
        image::save_buffer(f, &sheet, (cs * cols) as u32, (cs * rows) as u32, image::ColorType::Rgba8).unwrap();
    }
}
#[test]
fn smooth_pencil_is_continuous() {
    let mut d = Design::new();
    d.n = 64;
    d.img = vec![0; 64 * 64 * 4];
    d.tool = Tool::Pencil;
    d.aa = true;
    d.round = true;
    d.size = 6;
    let c = [255, 255, 255, 255];
    let mut st = Stroke {
        x0: 2,
        y0: 2,
        last: (2, 2),
        rgba: c,
        base: d.img.clone(),
        shape: false,
        carry: None,
        sec: false,
        touched: vec![],
        cov: vec![],
        since: 0,
        drawn: None,
    };
    d.segment((2, 2), (60, 50), c, &mut st);
    for k in 0..=58 {
        let (x, y) = (2 + k, 2 + k * 48 / 58);
        let i = ((y * 64 + x) * 4) as usize;
        assert!(d.img[i + 3] > 200, "gap at {x},{y}");
    }
    assert_eq!(d.img[((40 * 64 + 5) * 4 + 3) as usize], 0);
}
