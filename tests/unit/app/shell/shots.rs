use super::*;
use eframe::{App, wgpu};
#[test]
#[ignore = "screenshots: run by hand and look at the pictures"]
fn ui_shots() {
    let Ok(dir) = crate::dev_env("KILN_SHOTS") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let (w, h): (u32, u32) = (
        crate::dev_env("KILN_SHOT_W").ok().and_then(|v| v.parse().ok()).unwrap_or(1600),
        crate::dev_env("KILN_SHOT_H").ok().and_then(|v| v.parse().ok()).unwrap_or(900),
    );
    let (_, rs) = crate::test_support::gpu::headless();
    let device = rs.device.clone();
    let queue = rs.queue.clone();
    let format = rs.target_format;
    let ctx = egui::Context::default();
    let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
    cc.wgpu_render_state = Some(rs.clone());
    let mut app = Shell::new(&cc, None, None, None, None, None);
    let mut frame = eframe::Frame::_new_kittest();
    let render = |a: &mut dyn App, name: &str, frame: &mut eframe::Frame| {
        let mut out = None;
        for f in 0..8 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))),
                time: Some(f as f64 * 0.033),
                ..Default::default()
            };
            out = Some(ctx.run_ui(input, |ui| a.ui(ui, frame)));
            if f < 7 {
                let o = out.as_mut().unwrap();
                {
                    let mut r = rs.renderer.write();
                    for (tid, ds) in &o.textures_delta.set {
                        for d in ds.iter() {
                            r.update_texture(&device, &queue, *tid, d);
                        }
                    }
                }
                o.textures_delta.clear();
            }
        }
        let mut o = out.unwrap();
        {
            let mut r = rs.renderer.write();
            for (tid, ds) in &o.textures_delta.set {
                for d in ds.iter() {
                    r.update_texture(&device, &queue, *tid, d);
                }
            }
        }
        o.textures_delta.clear();
        let prims = ctx.tessellate(o.shapes, 1.0);
        let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut r = rs.renderer.write();
            r.update_buffers(&device, &queue, &mut enc, &prims, &sd);
            let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            r.render(&mut pass.forget_lifetime(), &prims, &sd);
        }
        let stride = (w * 4 + 255) & !255;
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (stride * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let data = slice.get_mapped_range().unwrap();
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let row = &data[(y * stride) as usize..(y * stride + w * 4) as usize];
            for c in row.chunks(4) {
                px.extend_from_slice(&[c[2], c[1], c[0], 255]);
            }
        }
        image::save_buffer(format!("{dir}/{name}.png"), &px, w, h, image::ExtendedColorType::Rgba8).unwrap();
    };
    if let Ok(folder) = crate::dev_env("KILN_SHOT_PROJECT") {
        let folder = std::path::PathBuf::from(folder);
        let f = app.ws.adopt(&folder).unwrap();
        app.ws.current = Some(f);
        crate::team::forget();
        app.switch_to(None);
        for _ in 0..6 {
            render(&mut app, "project_home", &mut frame);
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        for t in crate::dev_env("KILN_SHOT_TABS").unwrap_or_default().split(',').filter(|t| !t.is_empty()) {
            if let Some(m) = suite::module(t) {
                app.switch_to(Some(m));
                for _ in 0..3 {
                    render(&mut app, t, &mut frame);
                    std::thread::sleep(std::time::Duration::from_millis(400));
                }
            }
        }
        return;
    }
    if crate::dev_env("KILN_SHOT_WALL").is_ok() {
        app.prefs.wall =
            crate::dev_env("KILN_SHOT_WALL").unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(String::from).collect();
        for kv in crate::dev_env("KILN_SHOT_RECENT").unwrap_or_default().split(',').filter(|x| x.contains(':')) {
            let (m, f) = kv.split_once(':').unwrap_or_default();
            app.prefs.recent_by.entry(m.to_string()).or_default().push(f.to_string());
        }
        for t in crate::dev_env("KILN_SHOT_OPEN").unwrap_or_default().split(',') {
            if let Some(m) = suite::module(t) {
                app.open.push(m);
            }
        }
        app.switch_to(None);
        render(&mut app, "wall", &mut frame);
        return;
    }
    let only = crate::dev_env("KILN_SHOT_TABS").ok();
    let sample = crate::dev_env("KILN_SHOT_SAMPLE").is_ok();
    for i in 0..app.tabs.len() {
        let id = app.tabs[i].id();
        if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) {
            continue;
        }
        if let Some(m) = suite::MODULES.iter().find(|m| m.tabs.contains(&id)) {
            app.switch_to(Some(m));
        }
        app.cur = i;
        if sample {
            let g = app.gpu.clone();
            let mut cx = TabCtx { gpu: &g, rs: &rs, shared: &mut app.shared, dt: 0.016 };
            let t = &mut app.tabs[i];
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.example(&mut cx)));
        }
        render(&mut app, id, &mut frame);
    }
}
