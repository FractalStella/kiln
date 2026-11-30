use super::tests::test_gpu;
use super::timetests::*;
use super::*;

fn one(tpl: &str, params: &[(&str, f32)]) -> FxStack {
    let mut st = FxStack::new(tpl);
    st.add(tpl);
    for (k, v) in params {
        st.items[0].params.insert((*k).into(), *v);
    }
    st
}

#[test]
fn time_varying_templates_survive_large_times() {
    let Some(g) = test_gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut r = render::FxRenderer::new(&g);
    let (w, h) = (192u32, 108u32);
    let input = crate::gpu::GpuTex::rgba8(&g, w, h, &test_scene(w, h));
    let base = read_fx(&g, &r.render(&FxStack::new("n"), &input, 0.0));
    let ids = [
        "god_rays",
        "sun_beams",
        "sparkles",
        "aurora",
        "rain",
        "snow",
        "petals",
        "dust",
        "fog",
        "haze",
        "wave_warp",
        "uv_scroll",
        "grain",
        "crt",
        "glitch",
        "vhs",
        "tint_emit",
        "lens_flare",
        "bloom",
    ];
    for id in ids {
        let mut st = one(id, &[]);
        match id {
            "tint_emit" => {
                st.items[0].params.insert("pulse".into(), 1.0);
            }
            "haze" => {
                st.items[0].params.insert("mode".into(), 1.0);
            }
            "crt" => {
                st.items[0].params.insert("roll".into(), 10.0);
            }
            "bloom" | "outer_glow" => {
                st.items[0].params.insert("pulse".into(), 0.9);
                st.items[0].params.insert("pulse_speed".into(), 1.0);
            }
            _ => {}
        }
        let mut diffs = vec![];
        for t0 in [0.1f32, 100.1, 10000.1] {
            let a = read_fx(&g, &r.render(&st, &input, t0));
            let b = read_fx(&g, &r.render(&st, &input, t0 + 0.13));
            assert!(a.iter().all(|v| v.is_finite()), "{id} finite at {t0}");
            let effect = mad(&a, &base);
            let d = mad(&a, &b);
            eprintln!("{id:12} t {t0:8}: effect {effect:.4} frame diff {d:.5}");
            diffs.push((effect, d));
        }
        for (i, (e, d)) in diffs.iter().enumerate() {
            if !matches!(id, "bloom" | "outer_glow" | "uv_scroll" | "wave_warp") {
                assert!(*e > 0.0005, "{id} degenerate (no effect) at time index {i}: {e}");
            }
            assert!(*d > 1e-4, "{id} frozen at time index {i}: {d}");
            if !matches!(id, "tint_emit" | "glitch") {
                assert!(*d > diffs[0].1 * 0.3, "{id} animation collapsed at later time {i}: {d} vs {}", diffs[0].1);
            }
        }
    }
}

#[test]
fn big_particles_are_not_cut_off() {
    let Some(g) = test_gpu() else { return };
    let mut r = render::FxRenderer::new(&g);
    let (w, h) = (384u32, 216u32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for p in px.chunks_mut(4) {
        p[3] = 255;
    }
    let input = crate::gpu::GpuTex::rgba8(&g, w, h, &px);
    let (wu, hu) = (w as usize, h as usize);
    for (id, max) in [("snow", 0.08f32), ("petals", 0.12), ("dust", 0.05), ("sparkles", 0.08)] {
        let mut prev = f32::MAX;
        for size in [max * 0.5, max] {
            let mut st = one(id, &[("size", size), ("density", 1.0), ("flutter", 0.0)]);
            let mut worst = 0.0f32;
            for t in [0.7f32, 3.3] {
                let o = read_fx(&g, &r.render(&st, &input, t));
                let v = |x: usize, y: usize| {
                    let i = (y * wu + x) * 4;
                    o[i].max(o[i + 1]).max(o[i + 2]).min(1.0)
                };
                for y in 0..hu {
                    for x in 1..wu {
                        worst = worst.max((v(x, y) - v(x - 1, y)).abs());
                    }
                }
                for x in 0..wu {
                    for y in 1..hu {
                        worst = worst.max((v(x, y) - v(x, y - 1)).abs());
                    }
                }
            }
            st.items[0].on = true;
            eprintln!("{id} size {size}: worst adjacent jump {worst:.3}");
            if size == max {
                assert!(worst <= prev + 0.02, "{id} size {size} has hard edges ({worst} vs {prev} at half size)");
            }
            prev = worst;
        }
    }
}
