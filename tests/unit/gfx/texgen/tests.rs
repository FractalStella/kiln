use super::{
    AnimDraw, Family, Lab, LabTex,
    anim::{self, Graph, QuickOpts},
    defs,
    ui::Vals,
};
use crate::gpu::Gpu;
use eframe::wgpu;

fn gpu() -> Gpu {
    let instance = crate::test_support::gpu::instance();
    let adapter =
        pollster(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("adapter");
    let mut limits = wgpu::Limits::default();
    limits.max_texture_dimension_2d = adapter.limits().max_texture_dimension_2d;
    let (device, queue) =
        pollster(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() })).expect("device");
    Gpu { device, queue }
}
fn pollster<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VT)
    }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) };
    let mut cx = Context::from_waker(&waker);
    let mut f = Box::pin(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}
fn render(lab: &Lab, fam: Family, i: usize, n: u32, vals: Option<&Vals>) -> Vec<u8> {
    let d = if fam == Family::Gen { &defs::GENS[i] } else { &defs::PATTERNS[i] };
    let v = vals.cloned().unwrap_or_else(|| Vals::new(d.params, d.colors));
    let t = LabTex::new(&lab.gpu, n, n);
    lab.render_gen(fam, i as u32, 1, &v.p, &v.c, &t);
    t.read(&lab.gpu)
}
fn diff(a: &[u8], ia: usize, b: &[u8], ib: usize) -> f32 {
    (0..3).map(|k| (a[ia * 4 + k] as f32 - b[ib * 4 + k] as f32).abs()).sum::<f32>() / 3.0
}
fn seam(px: &[u8], n: usize) -> (f32, f32) {
    let (mut e, mut m) = (0.0, 0.0);
    for y in 0..n {
        e += diff(px, y * n + n - 1, px, y * n);
        for x in 0..n - 1 {
            m += diff(px, y * n + x, px, y * n + x + 1);
        }
    }
    for x in 0..n {
        e += diff(px, (n - 1) * n + x, px, x);
        for y in 0..n - 1 {
            m += diff(px, y * n + x, px, (y + 1) * n + x);
        }
    }
    (e / (2 * n) as f32, m / (2 * n * (n - 1)) as f32)
}
fn sheet(name: &str, tiles: &[Vec<u8>], n: usize) {
    let Ok(dir) = crate::dev_env("KILN_SHEET_DIR") else { return };
    let cols = 8;
    let rows = tiles.len().div_ceil(cols);
    let mut img = vec![30u8; cols * n * rows * n * 4];
    let w = cols * n;
    for (t, px) in tiles.iter().enumerate() {
        let (cx, cy) = (t % cols, t / cols);
        for y in 0..n {
            for x in 0..n {
                let s = (y * n + x) * 4;
                let d = ((cy * n + y) * w + cx * n + x) * 4;
                let a = px[s + 3] as f32 / 255.0;
                let chk = if ((x / 8) + (y / 8)) % 2 == 0 { 44.0 } else { 58.0 };
                for k in 0..3 {
                    img[d + k] = (px[s + k] as f32 * a + chk * (1.0 - a)) as u8;
                }
                img[d + 3] = 255;
            }
        }
    }
    image::save_buffer(format!("{dir}/{name}.png"), &img, w as u32, (rows * n) as u32, image::ColorType::Rgba8).unwrap();
}

