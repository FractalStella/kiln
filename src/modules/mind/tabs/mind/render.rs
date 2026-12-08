use eframe::{egui, egui_wgpu, wgpu};

pub fn max_side(rs: &egui_wgpu::RenderState) -> u32 {
    rs.device.limits().max_texture_dimension_2d.min(8192)
}

pub fn rgba(
    ctx: &egui::Context,
    rs: &egui_wgpu::RenderState,
    shapes: Vec<egui::Shape>,
    w: u32,
    h: u32,
    transparent: bool,
) -> Option<Vec<u8>> {
    let (device, queue, format) = (&rs.device, &rs.queue, rs.target_format);
    let full = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32));
    let prims = ctx.tessellate(
        shapes
            .into_iter()
            .map(|shape| egui::epaint::ClippedShape { clip_rect: full, shape, transform_after_tessellation: Default::default() })
            .collect(),
        1.0,
    );
    let sd = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mind_export"),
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
        let _ = r.update_buffers(device, queue, &mut enc, &prims, &sd);
        let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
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
    let data = slice.get_mapped_range().ok()?;
    let bgr = matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for c in data[(y * stride) as usize..(y * stride + w * 4) as usize].chunks_exact(4) {
            let (r, g, b, a) = if bgr { (c[2], c[1], c[0], c[3]) } else { (c[0], c[1], c[2], c[3]) };
            if transparent && a > 0 && a < 255 {
                let k = 255.0 / a as f32;
                px.extend_from_slice(&[
                    (r as f32 * k).min(255.0) as u8,
                    (g as f32 * k).min(255.0) as u8,
                    (b as f32 * k).min(255.0) as u8,
                    a,
                ]);
            } else {
                px.extend_from_slice(&[r, g, b, if transparent { a } else { 255 }]);
            }
        }
    }
    Some(px)
}
