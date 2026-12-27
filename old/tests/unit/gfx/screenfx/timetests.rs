use super::tests::test_gpu;
use super::*;
use eframe::wgpu;

fn f16_to_f32(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) as u32, ((h >> 10) & 31) as i32, (h & 1023) as u32);
    let v = if e == 0 {
        (m as f32) * 2f32.powi(-24)
    } else if e == 31 {
        if m == 0 { f32::INFINITY } else { f32::NAN }
    } else {
        (1.0 + m as f32 / 1024.0) * 2f32.powi(e - 15)
    };
    if s == 1 { -v } else { v }
}
pub fn read_fx(g: &crate::gpu::Gpu, tex: &wgpu::Texture) -> Vec<f32> {
    let (w, h) = (tex.width(), tex.height());
    let bpr = (w * 8 + 255) / 256 * 256;
    let buf = g.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (bpr * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = g.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    g.queue.submit([enc.finish()]);
    let slice = buf.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    let _ = g.device.poll(wgpu::PollType::wait_indefinitely());
    rx.recv().unwrap().unwrap();
    let data = slice.get_mapped_range().unwrap();
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        for x in 0..(w * 4) as usize {
            let o = y * bpr as usize + x * 2;
            out.push(f16_to_f32(u16::from_le_bytes([data[o], data[o + 1]])));
        }
    }
    drop(data);
    buf.unmap();
    out
}
pub fn mad(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32
}
pub fn test_scene(w: u32, h: u32) -> Vec<u8> {
    let mut px = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let v = (60.0 + 90.0 * y as f32 / h as f32 + 20.0 * ((x / 16 + y / 16) % 2) as f32) as u8;
            px[i] = v;
            px[i + 1] = v;
            px[i + 2] = v.saturating_add(20);
        }
    }
    px
}
struct Rig {
    g: crate::gpu::Gpu,
    r: render::FxRenderer,
    input: crate::gpu::GpuTex,
    base: Vec<f32>,
}
fn rig() -> Option<Rig> {
    let g = test_gpu()?;
    let mut r = render::FxRenderer::new(&g);
    let (w, h) = (192u32, 108u32);
    let input = crate::gpu::GpuTex::rgba8(&g, w, h, &test_scene(w, h));
    let base = {
        let t = r.render(&FxStack::new("n"), &input, 0.0);
        read_fx(&g, &t)
    };
    Some(Rig { g, r, input, base })
}
impl Rig {
    fn at(&mut self, st: &FxStack, t: f32) -> Vec<f32> {
        let t = self.r.render(st, &self.input, t);
        read_fx(&self.g, &t)
    }
}
fn one(tpl: &str, params: &[(&str, f32)]) -> FxStack {
    let mut st = FxStack::new(tpl);
    st.add(tpl);
    for (k, v) in params {
        st.items[0].params.insert((*k).into(), *v);
    }
    st
}

#[test]
fn grain_flickers_at_any_rate_and_time() {
    let Some(mut rg) = rig() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    for rate in [1.0f32, 12.0, 24.0, 30.0, 60.0] {
        let st = one("grain", &[("speed", rate), ("amount", 0.3)]);
        for t0 in [0.1f32, 100.1, 10000.1] {
            let a = rg.at(&st, t0);
            let b = rg.at(&st, t0 + 1.0 / rate + 0.002);
            let noise = mad(&a, &rg.base);
            let d = mad(&a, &b);
            eprintln!("grain rate {rate} t {t0}: noise {noise:.4} frame diff {d:.4}");
            assert!(noise > 0.01, "grain visible at rate {rate} t {t0}: {noise}");
            assert!(d > 0.01, "grain changes between frames at rate {rate} t {t0}: {d}");
        }
    }
}