#[test]
fn every_generator_and_pattern_renders() {
    let lab = Lab::new_uncached(&gpu());
    let g: Vec<Vec<u8>> = (0..defs::GENS.len()).map(|i| render(&lab, Family::Gen, i, 128, None)).collect();
    for (i, px) in g.iter().enumerate() {
        let first = &px[0..4];
        assert!(px.chunks(4).any(|c| c != first), "generator {} is flat", defs::GENS[i].id);
    }
    sheet("generators", &g, 128);
    let p: Vec<Vec<u8>> = (0..defs::PATTERNS.len()).map(|i| render(&lab, Family::Pat, i, 128, None)).collect();
    for (i, px) in p.iter().enumerate() {
        let first = &px[0..4];
        assert!(px.chunks(4).any(|c| c != first), "pattern {} is flat", defs::PATTERNS[i].id);
    }
    sheet("patterns", &p, 128);
}
#[test]
fn rendering_is_deterministic() {
    let lab = Lab::new_uncached(&gpu());
    for i in [0usize, 9, 13, 18] {
        assert_eq!(render(&lab, Family::Gen, i, 64, None), render(&lab, Family::Gen, i, 64, None), "gen {i}");
    }
}
#[test]
fn noise_and_patterns_tile_seamlessly() {
    let lab = Lab::new_uncached(&gpu());
    for id in [
        "n_clouds", "n_marble", "n_lava", "n_camo", "n_plasma", "n_wood", "n_dirt", "f_bark", "concrete", "dirt", "caustic", "cobble",
        "n_cells", "n_rock",
    ] {
        let i = defs::GENS.iter().position(|d| d.id == id).unwrap();
        let px = render(&lab, Family::Gen, i, 256, None);
        let (e, m) = seam(&px, 256);
        println!("gen {id}: edge {e:.2} vs inner {m:.2}");
        assert!(e < m * 2.5 + 1.0, "{id} has a visible seam: {e} vs {m}");
    }
    for id in ["stripes", "chevron", "waves", "hex", "scales", "polka", "truchet", "dither", "herringbone", "plaid"] {
        let i = defs::PATTERNS.iter().position(|d| d.id == id).unwrap();
        let px = render(&lab, Family::Pat, i, 256, None);
        let (e, m) = seam(&px, 256);
        println!("pattern {id}: edge {e:.2} vs inner {m:.2}");
        assert!(e < m * 3.0 + 1.5, "{id} has a visible seam: {e} vs {m}");
    }
}
#[test]
fn seamless_filter_removes_seams() {
    let lab = Lab::new_uncached(&gpu());
    let g = &lab.gpu;
    let n = 128u32;
    let mut src = vec![255u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let i = ((y * n + x) * 4) as usize;
            let v = ((x * 2 + y) % 256) as u8;
            src[i] = v;
            src[i + 1] = 255 - v;
            src[i + 2] = (x * 2) as u8;
        }
    }
    let s = LabTex::from_rgba(g, n, n, &src);
    let d = LabTex::new(g, n, n);
    lab.filter(defs::F_SEAMLESS, &[0.5], &[], &[], 0, &s, &d);
    let out = d.read(g);
    let before = seam(&src, n as usize);
    let after = seam(&out, n as usize);
    println!("seamless filter: edge {:.1} -> {:.1} (inner {:.1})", before.0, after.0, after.1);
    assert!(after.0 < before.0 * 0.5);
}
#[test]
fn filters_do_something() {
    let lab = Lab::new_uncached(&gpu());
    let g = &lab.gpu;
    let px = render(&lab, Family::Gen, 0, 64, None);
    let s = LabTex::from_rgba(g, 64, 64, &px);
    for f in defs::FILTERS {
        let vals = Vals::new(f.params, f.colors);
        let dn = if f.kind == defs::F_MIRROR { 128 } else { 64 };
        let d = LabTex::new(g, dn, dn);
        let pal: Vec<[u8; 3]> = defs::PALETTES[0].1.iter().map(|h| defs::hex_rgb(h)).collect();
        lab.filter(f.kind, &vals.p, &vals.c, &pal, 1, &s, &d);
        let out = d.read(g);
        assert_eq!(out.len(), (dn * dn * 4) as usize);
        assert!(out.chunks(4).any(|c| c[3] > 0), "{} produced transparent output", f.id);
    }
}
#[test]
fn animation_graphs_compile_and_scroll_matches_cpu() {
    let lab = Lab::new_uncached(&gpu());
    let g = &lab.gpu;
    let n = 64u32;
    for (k, _, _) in anim::EFFECTS.iter().skip(1) {
        let gr = anim::build_quick(&QuickOpts { kind: (*k).into(), ..Default::default() }).unwrap();
        let s = LabTex::new(g, n, n);
        let d = LabTex::new(g, n, n);
        lab.draw_anim(
            &s,
            &d.view,
            &AnimDraw { rect: [0.0, 0.0, n as f32, n as f32], reps: 2.0, t: 0.7, layout: 0, rot: 0.0, raw: false, load: false },
            Some(&gr),
        );
        lab.sync();
    }
    let mut src = vec![255u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let i = ((y * n + x) * 4) as usize;
            src[i] = (x * 4) as u8;
            src[i + 1] = (y * 4) as u8;
            src[i + 2] = 40;
        }
    }
    let s = LabTex::from_rgba(g, n, n, &src);
    let d = LabTex::new(g, n, n);
    let gr = anim::build_quick(&QuickOpts { kind: "scroll".into(), dir_x: 1, dir_y: 0, ..Default::default() }).unwrap();
    let t = 0.8f32;
    let o = gr.eval(t);
    assert!((o.off_x + 0.25 * t).abs() < 1e-5);
    lab.draw_anim(
        &s,
        &d.view,
        &AnimDraw { rect: [0.0, 0.0, n as f32, n as f32], reps: 1.0, t, layout: 0, rot: 0.0, raw: true, load: false },
        Some(&gr),
    );
    let out = d.read(g);
    let shift = (o.off_x * n as f32).round() as i32;
    let mut bad = 0;
    for y in 0..n as i32 {
        for x in 0..n as i32 {
            let sx = (x + shift).rem_euclid(n as i32);
            let a = ((y * n as i32 + x) * 4) as usize;
            let b = ((y * n as i32 + sx) * 4) as usize;
            if (out[a] as i32 - src[b] as i32).abs() > 2 || (out[a + 1] as i32 - src[b + 1] as i32).abs() > 2 {
                bad += 1;
            }
        }
    }
    assert!(bad < 8, "GPU scroll disagrees with CPU graph evaluation in {bad} px");
}
#[test]
fn flipbook_bake_layout() {
    let lab = Lab::new_uncached(&gpu());
    let g = &lab.gpu;
    let s = LabTex::from_rgba(g, 32, 32, &vec![200u8; 32 * 32 * 4]);
    let gr = anim::Graph::preset("pulse");
    let sheet = lab.bake_flipbook(&s, &gr, 4, 2, 16, 2.0);
    assert_eq!((sheet.w, sheet.h), (64, 32));
    let px = sheet.read(g);
    let c: Vec<u8> = (0..8).map(|i| px[(((i / 4) * 16 + 8) * 64 + (i % 4) * 16 + 8) * 4]).collect();
    assert!(c.iter().any(|v| *v != c[0]), "frames identical: {c:?}");
    let _: Graph = gr;
}

