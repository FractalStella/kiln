//! Windowless screenshots (`tools/shots.sh`): the one place that draws egui into a PNG, and a driver that moves a
//! pointer over it, so menus can be opened the way a person opens them.
// Builds without the engine compile fewer of its users.
#![allow(dead_code)]
use eframe::{egui, egui_wgpu, wgpu};
use std::path::{Path, PathBuf};

/// The sizes every window is shot at: the design size and the smallest screen it must fit.
pub(crate) const SIZES: [(u32, u32); 2] = [(1600, 900), (1024, 700)];

/// The folder of this run's pictures of one size, or nothing when the shots were not asked for.
pub(crate) fn dir(size: (u32, u32)) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("KILN_SHOTS")?).join(format!("{}x{}", size.0, size.1));
    std::fs::create_dir_all(&dir).unwrap();
    Some(dir)
}

/// One device for all the screens a test draws: modules keep renderers per thread, and one bound to an earlier device
/// ends the run with a wgpu error.
pub(crate) fn gpu() -> (crate::gpu::Gpu, egui_wgpu::RenderState) {
    thread_local! {
        static GPU: std::cell::OnceCell<(crate::gpu::Gpu, egui_wgpu::RenderState)> = const { std::cell::OnceCell::new() };
    }
    GPU.with(|g| g.get_or_init(super::gpu::headless).clone())
}

/// A file name from a label: what the person reads, with nothing a file system dislikes.
pub(crate) fn slug(label: &str) -> String {
    let s: String = label.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { ' ' }).collect();
    let mut s = s.split_whitespace().collect::<Vec<_>>().join("_");
    s.truncate(s.floor_char_boundary(40));
    s
}

/// A widget on the last frame, as a screen reader sees it.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub role: String,
    pub label: String,
    pub rect: egui::Rect,
}

pub(crate) struct Driver {
    pub ctx: egui::Context,
    rs: egui_wgpu::RenderState,
    pub size: (u32, u32),
    frames: u32,
    last: egui::FullOutput,
}

impl Driver {
    pub fn new(rs: &egui_wgpu::RenderState, ctx: egui::Context, size: (u32, u32)) -> Self {
        ctx.enable_accesskit();
        Driver { ctx, rs: rs.clone(), size, frames: 0, last: Default::default() }
    }

    /// A driver with its own themed context, for a window or module drawn outside the app.
    pub fn themed(rs: &egui_wgpu::RenderState, size: (u32, u32)) -> Self {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        Self::new(rs, ctx, size)
    }

    /// Runs `n` frames of `draw`; `events` go into the first.
    pub fn run(&mut self, n: u32, events: Vec<egui::Event>, draw: &mut dyn FnMut(&mut egui::Ui)) {
        let mut events = Some(events);
        for _ in 0..n {
            self.frames += 1;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(self.size.0 as f32, self.size.1 as f32))),
                time: Some(f64::from(self.frames) * 0.033),
                events: events.take().unwrap_or_default(),
                ..Default::default()
            };
            // As the app does for each window, so a drag knows where the pointer is.
            crate::ui::pointer::steady_hover(&self.ctx, &mut input, false);
            let mut out = self.ctx.run_ui(input, |ui| draw(ui));
            let mut renderer = self.rs.renderer.write();
            for (id, deltas) in &out.textures_delta.set {
                for delta in deltas.iter() {
                    renderer.update_texture(&self.rs.device, &self.rs.queue, *id, delta);
                }
            }
            drop(renderer);
            out.textures_delta.clear();
            // eframe submits after every frame; without it wgpu keeps every upload waiting.
            self.rs.queue.submit([]);
            let _ = self.rs.device.poll(wgpu::PollType::Poll);
            self.last = out;
        }
    }

    /// Every named widget on screen.
    pub fn nodes(&self) -> Vec<Node> {
        let Some(update) = &self.last.platform_output.accesskit_update else { return vec![] };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(self.size.0 as f32, self.size.1 as f32));
        update
            .nodes
            .iter()
            .filter_map(|(_, n)| {
                let label = n.label().or_else(|| n.value())?.to_string();
                let b = n.bounds()?;
                let rect = egui::Rect::from_min_max(egui::pos2(b.x0 as f32, b.y0 as f32), egui::pos2(b.x1 as f32, b.y1 as f32));
                (!label.is_empty() && screen.contains(rect.center())).then(|| Node { role: format!("{:?}", n.role()), label, rect })
            })
            .collect()
    }

    pub fn click(&mut self, at: egui::Pos2, button: egui::PointerButton, draw: &mut dyn FnMut(&mut egui::Ui)) {
        let press = |pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() };
        self.run(2, vec![egui::Event::PointerMoved(at)], draw);
        self.run(1, vec![press(true)], draw);
        self.run(6, vec![press(false)], draw);
    }

    pub fn hover(&mut self, at: egui::Pos2, draw: &mut dyn FnMut(&mut egui::Ui)) {
        self.run(10, vec![egui::Event::PointerMoved(at)], draw);
    }

    /// Esc, which closes the topmost menu or popup; the pointer leaves so no tooltip stays.
    pub fn escape(&mut self, draw: &mut dyn FnMut(&mut egui::Ui)) {
        let key = |pressed| egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Default::default(),
        };
        self.run(2, vec![egui::Event::PointerGone, key(true), key(false)], draw);
    }

    pub fn popup_open(&self) -> bool {
        egui::Popup::is_any_open(&self.ctx)
    }

    /// The last frame as a PNG.
    pub fn save(&self, path: &Path) {
        write_png(&self.rs, &self.ctx, self.last.shapes.clone(), self.size, path);
    }
}

