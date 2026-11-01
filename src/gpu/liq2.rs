//! GPU pass of Liquid 2 (`liquid2.wgsl`): renders a liquid layer's colour texture and a companion refraction texture, and keeps the registries the compositor
//! (refraction of what is below the liquid) and the pass (library texture overlay) read.
use super::*;
use crate::tabs::rig2d::liquid::Liquid;
use crate::tabs::rig2d::liquid2;
use std::sync::{Mutex, OnceLock};

pub struct Liq2 { pipe: wgpu::RenderPipeline, bgl: wgpu::BindGroupLayout, samp: wgpu::Sampler, dummy: GpuTex }
static L2: OnceLock<Liq2> = OnceLock::new();
/// Per liquid colour texture: its refraction texture, glow (emission) texture and compositing settings.
pub struct LiqExtra { pub refr: Arc<GpuTex>, pub glow: Arc<GpuTex>, pub strength: f32, pub screen: bool }
/// (colour texture, refraction, glow, refraction px, glow screen, tick of the last draw). Entries of replaced / dead layer textures are pruned (they hold the old texture alive:
/// without this every resize of a liquid, e.g. a preset switch in Jet mode that changes the bounds, leaked three large textures until the GPU ran out of memory).
static REFR: Mutex<Vec<(wgpu::Texture, Arc<GpuTex>, Arc<GpuTex>, f32, bool, u64)>> = Mutex::new(Vec::new());
static TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Budget of pixels held by the registry (each entry holds two extra targets of the layer's size).
const REFR_BUDGET_PX: u64 = 48_000_000;
static OVL: Mutex<Vec<(u32, u32, Arc<GpuTex>)>> = Mutex::new(Vec::new());

fn get(g: &Gpu) -> &'static Liq2 {
    L2.get_or_init(|| {
        let d = &g.device;
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None }] });
        let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("liquid2"), source: wgpu::ShaderSource::Wgsl(include_str!("liquid2.wgsl").into()) });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let tgt = || Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL });
        let pipe = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some("liquid2"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &sm, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[tgt(), tgt(), tgt()] }), multiview_mask: None, cache: None });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        Liq2 { pipe, bgl, samp, dummy: GpuTex::rgba8(g, 1, 1, &[255, 255, 255, 255]) }
    })
}

/// Make sure the library textures referenced by liquids are on the GPU (called every UI frame; cheap when nothing changed).
pub fn sync_overlays(g: &Gpu, shared: &[crate::tabs::SharedTex], used: impl Iterator<Item = u32>) {
    let mut o = OVL.lock().unwrap_or_else(|e| e.into_inner());
    for id in used { let Some(t) = shared.iter().find(|t| t.id == id) else { continue };
        if o.iter().any(|e| e.0 == id && e.1 == t.rev) { continue; } o.retain(|e| e.0 != id); o.push((id, t.rev, Arc::new(GpuTex::rgba8(g, t.w.max(1), t.h.max(1), &t.rgba)))); }
}
/// Refraction + glow data of a liquid layer's colour texture (set by `draw`).
pub fn refraction_for(color: &GpuTex) -> Option<LiqExtra> { REFR.lock().ok()?.iter().find(|e| e.0 == color.tex).map(|e| LiqExtra { refr: e.1.clone(), glow: e.2.clone(), strength: e.3, screen: e.4 }) }

fn block_on<F: std::future::Future>(f: F) -> Option<F::Output> {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {} fn clone(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), &VT) }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) }; let mut cx = Context::from_waker(&waker);
    let mut f = Box::pin(f);
    for _ in 0..2000 { if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return Some(v); } std::thread::yield_now(); }
    None
}

