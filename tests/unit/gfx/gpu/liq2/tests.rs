use super::*;
use crate::gfx::rig2d::liquid2::{self, Mode};
fn shared_gpu() -> Option<Gpu> {
    super::blend_test::test_gpu()
}
#[test]
#[ignore = "needs KILN_SHEET_DIR and KILN_SHEET_NAMES"]
fn contact_sheet() {
    let Some(g) = shared_gpu() else { return };
    let Ok(dir) = crate::dev_env("KILN_SHEET_DIR") else { return };
    let names: Vec<String> = crate::dev_env("KILN_SHEET_NAMES")
        .map(|s| s.split(',').map(|x| x.to_string()).collect())
        .unwrap_or_else(|_| liquid2::PRESETS.iter().map(|s| s.to_string()).collect());
    let (cw, ch) = (520u32, 420u32);
    let mut bgpx = vec![0u8; (cw * ch * 4) as usize];
    for y in 0..ch {
        for x in 0..cw {
            let i = ((y * cw + x) * 4) as usize;
            let v = y as f32 / ch as f32;
            let chk = (((x / 40) + (y / 40)) % 2) as f32;
            let mut c = [0.22 + 0.5 * v + 0.05 * chk, 0.27 + 0.45 * v + 0.05 * chk, 0.36 + 0.35 * v + 0.05 * chk];
            if ((x as i32 - y as i32 * 2 / 3 + 200).rem_euclid(120)) < 14 {
                c = [0.08, 0.08, 0.1];
            }
            if ((x as f32 - 400.0).powi(2) + (y as f32 - 120.0).powi(2)).sqrt() < 60.0 {
                c = [0.9, 0.55, 0.2];
            }
            if y > 330 && y < 350 && (x / 18) % 2 == 0 {
                c = [0.95, 0.95, 0.95];
            }
            for k in 0..3 {
                bgpx[i + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8;
            }
            bgpx[i + 3] = 255;
        }
    }
    let bg = GpuTex::rgba8(&g, cw, ch, &bgpx);
    let geo = LayerGeo::new(&g, 1, 1);
    let geo_l = LayerGeo::new(&g, 1, 1);
    let mut comp = Compositor::new(&g);
    comp.resize(cw, ch);
    for mode in [Mode::Pour, Mode::Jet] {
        let cols = names.len().min(4);
        let rows = (names.len() + cols - 1) / cols;
        let (sw, sh) = (cw as usize * cols, ch as usize * rows);
        let mut sheet = vec![0u8; sw * sh * 4];
        for (ni, name) in names.iter().enumerate() {
            let sc = if mode == Mode::Jet { 0.6 } else { 1.0 };
            let mut l = Liquid::new(
                if mode == Mode::Jet { vec![[-190.0, 100.0], [150.0, -120.0]] } else { vec![[-180.0, 30.0], [180.0, 10.0]] },
                sc,
            );
            l.v2.mode = mode;
            liquid2::apply_preset(&mut l, name);
            l.recenter();
            let (w, h) = l.size();
            let tex = super::procs::rgba_target(&g, w, h);
            draw(&g, &tex, &l, l.settled_t());
            let (x0, y0) = (cw as f32 / 2.0 - w as f32 / 2.0, ch as f32 / 2.0 - h as f32 / 2.0);
            let rect = |t: &GpuTex, gm: &LayerGeo, r: [f32; 4]| DrawLayer {
                smooth: false,
                correct: None,
                shade: [0.0; 4],
                grp: 0,
                color: unsafe { &*(t as *const GpuTex) },
                geo: unsafe { &*(gm as *const LayerGeo) },
                positions: vec![[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]],
                src: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
                opacity: 1.0,
                blend: crate::gfx::rig2d::model::Blend::Normal,
                tint: [1.0; 3],
                tint_as_colour: false,
                masks: vec![],
                clip: None,
                rt_masks: vec![],
                fx: None,
            };
            comp.compose(
                &[rect(&bg, &geo, [0.0, 0.0, cw as f32, ch as f32]), rect(&tex, &geo_l, [x0, y0, x0 + w as f32, y0 + h as f32])],
                [0.0; 3],
                false,
            );
            let px = comp.read_display();
            let (cx, cy) = ((ni % cols) * cw as usize, (ni / cols) * ch as usize);
            for y in 0..ch as usize {
                let d = ((cy + y) * sw + cx) * 4;
                sheet[d..d + cw as usize * 4].copy_from_slice(&px[y * cw as usize * 4..(y + 1) * cw as usize * 4]);
            }
        }
        image::save_buffer(format!("{dir}/sheet_{mode:?}.png"), &sheet, sw as u32, sh as u32, image::ColorType::Rgba8).unwrap();
    }
}
#[test]
fn every_style_renders_and_glow_uses_the_chosen_colour() {
    let Some(g) = shared_gpu() else { return };
    for mode in [Mode::Pour, Mode::Jet] {
        for st in liquid2::Style::ALL {
            let mut l = Liquid::new(vec![[-120.0, 30.0], [120.0, 10.0]], 0.6);
            l.v2.mode = mode;
            l.color = [0.9, 0.1, 0.1];
            liquid2::set_style(&mut l, st);
            l.v2.look.glow = 1.0;
            l.v2.look.glow_col = [0.1, 0.2, 1.0];
            l.v2.look.glow_follow = false;
            l.recenter();
            let (w, h) = l.size();
            let tex = super::procs::rgba_target(&g, w, h);
            draw(&g, &tex, &l, l.settled_t());
            assert!(g.read_tex(&tex, 4).chunks(4).any(|p| p[3] > 8), "{st:?} {mode:?} drew nothing");
            let ex = refraction_for(&tex).expect("extra targets registered");
            let gl = g.read_tex(&ex.glow, 4);
            let (mut r, mut b, mut n) = (0u64, 0u64, 0u64);
            for p in gl.chunks(4) {
                if p[0] as u32 + p[1] as u32 + p[2] as u32 > 30 {
                    r += p[0] as u64;
                    b += p[2] as u64;
                    n += 1;
                }
            }
            assert!(n > 20 && b > r * 2, "{st:?} {mode:?}: custom glow color (blue) expected, got r={r} b={b} n={n}");
            l.v2.look.glow_follow = true;
            draw(&g, &tex, &l, l.settled_t());
            let gl = g.read_tex(&refraction_for(&tex).unwrap().glow, 4);
            let (mut r, mut b) = (0u64, 0u64);
            for p in gl.chunks(4) {
                r += p[0] as u64;
                b += p[2] as u64;
            }
            assert!(r > b * 2, "{st:?} {mode:?}: follow color (red) expected");
            l.v2.look.glow = 0.0;
            draw(&g, &tex, &l, l.settled_t());
            assert!(g.read_tex(&refraction_for(&tex).unwrap().glow, 4).chunks(4).all(|p| p[0] < 6 && p[2] < 6), "no glow expected");
        }
    }
    let mut l = Liquid::new(vec![[-100.0, 0.0], [100.0, 0.0]], 1.0);
    l.viscosity = f32::NAN;
    l.thickness = 0.0;
    l.v2.look.spec_pow = 0.0;
    l.v2.look.edge_soft = 0.0;
    l.v2.look.glow = 5.0e9;
    l.v2.look.bulge = 0.0;
    l.recenter();
    let tex = super::procs::rgba_target(&g, 300, 200);
    draw(&g, &tex, &l, f32::NAN);
    draw(&g, &tex, &l, 1.0e30);
}
#[test]
fn every_preset_renders_in_both_modes() {
    let Some(g) = shared_gpu() else {
        eprintln!("no GPU adapter: skipped");
        return;
    };
    for mode in [Mode::Pour, Mode::Jet] {
        for name in liquid2::PRESETS.iter() {
            let mut l = Liquid::new(vec![[-200.0, 60.0], [200.0, -40.0]], if mode == Mode::Jet { 0.4 } else { 1.0 });
            l.v2.mode = mode;
            liquid2::apply_preset(&mut l, name);
            l.recenter();
            let (w, h) = l.size();
            let tex = super::procs::rgba_target(&g, w, h);
            for t in [-0.5f32, 0.0, 0.4, 1.0, 2.5, 7.0] {
                draw(&g, &tex, &l, t);
                let t0 = std::time::Instant::now();
                let px = g.read_tex(&tex, 4);
                if t == 2.5 {
                    eprintln!(
                        "{name} {mode:?} {w}x{h} prims={} gpu+read {:?}",
                        liquid2::prims(&l, t, w as f32, h as f32).len(),
                        t0.elapsed()
                    );
                }
                assert_eq!(px.len(), (w * h * 4) as usize);
                if t == 2.5 {
                    assert!(px.chunks(4).any(|p| p[3] > 8), "{name} {mode:?} drew nothing");
                }
            }
            let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
        }
    }
}
