//! GPU pass of Liquid 2 (`liquid2.wgsl`): renders a liquid layer's colour texture and a companion refraction texture, and keeps the registries the compositor
//! (refraction of what is below the liquid) and the pass (library texture overlay) read.
use super::*;
use crate::tabs::rig2d::liquid::Liquid;
use crate::tabs::rig2d::liquid2;
use std::{collections::HashMap, sync::{Mutex, OnceLock}};

pub struct Liq2 { pipe: wgpu::RenderPipeline, bgl: wgpu::BindGroupLayout, samp: wgpu::Sampler, dummy: GpuTex }
static L2: OnceLock<Liq2> = OnceLock::new();
static REFR: Mutex<Vec<(wgpu::Texture, Arc<GpuTex>, f32)>> = Mutex::new(Vec::new());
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
            fragment: Some(wgpu::FragmentState { module: &sm, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[tgt(), tgt()] }), multiview_mask: None, cache: None });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        Liq2 { pipe, bgl, samp, dummy: GpuTex::rgba8(g, 1, 1, &[255, 255, 255, 255]) }
    })
}

/// Make sure the library textures referenced by liquids are on the GPU (called every UI frame; cheap when nothing changed).
pub fn sync_overlays(g: &Gpu, shared: &[crate::tabs::SharedTex], used: impl Iterator<Item = u32>) {
    let mut o = OVL.lock().unwrap();
    for id in used { let Some(t) = shared.iter().find(|t| t.id == id) else { continue };
        if o.iter().any(|e| e.0 == id && e.1 == t.rev) { continue; } o.retain(|e| e.0 != id); o.push((id, t.rev, Arc::new(GpuTex::rgba8(g, t.w.max(1), t.h.max(1), &t.rgba)))); }
}
/// Refraction data of a liquid layer's colour texture (set by `draw`): (nx, ny, thickness, coverage) texture and strength in px.
pub fn refraction_for(color: &GpuTex) -> Option<(Arc<GpuTex>, f32)> { REFR.lock().unwrap().iter().find(|e| e.0 == color.tex).map(|e| (e.1.clone(), e.2)) }

/// Render liquid `lq` at time `t` into `color` (a render target of the liquid's size).
pub fn draw(g: &Gpu, color: &GpuTex, lq: &Liquid, t: f32) {
    let l2 = get(g); let (w, h) = (color.w as f32, color.h as f32);
    let pr = liquid2::prims(lq, t, w, h);
    let uni = liquid2::pack(lq, &pr, (w, h), t, lq.radius() * 0.9);
    let tex = lq.v2.look.tex.and_then(|id| OVL.lock().unwrap().iter().find(|e| e.0 == id).map(|e| e.2.clone()));
    let strength = lq.v2.look.refract;
    let refr = { let mut r = REFR.lock().unwrap();
        match r.iter().position(|e| e.0 == color.tex) { Some(i) if r[i].1.w == color.w && r[i].1.h == color.h => { r[i].2 = strength; r[i].1.clone() }
            other => { if let Some(i) = other { r.remove(i); } let nt = Arc::new(super::procs::rgba_target(g, color.w, color.h)); r.push((color.tex.clone(), nt.clone(), strength)); if r.len() > 64 { r.remove(0); } nt } } };
    let ub = g.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&uni), usage: wgpu::BufferUsages::UNIFORM });
    let ov = tex.as_ref().map(|t| &t.view).unwrap_or(&l2.dummy.view);
    let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &l2.bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(ov) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&l2.samp) }] });
    let mut enc = g.device.create_command_encoder(&Default::default());
    { let att = |v| Some(wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }), store: wgpu::StoreOp::Store } });
      let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[att(&color.view), att(&refr.view)], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
      p.set_pipeline(&l2.pipe); p.set_bind_group(0, &bg, &[]); p.draw(0..3, 0..1); }
    g.queue.submit([enc.finish()]);
}