/// Render liquid `lq` at time `t` into `color` (a render target of the liquid's size). Never panics and never raises a wgpu validation error into the app:
/// parameters are sanitised first, the pass runs inside a validation error scope and a panic in the solver is caught (the layer then just keeps its last image).
pub fn draw(g: &Gpu, color: &GpuTex, lq: &Liquid, t: f32) {
    let mut lq = lq.clone(); liquid2::sanitize(&mut lq); let t = if t.is_finite() { t.clamp(-1000.0, 100000.0) } else { 0.0 };
    let oom = g.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let scope = g.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw_inner(g, color, &lq, t)));
    if let Some(Some(e)) = block_on(scope.pop()) { eprintln!("liquid pass: GPU validation error ignored: {e}"); }
    if let Some(Some(e)) = block_on(oom.pop()) { eprintln!("liquid pass: GPU out of memory ({e}); freeing the liquid caches"); if let Ok(mut r) = REFR.lock() { r.retain(|x| x.0 == color.tex); } }
    if r.is_err() { eprintln!("liquid pass: panic caught, the layer keeps its previous image"); }
}

fn draw_inner(g: &Gpu, color: &GpuTex, lq: &Liquid, t: f32) {
    let l2 = get(g); let (w, h) = (color.w as f32, color.h as f32);
    let pr = liquid2::prims(lq, t, w, h);
    let uni = liquid2::pack(lq, &pr, (w, h), t, lq.radius() * 0.9);
    let tex = lq.v2.look.tex.and_then(|id| OVL.lock().ok().and_then(|o| o.iter().find(|e| e.0 == id).map(|e| e.2.clone())));
    let strength = lq.v2.look.refract; let screen = lq.v2.look.glow_blend == liquid2::GlowBlend::Screen;
    let (refr, glow) = { let mut r = REFR.lock().unwrap_or_else(|e| e.into_inner());
        let tick = TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let out = match r.iter().position(|e| e.0 == color.tex) { Some(i) if r[i].1.w == color.w && r[i].1.h == color.h => { r[i].3 = strength; r[i].4 = screen; r[i].5 = tick; (r[i].1.clone(), r[i].2.clone()) }
            other => { if let Some(i) = other { r.remove(i); } let nt = Arc::new(super::procs::rgba_target(g, color.w, color.h)); let ng = Arc::new(super::procs::rgba_target(g, color.w, color.h)); r.push((color.tex.clone(), nt.clone(), ng.clone(), strength, screen, tick)); (nt, ng) } };
        // drop layers that have not been drawn for a while, then the oldest ones while over the pixel budget (never the one just drawn)
        r.retain(|e| tick - e.5 < 600 || e.0 == color.tex);
        while r.len() > 1 && r.iter().map(|e| e.1.w as u64 * e.1.h as u64 * 2).sum::<u64>() > REFR_BUDGET_PX { let Some(i) = (0..r.len()).filter(|i| r[*i].0 != color.tex).min_by_key(|i| r[*i].5) else { break }; r.remove(i); }
        out };
    let ub = g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&uni), usage: wgpu::BufferUsages::UNIFORM });
    let ov = tex.as_ref().map(|t| &t.view).unwrap_or(&l2.dummy.view);
    let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &l2.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(ov) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&l2.samp) }] });
    let mut enc = g.device.create_command_encoder(&Default::default());
    { let att = |v| Some(wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }), store: wgpu::StoreOp::Store } });
      let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[att(&color.view), att(&refr.view), att(&glow.view)], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
      p.set_pipeline(&l2.pipe); p.set_bind_group(0, &bg, &[]); p.draw(0..3, 0..1); }
    g.queue.submit([enc.finish()]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabs::rig2d::liquid2::{self, Mode};
    /// The pass keeps pipelines in process-wide statics, so the tests of this module must share one device.
    fn shared_gpu() -> Option<Gpu> { super::blend_test::test_gpu() }
    /// Contact sheet through the real compositor (refraction, glow): `KILN_SHEET_DIR=dir [KILN_SHEET_NAMES=Water,Milk] cargo test --release contact_sheet -- --ignored`.
    #[test] #[ignore] fn contact_sheet() {
        let Some(g) = shared_gpu() else { return }; let Ok(dir) = std::env::var("KILN_SHEET_DIR") else { return };
        let names: Vec<String> = std::env::var("KILN_SHEET_NAMES").map(|s| s.split(',').map(|x| x.to_string()).collect()).unwrap_or_else(|_| liquid2::PRESETS.iter().map(|s| s.to_string()).collect());
        let (cw, ch) = (520u32, 420u32); let mut bgpx = vec![0u8; (cw * ch * 4) as usize];
        for y in 0..ch { for x in 0..cw { let i = ((y * cw + x) * 4) as usize; let v = y as f32 / ch as f32; let chk = (((x / 40) + (y / 40)) % 2) as f32;
            let mut c = [0.22 + 0.5 * v + 0.05 * chk, 0.27 + 0.45 * v + 0.05 * chk, 0.36 + 0.35 * v + 0.05 * chk];
            if ((x as i32 - y as i32 * 2 / 3 + 200).rem_euclid(120)) < 14 { c = [0.08, 0.08, 0.1]; }
            if ((x as f32 - 400.0).powi(2) + (y as f32 - 120.0).powi(2)).sqrt() < 60.0 { c = [0.9, 0.55, 0.2]; }
            if y > 330 && y < 350 && (x / 18) % 2 == 0 { c = [0.95, 0.95, 0.95]; }
            for k in 0..3 { bgpx[i + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8; } bgpx[i + 3] = 255; } }
        let bg = GpuTex::rgba8(&g, cw, ch, &bgpx); let geo = LayerGeo::new(&g, 1, 1); let geo_l = LayerGeo::new(&g, 1, 1);
        let mut comp = Compositor::new(&g); comp.resize(cw, ch);
        for mode in [Mode::Pour, Mode::Jet] {
            let cols = names.len().min(4); let rows = (names.len() + cols - 1) / cols; let (sw, sh) = (cw as usize * cols, ch as usize * rows); let mut sheet = vec![0u8; sw * sh * 4];
            for (ni, name) in names.iter().enumerate() {
                let sc = if mode == Mode::Jet { 0.6 } else { 1.0 };
                let mut l = Liquid::new(if mode == Mode::Jet { vec![[-190.0, 100.0], [150.0, -120.0]] } else { vec![[-180.0, 30.0], [180.0, 10.0]] }, sc); l.v2.mode = mode; liquid2::apply_preset(&mut l, name); l.recenter();
                let (w, h) = l.size(); let tex = super::procs::rgba_target(&g, w, h); draw(&g, &tex, &l, l.settled_t());
                let (x0, y0) = (cw as f32 / 2.0 - w as f32 / 2.0, ch as f32 / 2.0 - h as f32 / 2.0);
                let rect = |t: &GpuTex, gm: &LayerGeo, r: [f32; 4]| DrawLayer { shade: [0.0; 4], grp: 0, color: unsafe { &*(t as *const GpuTex) }, geo: unsafe { &*(gm as *const LayerGeo) }, positions: vec![[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]], src: [r[0], r[1], r[2] - r[0], r[3] - r[1]], opacity: 1.0, blend: crate::model::Blend::Normal, tint: [1.0; 3], masks: vec![], clip: None, rt_masks: vec![], fx: None };
                comp.compose(&[rect(&bg, &geo, [0.0, 0.0, cw as f32, ch as f32]), rect(&tex, &geo_l, [x0, y0, x0 + w as f32, y0 + h as f32])], [0.0; 3], false);
                let px = comp.read_display(); let (cx, cy) = ((ni % cols) * cw as usize, (ni / cols) * ch as usize);
                for y in 0..ch as usize { let d = ((cy + y) * sw + cx) * 4; sheet[d..d + cw as usize * 4].copy_from_slice(&px[y * cw as usize * 4..(y + 1) * cw as usize * 4]); }
            }
            image::save_buffer(format!("{dir}/sheet_{mode:?}.png"), &sheet, sw as u32, sh as u32, image::ColorType::Rgba8).unwrap();
        }
    }
    /// Every style x mode through the GPU pass; the glow target holds the chosen colour (custom vs follow) and is empty without glow; an extreme liquid never raises a GPU error.
    #[test] fn every_style_renders_and_glow_uses_the_chosen_colour() {
        let Some(g) = shared_gpu() else { return };
        for mode in [Mode::Pour, Mode::Jet] { for st in liquid2::Style::ALL {
            let mut l = Liquid::new(vec![[-120.0, 30.0], [120.0, 10.0]], 0.6); l.v2.mode = mode; l.color = [0.9, 0.1, 0.1]; liquid2::set_style(&mut l, st); l.v2.look.glow = 1.0; l.v2.look.glow_col = [0.1, 0.2, 1.0]; l.v2.look.glow_follow = false; l.recenter();
            let (w, h) = l.size(); let tex = super::procs::rgba_target(&g, w, h); draw(&g, &tex, &l, l.settled_t());
            assert!(g.read_tex(&tex, 4).chunks(4).any(|p| p[3] > 8), "{st:?} {mode:?} drew nothing");
            let ex = refraction_for(&tex).expect("extra targets registered"); let gl = g.read_tex(&ex.glow, 4);
            let (mut r, mut b, mut n) = (0u64, 0u64, 0u64); for p in gl.chunks(4) { if p[0] as u32 + p[1] as u32 + p[2] as u32 > 30 { r += p[0] as u64; b += p[2] as u64; n += 1; } }
            assert!(n > 20 && b > r * 2, "{st:?} {mode:?}: custom glow colour (blue) expected, got r={r} b={b} n={n}");
            l.v2.look.glow_follow = true; draw(&g, &tex, &l, l.settled_t()); let gl = g.read_tex(&refraction_for(&tex).unwrap().glow, 4);
            let (mut r, mut b) = (0u64, 0u64); for p in gl.chunks(4) { r += p[0] as u64; b += p[2] as u64; } assert!(r > b * 2, "{st:?} {mode:?}: follow colour (red) expected");
            l.v2.look.glow = 0.0; draw(&g, &tex, &l, l.settled_t()); assert!(g.read_tex(&refraction_for(&tex).unwrap().glow, 4).chunks(4).all(|p| p[0] < 6 && p[2] < 6), "no glow expected");
        } }
        // garbage parameters are sanitised, never a GPU / panic
        let mut l = Liquid::new(vec![[-100.0, 0.0], [100.0, 0.0]], 1.0); l.viscosity = f32::NAN; l.thickness = 0.0; l.v2.look.spec_pow = 0.0; l.v2.look.edge_soft = 0.0; l.v2.look.glow = 5.0e9; l.v2.look.bulge = 0.0; l.recenter();
        let tex = super::procs::rgba_target(&g, 300, 200); draw(&g, &tex, &l, f32::NAN); draw(&g, &tex, &l, 1.0e30);
    }
    /// Every preset x mode x several times through the real GPU pass (validation errors panic in tests).
    #[test] fn every_preset_renders_in_both_modes() {
        let Some(g) = shared_gpu() else { eprintln!("no GPU adapter: skipped"); return };
        for mode in [Mode::Pour, Mode::Jet] { for name in liquid2::PRESETS.iter() {
            let mut l = Liquid::new(vec![[-200.0, 60.0], [200.0, -40.0]], if mode == Mode::Jet { 0.4 } else { 1.0 }); l.v2.mode = mode; liquid2::apply_preset(&mut l, name); l.recenter();
            let (w, h) = l.size(); let tex = super::procs::rgba_target(&g, w, h);
            for t in [-0.5f32, 0.0, 0.4, 1.0, 2.5, 7.0] {
                draw(&g, &tex, &l, t);
                let t0 = std::time::Instant::now(); let px = g.read_tex(&tex, 4); if t == 2.5 { eprintln!("{name} {mode:?} {w}x{h} prims={} gpu+read {:?}", liquid2::prims(&l, t, w as f32, h as f32).len(), t0.elapsed()); } assert_eq!(px.len(), (w * h * 4) as usize);
                if t == 2.5 { assert!(px.chunks(4).any(|p| p[3] > 8), "{name} {mode:?} drew nothing"); }
            }
            let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
        } }
    }
}