/// Draws one frame's shapes, whose textures the renderer already holds, into a PNG.
pub(crate) fn write_png(
    rs: &egui_wgpu::RenderState,
    ctx: &egui::Context,
    shapes: Vec<egui::epaint::ClippedShape>,
    (width, height): (u32, u32),
    path: &Path,
) {
    let primitives = ctx.tessellate(shapes, 1.0);
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point: 1.0 };
    let tex = rs.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: rs.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let mut encoder = rs.device.create_command_encoder(&Default::default());
    {
        let mut renderer = rs.renderer.write();
        renderer.update_buffers(&rs.device, &rs.queue, &mut encoder, &primitives, &screen);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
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
        renderer.render(&mut pass.forget_lifetime(), &primitives, &screen);
    }
    let stride = (width * 4 + 255) & !255;
    let buf = rs.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(stride * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    rs.queue.submit([encoder.finish()]);
    let slice = buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = rs.device.poll(wgpu::PollType::wait_indefinitely());
    let data = slice.get_mapped_range().unwrap();
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for row in data.chunks(stride as usize) {
        for p in row[..(width * 4) as usize].chunks(4) {
            pixels.extend_from_slice(&[p[2], p[1], p[0], 255]);
        }
    }
    image::save_buffer(path, &pixels, width, height, image::ExtendedColorType::Rgba8).unwrap();
}

/// One picture of `draw` on its own.
pub(crate) fn png(rs: &egui_wgpu::RenderState, ctx: &egui::Context, size: (u32, u32), path: &Path, mut draw: impl FnMut(&mut egui::Ui)) {
    let mut driver = Driver::new(rs, ctx.clone(), size);
    driver.run(8, vec![], &mut draw);
    driver.save(path);
}

/// One window or dialog on its own, at every size. A module's `shots_*` test makes its state with the window open and
/// returns what draws it; each size gets a fresh one.
pub(crate) fn window<D>(name: &str, mut make: impl FnMut(&crate::gpu::Gpu, &egui_wgpu::RenderState) -> D)
where
    D: FnMut(&mut egui::Ui, &crate::gpu::Gpu, &egui_wgpu::RenderState),
{
    let (gpu, rs) = self::gpu();
    for size in SIZES {
        let Some(dir) = dir(size) else { return };
        let mut driver = Driver::themed(&rs, size);
        let mut draw = make(&gpu, &rs);
        let mut frame = |ui: &mut egui::Ui| {
            ui.painter().rect_filled(ui.max_rect(), 0.0, crate::theme::BACKGROUND);
            draw(ui, &gpu, &rs);
        };
        driver.run(8, vec![], &mut frame);
        driver.save(&dir.join(format!("window_{name}.png")));
    }
}