/// Which filter the Windows shader compiler cannot take: each case of the switch compiled alone.
#[test]
fn beta32_probe_filters_one_by_one() {
    let g = gpu();
    let src = include_str!("../../../../src/gfx/texgen/filt.wgsl");
    let (head, rest) = src.split_once("    switch k {\n").unwrap();
    let (cases, tail) = rest.split_once("        default: {}\n").unwrap();
    let mut parts: Vec<String> = vec![];
    for l in cases.lines() {
        if l.starts_with("        case ") {
            parts.push(String::new());
        }
        let p = parts.last_mut().unwrap();
        p.push_str(l);
        p.push('\n');
    }
    let by_name = src.replace("o[k] = v;", "if (k == 0) { o.x = v; } else if (k == 1) { o.y = v; } else { o.z = v; }");
    assert_ne!(by_name, src);
    let mut all = vec![("whole".to_string(), src.to_string()), ("whole, hsb by name".to_string(), by_name)];
    for p in &parts {
        let name = p.trim().chars().take(14).collect::<String>();
        all.push((name, format!("{head}    switch k {{\n{p}        default: {{}}\n{tail}")));
    }
    for (name, code) in all {
        let from = std::time::Instant::now();
        let scope = g.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let inner = g.device.push_error_scope(wgpu::ErrorFilter::Internal);
        let sm = g.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(code.into()) });
        let _pipe = g.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let internal = pollster(inner.pop());
        let validation = pollster(scope.pop());
        eprintln!("PROBE {name}: {:?} {internal:?} {validation:?}", from.elapsed());
    }
    panic!("probe done");
}
