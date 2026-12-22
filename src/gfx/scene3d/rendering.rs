use super::*;
use super::{composite::Effects, pathtrace as pt};
use crate::texgen::animenc::{self, Format};
use crate::ui::window;
use glam::Vec2;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Engine {
    #[default]
    Quick,
    Traced,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Output {
    #[default]
    Pictures,
    Gif,
    Mp4,
    Webm,
}
impl Output {
    pub const ALL: [(Output, &'static str); 4] =
        [(Output::Pictures, "PNG frames"), (Output::Gif, "GIF"), (Output::Mp4, "MP4 video"), (Output::Webm, "WebM video")];
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    pub engine: Engine,
    pub samples: u32,
    pub bounces: u32,
    pub blur: f32,
    pub focus: f32,
    pub auto_focus: bool,
    pub motion: f32,
    pub effects: Effects,
    pub clip: Option<u32>,
    pub fps: f32,
    pub output: Output,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            engine: Engine::Quick,
            samples: 64,
            bounces: 4,
            blur: 0.0,
            focus: 8.0,
            auto_focus: true,
            motion: 0.0,
            effects: Effects::default(),
            clip: None,
            fps: 24.0,
            output: Output::Pictures,
        }
    }
}

struct Update {
    pixels: Vec<u8>,
    passes: u32,
    done: bool,
}
pub struct Tracing {
    from: mpsc::Receiver<Update>,
    stop: Arc<AtomicBool>,
    pub size: (u32, u32),
    passes: u32,
    total: u32,
    latest: Option<Vec<u8>>,
    picture: Option<egui::TextureHandle>,
    done: bool,
}
impl Drop for Tracing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub struct Film {
    frames: Vec<f32>,
    made: Vec<Vec<u8>>,
    size: (u32, u32),
    anim: u32,
    folder: Option<std::path::PathBuf>,
    stem: String,
}

#[derive(Default)]
pub struct RenderState {
    pub set: Settings,
    pub tracing: Option<Tracing>,
    pub film: Option<Film>,
    waiting_folder: bool,
}

pub fn frame_times(length: f32, fps: f32, looped: bool) -> Vec<f32> {
    let count = ((length * fps).round() as u32).clamp(1, 1200);
    let count = if looped { count } else { count + 1 };
    (0..count).map(|i| (i as f32 / fps).min(length)).collect()
}

pub fn posed(scene: &BuildScene, anim: u32, time: f32) -> BuildScene {
    let mut p = scene.clone();
    let clip = scene.anims.iter().find(|a| a.id == anim);
    crate::gfx::scene3d::animate::eval_pose(scene, &mut p, clip, time, &mut HashSet::new());
    p
}

fn triangles_of(scene: &BuildScene, shared: &Shared, surface_of: &HashMap<MatId, u32>) -> Vec<pt::Triangle> {
    let full = scene.with_modifiers(true);
    let scene = full.as_ref().unwrap_or(scene);
    let world = scene.world_matrices();
    let shown = scene.effective_visible();
    let dims: HashMap<MatId, (u32, u32)> =
        scene.materials.iter().filter_map(|m| m.tex.and_then(|t| shared.texture(t)).map(|t| (m.id, (t.w, t.h)))).collect();
    let mut out = vec![];
    for (i, o) in scene.objects.iter().enumerate() {
        if !shown[i] || !o.is_mesh() || o.mesh.faces.is_empty() || o.reference || o.cutter || o.fog.is_some() || o.collision.role() == 2 {
            continue;
        }
        let skins = scene.skin_matrices(i, &world);
        let verts: Vec<[f32; 3]> = model::deformed_verts(o, skins.as_deref()).unwrap_or_else(|| o.mesh.verts.clone());
        let at: Vec<Vec3> = verts.iter().map(|p| world[i].transform_point3(Vec3::from(*p))).collect();
        let turn = world[i].inverse().transpose();
        let flipped = world[i].determinant() < 0.0;
        let smooth = o.smooth.then(|| emesh::SmoothNormals::with_cos(&verts, &o.mesh, o.smooth_cos));
        for f in &o.mesh.faces {
            if f.hidden || f.v.len() < 3 {
                continue;
            }
            let uv = if f.tx.auto {
                let (w, h) = f.m.and_then(|m| dims.get(&m).copied()).unwrap_or((64, 64));
                emesh::project_face(&o.mesh, f, o.scl, w, h, scene.texel)
            } else {
                f.uv.clone()
            };
            let flat = emesh::newell_raw(&verts, f).normalize_or_zero();
            let fi = o.mesh.faces.iter().position(|x| std::ptr::eq(x, f)).unwrap_or(0);
            for k in 1..f.v.len() - 1 {
                let mut c = [0, k, k + 1];
                if flipped {
                    c.swap(1, 2);
                }
                let p = c.map(|j| at[f.v[j] as usize]);
                let n = c.map(|j| {
                    let local = smooth.as_ref().map_or(flat, |s| Vec3::from(s.corner(fi, f.v[j], flat.to_array())));
                    turn.transform_vector3(local).normalize_or_zero() * if flipped { -1.0 } else { 1.0 }
                });
                let tint =
                    f.c.as_ref().map_or(Vec3::ONE, |col| (Vec3::from(col[c[0]]) + Vec3::from(col[c[1]]) + Vec3::from(col[c[2]])) / 3.0);
                out.push(pt::Triangle {
                    p,
                    later: p,
                    n,
                    uv: c.map(|j| Vec2::from(uv[j])),
                    tint,
                    surface: f.m.and_then(|m| surface_of.get(&m).copied()).unwrap_or(0),
                });
            }
        }
    }
    out
}

pub fn world_of(scene: &BuildScene, shared: &Shared, after: Option<&BuildScene>) -> pt::World {
    use super::matmore::MapKind;
    let lin = |c: [f32; 3]| Vec3::from(render::lin3(c));
    let picture = |id: Option<u32>| id.and_then(|t| shared.texture(t)).map(|t| pt::Picture { w: t.w, h: t.h, rgba: t.rgba.clone() });
    let mut surfaces = vec![pt::Surface { colour: lin([0.82, 0.8, 0.76]), ..Default::default() }];
    let mut surface_of = HashMap::new();
    for m in &scene.materials {
        surface_of.insert(m.id, surfaces.len() as u32);
        surfaces.push(pt::Surface {
            colour: lin(m.color),
            picture: picture(m.tex),
            rough: m.roughness,
            metal: m.metallic,
            rough_map: picture(m.map(MapKind::Roughness)),
            metal_map: picture(m.map(MapKind::Metal)),
            glow: lin(m.emissive) * m.emissive_strength,
            transmission: m.coat.transmission,
            ior: m.coat.ior,
            coat: m.coat.clearcoat,
            coat_rough: m.coat.clearcoat_rough,
            cutout: (m.alpha == AlphaMode::Cutout).then_some(m.cutoff),
            blend: m.alpha == AlphaMode::Blend,
            unlit: m.unlit,
        });
    }
    let mut tris = triangles_of(scene, shared, &surface_of);
    if let Some(next) = after {
        let moved = triangles_of(next, shared, &surface_of);
        if moved.len() == tris.len() {
            for (a, b) in tris.iter_mut().zip(moved) {
                a.later = b.p;
            }
        }
    }
    let mut lamps = vec![];
    let env = &scene.env;
    if env.sun.on {
        lamps.push(pt::Lamp {
            shape: pt::LightShape::Sun { angle: 1.5 },
            at: Vec3::ZERO,
            toward: (-env.sun_dir()).normalize_or_zero(),
            colour: lin(env.sun.color) * env.sun.energy * 1.4,
            range: 0.0,
        });
    }
    let (worlds, shown) = (scene.world_matrices(), scene.effective_visible());
    for (i, o) in scene.objects.iter().enumerate() {
        if o.kind != ObjKind::Light || !shown[i] {
            continue;
        }
        let l = o.light.clone().unwrap_or_default();
        let m = worlds[i];
        let at = m.transform_point3(Vec3::ZERO);
        let toward = m.transform_vector3(-Vec3::Z).normalize_or_zero();
        let colour = lin(l.color) * l.energy * 6.0;
        let shape = match l.kind {
            LightKind::Dir => {
                lamps.push(pt::Lamp {
                    shape: pt::LightShape::Sun { angle: l.size * 8.0 },
                    at,
                    toward: -toward,
                    colour: lin(l.color) * l.energy * 1.4,
                    range: 0.0,
                });
                continue;
            }
            LightKind::Omni => pt::LightShape::Point { radius: l.size },
            LightKind::Spot => pt::LightShape::Spot { radius: l.size, cone: l.angle },
            LightKind::Area => pt::LightShape::Area {
                right: m.transform_vector3(Vec3::X * l.size.max(0.01) * 2.0),
                up: m.transform_vector3(Vec3::Y * l.size.max(0.01) * 2.0),
            },
        };
        lamps.push(pt::Lamp { shape, at, toward, colour, range: l.range });
    }
    let pano = if env.sky_panorama { picture(env.links.get("PanoramaSkyMaterial.panorama").and_then(|v| v.parse().ok())) } else { None };
    let sky = match pano {
        Some(p) => pt::Sky::Picture(p, 1.0),
        None => pt::Sky::Gradient { top: lin(env.sky.top), horizon: lin(env.sky.horizon), ground: lin(env.sky.ground) },
    };
    pt::World::new(tris, surfaces, lamps, sky, lin(env.ambient) * env.ambient_energy * 0.6)
}

pub fn lens_of(cam: &camera::Cam, aperture: f32, focus: f32) -> pt::Lens {
    let orthographic = cam.is_ortho();
    let (eye, forward, right, up, half) = match cam.through {
        Some((view, fov)) => {
            let back = view.inverse();
            (
                back.transform_point3(Vec3::ZERO),
                back.transform_vector3(-Vec3::Z),
                back.transform_vector3(Vec3::X),
                back.transform_vector3(Vec3::Y),
                (fov * 0.5).tan(),
            )
        }
        None => {
            let f = cam.forward();
            let r = cam.right();
            (cam.eye(), f, r, r.cross(f), if orthographic { cam.half_height() } else { (cam.fov * 0.5).tan() })
        }
    };
    pt::Lens {
        eye,
        forward: forward.normalize_or_zero(),
        right: right.normalize_or_zero(),
        up: up.normalize_or_zero(),
        half_height: half,
        orthographic,
        aperture,
        focus: focus.max(0.01),
    }
}

pub fn finish(film: &pt::Film, effects: &Effects) -> Vec<u8> {
    let mut px = film.linear();
    super::composite::apply(&mut px, film.w, film.h, effects, Some(&film.normal), Some(&film.depth));
    super::composite::to_bytes(&px, true)
}

fn start_tracing(world: pt::World, lens: pt::Lens, size: (u32, u32), set: Settings, transparent: bool) -> Tracing {
    let (send, from) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let total = set.samples.clamp(1, 4096);
    let quality = pt::Quality { bounces: set.bounces.clamp(0, 16), clamp: 12.0 };
    std::thread::spawn(move || {
        let mut film = pt::Film::new(size.0, size.1);
        let mut told = std::time::Instant::now();
        while film.samples < total && !flag.load(Ordering::Relaxed) {
            film.pass(&world, &lens, quality, transparent, set.motion > 0.0);
            if film.samples == total || film.samples == 1 || told.elapsed().as_millis() > 350 {
                told = std::time::Instant::now();
                if send.send(Update { pixels: finish(&film, &set.effects), passes: film.samples, done: film.samples == total }).is_err() {
                    return;
                }
            }
        }
    });
    Tracing { from, stop, size, passes: 0, total, latest: None, picture: None, done: false }
}

impl BuildTab {
    fn still_camera(&self, scene: &BuildScene, size: (u32, u32)) -> camera::Cam {
        let chosen: Vec<ObjId> = if self.sel.mode == Mode::Object { self.sel.objs.clone() } else { vec![] };
        let bounds = render_image::framed(scene, &chosen).or_else(|| render_image::framed(scene, &[]));
        match (self.still.fit, bounds) {
            (true, Some(b)) => render_image::fill(&self.cam, b, size.0 as f32 / size.1.max(1) as f32),
            _ => self.cam.clone(),
        }
    }

    fn focus_distance(&self, scene: &BuildScene, cam: &camera::Cam) -> f32 {
        let set = &self.rendering.set;
        if !set.auto_focus {
            return set.focus;
        }
        let chosen: Vec<ObjId> = self.sel.objs.clone();
        let middle =
            render_image::framed(scene, &chosen).or_else(|| render_image::framed(scene, &[])).map_or(cam.target, |b| (b.0 + b.1) * 0.5);
        (middle - cam.eye()).dot(cam.forward()).max(0.05)
    }

    pub(super) fn begin_traced(&mut self, scene: &BuildScene, shared: &Shared, time: Option<(u32, f32)>) {
        let size = (self.still.width.clamp(16, 4096), self.still.height.clamp(16, 4096));
        let set = self.rendering.set;
        let now = time.map(|(a, t)| posed(scene, a, t));
        let shown = now.as_ref().unwrap_or(scene);
        let next = match time {
            Some((a, t)) if set.motion > 0.0 => Some(posed(scene, a, t + set.motion / set.fps.max(1.0))),
            _ => None,
        };
        let cam = self.still_camera(shown, size);
        let lens = lens_of(&cam, set.blur * 0.1, self.focus_distance(shown, &cam));
        let world = world_of(shown, shared, next.as_ref());
        if world.triangle_count() == 0 {
            self.still.status = "There is nothing visible to render".into();
            return;
        }
        self.rendering.tracing = Some(start_tracing(world, lens, size, set, self.still.transparent));
    }

    pub(super) fn quick_frame(&mut self, scene: &BuildScene, shared: &Shared) -> anyhow::Result<(u32, u32, Vec<u8>)> {
        let (w, h, px) = self.still_pixels(
            scene,
            shared,
            (self.still.width, self.still.height),
            self.still.transparent,
            self.still.directions,
            self.still.fit,
        )?;
        Ok((w, h, super::composite::on_bytes(&px, w, h, &self.rendering.set.effects)))
    }

    fn save_picture(&mut self, scene: &BuildScene, w: u32, h: u32, px: &[u8], suffix: &str) {
        let name = format!("{}_{suffix}.png", super::glb::slug(&scene.name));
        let png = crate::imgfmt::png(w, h, px, image::ExtendedColorType::Rgba8).unwrap_or_default();
        crate::ui::files::save_bytes(
            move || crate::ui::files::Dialog::new().set_title("Save the render").add_filter("PNG", &["png"]).set_file_name(name),
            png,
        );
    }

    fn start_film(&mut self, scene: &BuildScene, folder: Option<std::path::PathBuf>) {
        let Some(anim) = self.rendering.set.clip.and_then(|id| scene.anims.iter().find(|a| a.id == id)) else {
            self.still.status = "Choose a clip first".into();
            return;
        };
        let frames = frame_times(anim.length, self.rendering.set.fps, anim.looped);
        let (w, h) = (self.still.width.clamp(16, 2048), self.still.height.clamp(16, 2048));
        if u64::from(w) * u64::from(h) * frames.len() as u64 > 600_000_000 {
            self.still.status = "That is too much to hold: use a smaller size, a lower frame rate or a shorter clip".into();
            return;
        }
        let stem = format!("{}_{}", super::glb::slug(&scene.name), super::glb::slug(&anim.name));
        self.rendering.film = Some(Film { frames, made: vec![], size: (w, h), anim: anim.id, folder, stem });
    }

    fn film_step(&mut self, scene: &BuildScene, shared: &Shared) {
        let Some(mut film) = self.rendering.film.take() else { return };
        let at = film.made.len();
        if at < film.frames.len() {
            let time = film.frames[at];
            let made: Option<Vec<u8>> = if self.rendering.set.engine == Engine::Quick {
                let frame = posed(scene, film.anim, time);
                let keep = (self.still.directions, self.still.width, self.still.height);
                self.still.directions = 1;
                self.still.width = film.size.0;
                self.still.height = film.size.1;
                let result = self.quick_frame(&frame, shared);
                (self.still.directions, self.still.width, self.still.height) = keep;
                match result {
                    Ok((_, _, px)) => Some(px),
                    Err(e) => {
                        self.still.status = format!("{e:#}");
                        return;
                    }
                }
            } else if self.rendering.tracing.as_ref().is_some_and(|t| t.done) {
                self.rendering.tracing.take().and_then(|mut t| t.latest.take())
            } else {
                if self.rendering.tracing.is_none() {
                    let keep = (self.still.width, self.still.height);
                    self.still.width = film.size.0;
                    self.still.height = film.size.1;
                    self.begin_traced(scene, shared, Some((film.anim, time)));
                    (self.still.width, self.still.height) = keep;
                    if self.rendering.tracing.is_none() {
                        return;
                    }
                }
                None
            };
            if let Some(px) = made {
                film.made.push(px);
            }
            self.still.status = format!("Frame {} of {}", (film.made.len() + 1).min(film.frames.len()), film.frames.len());
            self.rendering.film = Some(film);
            return;
        }
        let (w, h) = film.size;
        let fps = self.rendering.set.fps;
        let output = self.rendering.set.output;
        if output == Output::Pictures {
            let Some(folder) = &film.folder else { return };
            let mut failed = None;
            for (i, px) in film.made.iter().enumerate() {
                if let Err(e) = std::fs::write(
                    folder.join(format!("{}_{:04}.png", film.stem, i + 1)),
                    crate::imgfmt::png(w, h, px, image::ExtendedColorType::Rgba8).unwrap_or_default(),
                ) {
                    failed = Some(e.to_string());
                    break;
                }
            }
            self.still.status = match failed {
                Some(e) => format!("Could not write the frames: {e}"),
                None => format!("Wrote {} frames to {}", film.made.len(), folder.display()),
            };
        } else {
            let (format, ext) = match output {
                Output::Gif => (Format::Gif, "gif"),
                Output::Mp4 => (Format::Mp4, "mp4"),
                _ => (Format::Webm, "webm"),
            };
            match animenc::encode(format, &animenc::Clip::fixed_fps(w, h, film.made, fps)) {
                Ok(bytes) => {
                    let name = format!("{}.{ext}", film.stem);
                    self.still.status = "Rendered the animation".into();
                    crate::ui::files::save_bytes(
                        move || crate::ui::files::Dialog::new().set_title("Save the animation").add_filter(ext, &[ext]).set_file_name(name),
                        bytes,
                    );
                }
                Err(e) => self.still.status = format!("Could not make the file: {e}"),
            }
        }
    }

    pub(super) fn render_window(&mut self, ctx: &egui::Context, scene: &BuildScene, shared: &Shared) {
        if let Some(t) = &mut self.rendering.tracing {
            while let Ok(u) = t.from.try_recv() {
                t.passes = u.passes;
                t.done = u.done;
                t.latest = Some(u.pixels);
                t.picture = None;
            }
            if !t.done {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }
        if self.rendering.waiting_folder {
            if let Some(folder) = crate::ui::files::take("render_frames") {
                self.rendering.waiting_folder = false;
                self.start_film(scene, Some(folder));
            }
        }
        if self.rendering.film.is_some() {
            self.film_step(scene, shared);
            ctx.request_repaint();
        }
        if !self.still.open {
            return;
        }
        let mut open = true;
        let mut render_now = false;
        let mut save = false;
        let mut stop = false;
        let mut animate = false;
        window::Window::new("Render image")
            .min_height(crate::theme::size::WINDOW_PICTURE.1)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(ctx.content_rect().center() - egui::vec2(180.0, 220.0))
            .show(ctx, |ui| {
                crate::theme::dialog_look(ui);
                ui.set_width(360.0);
                egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 140.0).max(240.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::theme::segmented(
                            ui,
                            &mut self.rendering.set.engine,
                            &[
                                (Engine::Quick, "Game view", "Instant, with the lighting your game uses"),
                                (Engine::Traced, "Path traced", "Slower: soft shadows, glass, bounced light, depth of field"),
                            ],
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("Size");
                        for s in [256u32, 512, 1024, 2048] {
                            if crate::theme::kit::selectable_label(ui, self.still.width == s && self.still.height == s, s.to_string())
                                .clicked()
                            {
                                self.still.width = s;
                                self.still.height = s;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add(crate::theme::drag_value(&mut self.still.width).range(16..=4096).suffix(" wide"));
                        ui.add(crate::theme::drag_value(&mut self.still.height).range(16..=4096).suffix(" tall"));
                    });
                    crate::theme::kit::checkbox(ui, &mut self.still.transparent, "Transparent background");
                    crate::theme::kit::checkbox(ui, &mut self.still.fit, "Fit the selection")
                        .on_hover_text("Off: render exactly what the view camera sees");
                    let set = &mut self.rendering.set;
                    let row = |ui: &mut egui::Ui, label: &str, widget: crate::theme::kit::DragValue<'_>, tip: &str| {
                        ui.horizontal(|ui| {
                            ui.add_sized([130.0, 18.0], egui::Label::new(label));
                            ui.add(widget).on_hover_text(tip);
                        });
                    };
                    if set.engine == Engine::Traced {
                        row(
                            ui,
                            "Samples",
                            crate::theme::kit::DragValue::new(&mut set.samples).range(1..=4096).speed(2.0),
                            "More samples, less grain",
                        );
                        row(
                            ui,
                            "Bounces",
                            crate::theme::kit::DragValue::new(&mut set.bounces).range(0..=16).speed(0.1),
                            "How often light bounces",
                        );
                        row(
                            ui,
                            "Depth of field",
                            crate::theme::kit::DragValue::new(&mut set.blur).range(0.0..=20.0).speed(0.02),
                            "0 keeps everything sharp",
                        );
                        if set.blur > 0.0 {
                            crate::theme::kit::checkbox(ui, &mut set.auto_focus, "Focus on the selection");
                            if !set.auto_focus {
                                row(
                                    ui,
                                    "Focus distance",
                                    crate::theme::kit::DragValue::new(&mut set.focus).range(0.05..=10000.0).speed(0.05).suffix(" m"),
                                    "What is this far away stays sharp",
                                );
                            }
                        }
                    } else {
                        ui.horizontal(|ui| {
                            ui.label("Directions");
                            for d in render_image::DIRECTIONS {
                                crate::theme::kit::selectable_value(ui, &mut self.still.directions, d, d.to_string());
                            }
                        })
                        .response
                        .on_hover_text("More than one turns the camera round the model and puts every angle on one sheet, for 2D games");
                        if self.still.directions > 1 {
                            let (c, r) = render_image::sheet_cells(self.still.directions);
                            ui.small(format!("A sheet of {} x {} px", self.still.width * c, self.still.height * r));
                        }
                    }
                    egui::CollapsingHeader::new("Effects").id_salt("render_effects").show(ui, |ui| {
                        let e = &mut set.effects;
                        row(
                            ui,
                            "Exposure",
                            crate::theme::kit::DragValue::new(&mut e.exposure).range(-6.0..=6.0).speed(0.02).suffix(" stops"),
                            "Brighter or darker",
                        );
                        row(
                            ui,
                            "Contrast",
                            crate::theme::kit::DragValue::new(&mut e.contrast).range(0.2..=3.0).speed(0.005),
                            "1 leaves it alone",
                        );
                        row(
                            ui,
                            "Saturation",
                            crate::theme::kit::DragValue::new(&mut e.saturation).range(0.0..=3.0).speed(0.005),
                            "0 is black and white",
                        );
                        ui.horizontal(|ui| {
                            ui.add_sized([130.0, 18.0], egui::Label::new("Tint"));
                            crate::theme::color_rgb(ui, &mut e.tint);
                        });
                        row(
                            ui,
                            "Bloom",
                            crate::theme::kit::DragValue::new(&mut e.bloom).range(0.0..=5.0).speed(0.01),
                            "A glow round bright things",
                        );
                        if e.bloom > 0.0 {
                            row(
                                ui,
                                "Bloom starts at",
                                crate::theme::kit::DragValue::new(&mut e.bloom_from).range(0.0..=20.0).speed(0.02),
                                "How bright something must be to glow",
                            );
                            row(
                                ui,
                                "Bloom width",
                                crate::theme::kit::DragValue::new(&mut e.bloom_size).range(0.002..=0.2).speed(0.001),
                                "As a share of the picture",
                            );
                        }
                        row(
                            ui,
                            "Vignette",
                            crate::theme::kit::DragValue::new(&mut e.vignette).range(0.0..=1.0).speed(0.005),
                            "Darker corners",
                        );
                        row(
                            ui,
                            "Outline",
                            crate::theme::kit::DragValue::new(&mut e.outline).range(0.0..=8.0).speed(0.02).suffix(" px"),
                            "A drawn line round shapes",
                        );
                        if e.outline > 0.0 {
                            ui.horizontal(|ui| {
                                ui.add_sized([130.0, 18.0], egui::Label::new("Line colour"));
                                crate::theme::color_rgb(ui, &mut e.outline_colour);
                            });
                        }
                        if ui
                            .add_enabled(!e.plain(), crate::theme::kit::Button::new("Reset effects"))
                            .on_disabled_hover_text("The effects are unchanged")
                            .clicked()
                        {
                            *e = Effects::default();
                        }
                    });
                    if !scene.anims.is_empty() {
                        egui::CollapsingHeader::new("Animation").id_salt("render_anim").show(ui, |ui| {
                            let now = set
                                .clip
                                .and_then(|id| scene.anims.iter().find(|a| a.id == id))
                                .map_or("Choose a clip", |a| a.name.as_str());
                            ui.horizontal(|ui| {
                                ui.add_sized([130.0, 18.0], egui::Label::new("Clip"));
                                crate::theme::kit::ComboBox::from_id_salt("render_clip").selected_text(now).show_ui(ui, |ui| {
                                    for a in &scene.anims {
                                        if crate::theme::kit::selectable_label(ui, set.clip == Some(a.id), &a.name).clicked() {
                                            set.clip = Some(a.id);
                                            set.fps = a.fps;
                                        }
                                    }
                                });
                            });
                            row(ui, "Frames per second", crate::theme::kit::DragValue::new(&mut set.fps).range(1.0..=60.0).speed(0.2), "");
                            if set.engine == Engine::Traced {
                                row(
                                    ui,
                                    "Motion blur",
                                    crate::theme::kit::DragValue::new(&mut set.motion).range(0.0..=1.0).speed(0.01),
                                    "How long the shutter stays open, in frames",
                                );
                            }
                            ui.horizontal_wrapped(|ui| {
                                for (o, l) in Output::ALL {
                                    let ok = match o {
                                        Output::Mp4 => animenc::video_available(Format::Mp4),
                                        Output::Webm => animenc::video_available(Format::Webm),
                                        _ => true,
                                    };
                                    if ui
                                        .add_enabled(ok, crate::theme::kit::Button::selectable(set.output == o, l))
                                        .on_disabled_hover_text("Video needs ffmpeg installed")
                                        .clicked()
                                    {
                                        set.output = o;
                                    }
                                }
                            });
                            if ui
                                .add_enabled(
                                    set.clip.is_some() && self.rendering.film.is_none(),
                                    crate::theme::kit::Button::new("Render the animation…"),
                                )
                                .on_disabled_hover_text("Choose a clip first")
                                .clicked()
                            {
                                animate = true;
                            }
                        });
                    }
                    if let Some(t) = &mut self.rendering.tracing {
                        if t.picture.is_none() {
                            if let Some(px) = &t.latest {
                                t.picture = Some(crate::ui::texture::upload(
                                    &ui.ctx(),
                                    "traced_preview",
                                    [t.size.0 as usize, t.size.1 as usize],
                                    px,
                                    egui::TextureOptions::LINEAR,
                                ));
                            }
                        }
                        ui.add(
                            egui::ProgressBar::new(t.passes as f32 / t.total.max(1) as f32)
                                .text(format!("{} of {} samples", t.passes, t.total)),
                        );
                        if let Some(picture) = &t.picture {
                            let side = 340.0;
                            let k = (side / t.size.0 as f32).min(side / t.size.1 as f32);
                            ui.add(egui::Image::new(picture).fit_to_exact_size(egui::vec2(t.size.0 as f32 * k, t.size.1 as f32 * k)));
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(t.latest.is_some(), crate::theme::kit::Button::new("Save this picture…"))
                                .on_disabled_hover_text("Render a picture first")
                                .clicked()
                            {
                                save = true;
                            }
                            if crate::theme::btn_any(ui, if t.done { "Close preview" } else { "Stop" }).clicked() {
                                stop = true;
                            }
                        });
                    }
                    if !self.still.status.is_empty() {
                        ui.small(&self.still.status);
                    }
                });
                ui.add_space(4.0);
                if self.rendering.film.is_some() {
                    if crate::theme::btn(ui, "Stop the animation").clicked() {
                        self.rendering.film = None;
                        self.rendering.tracing = None;
                        self.still.status = "Stopped".into();
                    }
                } else {
                    render_now = crate::theme::primary_button(
                        ui,
                        "export",
                        "Render…",
                        if self.rendering.set.engine == Engine::Quick {
                            "Renders with the game lighting and saves a PNG"
                        } else {
                            "Starts the path tracer. Save when it looks clean enough"
                        },
                    )
                    .clicked();
                }
            });
        self.still.open = open;
        if save {
            if let Some((w, h, px)) = self.rendering.tracing.as_ref().and_then(|t| t.latest.clone().map(|p| (t.size.0, t.size.1, p))) {
                self.save_picture(scene, w, h, &px, "render");
            }
        }
        if stop {
            self.rendering.tracing = None;
        }
        if animate {
            if self.rendering.set.output == Output::Pictures {
                self.rendering.waiting_folder = true;
                crate::ui::files::export_folder("render_frames", || {
                    crate::ui::files::Dialog::new().set_title("Choose a folder for the frames")
                });
            } else {
                self.start_film(scene, None);
            }
        }
        if render_now {
            self.still.status.clear();
            if self.rendering.set.engine == Engine::Traced {
                self.begin_traced(scene, shared, None);
            } else {
                match self.quick_frame(scene, shared) {
                    Ok((w, h, px)) => {
                        self.still.status = format!("Rendered {w} x {h} px");
                        let suffix = if self.still.directions > 1 { "sheet" } else { "render" };
                        self.save_picture(scene, w, h, &px, suffix);
                    }
                    Err(e) => self.still.status = format!("{e:#}"),
                }
            }
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/rendering/tests.rs"]
mod tests;
