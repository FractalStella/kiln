use super::*;
use egui::Align2;

const R: f32 = 0.3;
const H: f32 = 1.75;
const EYE: f32 = 1.6;
const STEP: f32 = 0.45;
const GRAV: f32 = 22.0;

pub struct Tris {
    pub t: Vec<[Vec3; 3]>,
    cells: HashMap<(i32, i32, i32), Vec<u32>>,
    cell: f32,
}
impl Tris {
    fn key(&self, p: Vec3) -> (i32, i32, i32) {
        let q = (p / self.cell).floor();
        (q.x as i32, q.y as i32, q.z as i32)
    }
    pub fn new(t: Vec<[Vec3; 3]>) -> Tris {
        let mut s = Tris { t, cells: HashMap::new(), cell: 2.0 };
        for (i, tr) in s.t.iter().enumerate() {
            let mn = tr[0].min(tr[1]).min(tr[2]);
            let mx = tr[0].max(tr[1]).max(tr[2]);
            let (a, b) = (s.key(mn), s.key(mx));
            if (b.0 - a.0 + 1) as i64 * (b.1 - a.1 + 1) as i64 * (b.2 - a.2 + 1) as i64 > 200_000 {
                continue;
            }
            for x in a.0..=b.0 {
                for y in a.1..=b.1 {
                    for z in a.2..=b.2 {
                        s.cells.entry((x, y, z)).or_default().push(i as u32);
                    }
                }
            }
        }
        s
    }
    pub fn near(&self, mn: Vec3, mx: Vec3) -> Vec<u32> {
        let (a, b) = (self.key(mn), self.key(mx));
        let mut out = vec![];
        for x in a.0..=b.0 {
            for y in a.1..=b.1 {
                for z in a.2..=b.2 {
                    if let Some(v) = self.cells.get(&(x, y, z)) {
                        out.extend_from_slice(v);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
    pub fn ray(&self, o: Vec3, d: Vec3, max: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        let steps = (max / self.cell).ceil().max(1.0) as i32;
        for k in 0..=steps {
            let p = o + d * (k as f32 * self.cell);
            for i in self.near(p - Vec3::splat(self.cell), p + Vec3::splat(self.cell)) {
                if let Some(t) = ray_tri(o, d, &self.t[i as usize]) {
                    if t <= max && best.is_none_or(|b| t < b) {
                        best = Some(t);
                    }
                }
            }
            if best.is_some_and(|b| b < k as f32 * self.cell - self.cell) {
                break;
            }
        }
        best
    }
}
pub fn ray_tri(o: Vec3, d: Vec3, t: &[Vec3; 3]) -> Option<f32> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - t[0];
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let k = e2.dot(q) * inv;
    (k > 1e-5).then_some(k)
}
pub fn closest_on_tri(p: Vec3, t: &[Vec3; 3]) -> Vec3 {
    let (a, b, c) = (t[0], t[1], t[2]);
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let den = 1.0 / (va + vb + vc);
    a + ab * (vb * den) + ac * (vc * den)
}
pub fn collision_tris(scene: &BuildScene) -> (Vec<[Vec3; 3]>, bool) {
    let (w, vis) = (scene.world_matrices(), scene.effective_visible());
    let any = scene.objects.iter().any(|o| o.is_mesh() && (o.collision != Collision::None || o.fog.as_ref().is_some_and(|f| f.blocks)));
    let mut out = vec![];
    for (i, o) in scene.objects.iter().enumerate() {
        if !o.is_mesh() || o.cutter || o.reference || o.sprite.is_some() || o.mesh.faces.is_empty() {
            continue;
        }
        if o.fog.is_some() && !o.fog.as_ref().is_some_and(|f| f.blocks) {
            continue;
        }
        if any && o.collision == Collision::None && o.fog.is_none() {
            continue;
        }
        if !any && !vis[i] {
            continue;
        }
        if super::entities::is_volume(o) || super::terrain::is_decal(o) {
            continue;
        }
        let d = super::modifiers::shown(o, false, false);
        let m = &d.mesh;
        for (_, a, b, c) in m.triangles() {
            let p = |k: u32| w[i].transform_point3(Vec3::from(m.verts[k as usize]));
            out.push([p(a), p(b), p(c)]);
        }
    }
    (out, any)
}

pub struct Play {
    pub tris: Tris,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub ground: bool,
    pub fly: bool,
    cam: Cam,
    quad: bool,
    view: (bool, bool, bool),
    hide: (bool, bool),
    pub grabbed: bool,
    start: Vec3,
}
impl Play {
    fn spheres(p: Vec3) -> [Vec3; 3] {
        [p + Vec3::Y * R, p + Vec3::Y * (H * 0.5), p + Vec3::Y * (H - R)]
    }
    fn collide(&self, mut p: Vec3) -> (Vec3, bool, bool) {
        let (mut ground, mut ceil) = (false, false);
        for _ in 0..5 {
            let mut moved = false;
            let near = self.tris.near(p - Vec3::new(R + 0.1, 0.1, R + 0.1), p + Vec3::new(R + 0.1, H + 0.1, R + 0.1));
            for s in 0..3 {
                let c = Self::spheres(p)[s];
                for &i in &near {
                    let t = &self.tris.t[i as usize];
                    let q = closest_on_tri(c, t);
                    let d = c - q;
                    let l = d.length();
                    if l < R - 1e-4 {
                        let n = if l > 1e-6 { d / l } else { (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero() };
                        let n = if s == 0 && n.y > 0.7 { Vec3::Y } else { n };
                        p += n * (R - l);
                        moved = true;
                        if n.y > 0.7 {
                            ground = true;
                        }
                        if n.y < -0.7 {
                            ceil = true;
                        }
                    }
                }
            }
            if !moved {
                break;
            }
        }
        (p, ground, ceil)
    }
    fn on_ground(&self, p: Vec3) -> bool {
        let c = p + Vec3::Y * R;
        self.tris.near(c - Vec3::splat(R + 0.1), c + Vec3::splat(R + 0.1)).iter().any(|&i| {
            let q = closest_on_tri(c, &self.tris.t[i as usize]);
            let d = c - q;
            let l = d.length();
            l < R + 0.06 && l > 1e-6 && d.y / l > 0.7
        })
    }
    fn dir(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }
    fn step(&mut self, dt: f32, wish: Vec3, jump: bool, run: bool, updown: f32) {
        let speed = if run { 9.0 } else { 4.8 };
        if self.fly {
            self.vel = (wish * if run { 18.0 } else { 8.0 }) + Vec3::Y * updown * if run { 18.0 } else { 8.0 };
            self.pos += self.vel * dt;
            return;
        }
        let want = wish * speed;
        if self.ground {
            self.vel.x = want.x;
            self.vel.z = want.z;
            if jump {
                self.vel.y = 6.2;
                self.ground = false;
            }
        } else {
            let k = 1.0 - (-3.0 * dt).exp();
            self.vel.x += (want.x - self.vel.x) * k;
            self.vel.z += (want.z - self.vel.z) * k;
        }
        self.vel.y -= GRAV * dt;
        self.vel.y = self.vel.y.max(-40.0);
        let h = Vec3::new(self.vel.x, 0.0, self.vel.z) * dt;
        let p0 = self.pos;
        if h.length_squared() > 1e-10 {
            let (p1, _, _) = self.collide(p0 + h);
            let mut best = p1;
            if self.ground {
                let (up, _, _) = self.collide(p0 + Vec3::Y * STEP);
                let (fw, _, _) = self.collide(up + h);
                let (dn, g, _) = self.collide(fw - Vec3::Y * (STEP + 0.05));
                let gain = |p: Vec3| Vec2::new(p.x - p0.x, p.z - p0.z).length();
                if g && gain(dn) > gain(p1) + 1e-3 && dn.y - p0.y <= STEP + 0.02 {
                    best = dn;
                }
            }
            self.pos = best;
        }
        let (p, g, c) = self.collide(self.pos + Vec3::Y * self.vel.y * dt);
        self.pos = p;
        if c && self.vel.y > 0.0 {
            self.vel.y = 0.0;
        }
        let was = self.ground;
        self.ground = g || (self.vel.y <= 0.0 && self.on_ground(self.pos));
        if self.ground && self.vel.y < 0.0 {
            self.vel.y = 0.0;
        }
        if was && !self.ground && self.vel.y <= 0.0 && !jump {
            let (dn, g2, _) = self.collide(self.pos - Vec3::Y * STEP);
            if g2 || self.on_ground(dn) {
                self.pos = dn;
                self.ground = true;
                self.vel.y = 0.0;
            }
        }
        if self.pos.y < -200.0 {
            self.pos = self.start;
            self.vel = Vec3::ZERO;
        }
    }
}

impl BuildTab {
    pub(super) fn start_play(&mut self, scene: &BuildScene, ctx: &egui::Context, from_spawn: bool) {
        let (t, any) = collision_tris(scene);
        if t.is_empty() {
            crate::modules::notify_brief("Nothing to walk on yet: draw a floor first");
            return;
        }
        let tris = Tris::new(t);
        let spawn = scene.objects.iter().enumerate().find(|(_, o)| o.kind == ObjKind::Spawn).map(|(i, o)| {
            let w = scene.world_matrices()[i];
            let _ = o;
            (w.transform_point3(Vec3::ZERO), w.to_scale_rotation_translation().1)
        });
        let f = self.cam.forward();
        let mut yaw = (-f.x).atan2(-f.z);
        let mut pitch = 0.0f32;
        let start = if from_spawn || self.cam.is_ortho() {
            match spawn {
                Some((p, q)) => {
                    let d = q * -Vec3::Z;
                    yaw = (-d.x).atan2(-d.z);
                    p + Vec3::Y * 0.05
                }
                None => {
                    crate::modules::notify_brief("No player spawn: starting from the camera");
                    self.cam.eye()
                }
            }
        } else {
            pitch = f.y.clamp(-1.0, 1.0).asin() * 0.5;
            self.cam.eye()
        };
        let foot = match tris.ray(start + Vec3::Y * 0.5, Vec3::NEG_Y, 60.0) {
            Some(d) => start + Vec3::Y * 0.5 - Vec3::Y * d,
            None => start - Vec3::Y * EYE,
        };
        let play = Play {
            tris,
            pos: foot + Vec3::Y * 0.02,
            vel: Vec3::ZERO,
            yaw,
            pitch,
            ground: false,
            fly: false,
            cam: self.cam.clone(),
            quad: self.quad,
            view: (self.view.helpers, self.view.grid, self.view.game),
            hide: (self.hide_side, self.hide_tools),
            grabbed: false,
            start: foot + Vec3::Y * 0.02,
        };
        if self.quad {
            self.toggle_quad();
        }
        self.view.helpers = false;
        self.view.grid = false;
        self.view.game = true;
        self.hide_side = true;
        self.hide_tools = true;
        self.gdrag = None;
        self.grab = false;
        self.lv.play = Some(play);
        self.grab_mouse(ctx, true);
        crate::modules::notify_brief(if any {
            "Playing: Esc to stop"
        } else {
            "Playing (no colliders set, so every brush is solid): Esc to stop"
        });
    }
    fn grab_mouse(&mut self, ctx: &egui::Context, on: bool) {
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorGrab(if on { egui::CursorGrab::Locked } else { egui::CursorGrab::None }));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!on));
        if let Some(p) = &mut self.lv.play {
            p.grabbed = on;
        }
    }
    pub(super) fn stop_play(&mut self, ctx: &egui::Context) {
        self.grab_mouse(ctx, false);
        let Some(p) = self.lv.play.take() else { return };
        self.cam = p.cam;
        (self.view.helpers, self.view.grid, self.view.game) = p.view;
        (self.hide_side, self.hide_tools) = p.hide;
        if p.quad && !self.quad {
            self.toggle_quad();
        }
    }
    pub(super) fn play_frame(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(rect);
        self.vp_rect = rect;
        let (esc, keys, raw, mods) = ctx.input(|i| {
            (
                i.key_pressed(Key::Escape),
                (
                    i.key_down(Key::W) || i.key_down(Key::ArrowUp),
                    i.key_down(Key::S) || i.key_down(Key::ArrowDown),
                    i.key_down(Key::A) || i.key_down(Key::ArrowLeft),
                    i.key_down(Key::D) || i.key_down(Key::ArrowRight),
                    i.key_pressed(Key::Space),
                    i.key_down(Key::Space),
                    i.key_down(Key::C) || i.key_down(Key::Q),
                    i.key_pressed(Key::F),
                    i.key_pressed(Key::R),
                ),
                i.raw
                    .events
                    .iter()
                    .filter_map(|e| if let egui::Event::MouseMoved(d) = e { Some(*d) } else { None })
                    .fold(Vec2::ZERO, |a, d| a + Vec2::new(d.x, d.y)),
                i.modifiers,
            )
        });
        if esc || mods.ctrl || mods.command || mods.alt {
            self.stop_play(&ctx);
            return;
        }
        if resp.clicked() && !self.lv.play.as_ref().is_some_and(|p| p.grabbed) {
            self.grab_mouse(&ctx, true);
        }
        if !ctx.input(|i| i.focused) {
            if self.lv.play.as_ref().is_some_and(|p| p.grabbed) {
                self.grab_mouse(&ctx, false);
            }
        }
        let drag = if resp.dragged() { resp.drag_delta() } else { egui::Vec2::ZERO };
        let dt = cx.dt.clamp(0.0, 1.0 / 20.0);
        let Some(p) = &mut self.lv.play else { return };
        let look = if p.grabbed { raw } else { Vec2::new(drag.x, drag.y) };
        p.yaw -= look.x * 0.0024;
        p.pitch = (p.pitch - look.y * 0.0024).clamp(-1.5, 1.5);
        if keys.7 {
            p.fly = !p.fly;
            p.vel = Vec3::ZERO;
        }
        if keys.8 {
            p.pos = p.start;
            p.vel = Vec3::ZERO;
        }
        let (fw, rt) = (Vec3::new(-p.yaw.sin(), 0.0, -p.yaw.cos()), Vec3::new(p.yaw.cos(), 0.0, -p.yaw.sin()));
        let mut wish = Vec3::ZERO;
        if keys.0 {
            wish += fw;
        }
        if keys.1 {
            wish -= fw;
        }
        if keys.3 {
            wish += rt;
        }
        if keys.2 {
            wish -= rt;
        }
        let wish = if p.fly {
            let d = p.dir();
            let f3 = d.normalize_or_zero();
            (if keys.0 { f3 } else { Vec3::ZERO }) - (if keys.1 { f3 } else { Vec3::ZERO }) + (if keys.3 { rt } else { Vec3::ZERO })
                - (if keys.2 { rt } else { Vec3::ZERO })
        } else {
            wish.normalize_or_zero()
        };
        let updown = if keys.5 {
            1.0
        } else if keys.6 {
            -1.0
        } else {
            0.0
        };
        let n = ((dt / (1.0 / 120.0)).ceil() as usize).clamp(1, 8);
        for k in 0..n {
            p.step(dt / n as f32, wish, keys.4 && k == 0, mods.shift, updown);
        }
        let eye = p.pos + Vec3::Y * EYE;
        let q = Quat::from_euler(glam::EulerRot::YXZ, p.yaw, p.pitch, 0.0);
        self.cam.view = ViewName::Persp;
        self.cam.look_through(Mat4::from_rotation_translation(q, eye), 75.0);
        let (fly, ground, pos) = (p.fly, p.ground, p.pos);
        let px = ((rect.width() * ppp) as u32, (rect.height() * ppp) as u32);
        let none = HelperGeo::default();
        let fp = render::FrameParams {
            scene,
            shared: &*cx.shared,
            cam: &self.cam,
            px,
            view: &self.view,
            sel: &Sel::default(),
            work_y: self.work_y,
            hover: render::Hover::default(),
            transient: &none,
        };
        let tex = self.r.render(&fp);
        let painter = ui.painter_at(rect);
        if let Some(t) = tex {
            painter.image(t, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
        }
        let c = rect.center();
        for (a, b) in [
            (vec2(-7.0, 0.0), vec2(-3.0, 0.0)),
            (vec2(3.0, 0.0), vec2(7.0, 0.0)),
            (vec2(0.0, -7.0), vec2(0.0, -3.0)),
            (vec2(0.0, 3.0), vec2(0.0, 7.0)),
        ] {
            painter.line_segment([c + a, c + b], egui::Stroke::new(2.0, crate::theme::a(crate::theme::TEXT, 200)));
        }
        let grabbed = self.lv.play.as_ref().is_some_and(|p| p.grabbed);
        let help = format!(
            "PLAYING  ·  WASD move  ·  Space jump  ·  Shift run  ·  F fly{}  ·  R restart  ·  Esc stop{}",
            if fly { " (on: Space up, C down)" } else { "" },
            if grabbed { "" } else { "  ·  click to capture the mouse" }
        );
        let gal = painter.layout_no_wrap(help, egui::FontId::proportional(crate::theme::text::BODY), crate::theme::TEXT);
        let at = rect.center_top() + vec2(-gal.size().x * 0.5, 10.0);
        painter.rect_filled(Rect::from_min_size(at, gal.size()).expand2(vec2(10.0, 5.0)), 6.0, crate::theme::a(crate::theme::SHADOW, 150));
        painter.galley(at, gal, crate::theme::TEXT);
        painter.text(
            rect.left_bottom() + vec2(10.0, -10.0),
            Align2::LEFT_BOTTOM,
            format!("{:.1}, {:.1}, {:.1}{}", pos.x, pos.y, pos.z, if ground || fly { "" } else { "  (in the air)" }),
            egui::FontId::proportional(crate::theme::text::SMALL),
            crate::theme::a(crate::theme::TEXT, 170),
        );
        ctx.request_repaint();
    }

    pub(super) fn run_in_godot(&mut self, scene: &mut BuildScene, cx: &mut TabCtx) {
        let Some(dir) = scene.godot_dir.clone().filter(|d| d.is_dir()) else {
            crate::modules::notify_brief("Export to Godot once first (Export > bundle into your Godot project), then Run in Godot");
            return;
        };
        let Some(root) = crate::project::godot::godot_root(&dir) else {
            crate::modules::notify_brief(format!("{} is not inside a Godot project (no project.godot above it)", dir.display()));
            return;
        };
        // Stock Godot cannot open a Kiln game: it only reads project.godot.
        if crate::project::godot::is_game(&root) {
            crate::modules::notify_brief("This is a Kiln game: open it in Forge and press Play");
            return;
        }
        let Some(exe) = godot_exe() else {
            crate::ui::files::pick("godot_exe", || crate::ui::files::Dialog::new().set_title("Where is the Godot program?"));
            crate::modules::notify_brief("Godot not found: pick the Godot program");
            return;
        };
        if let Err(e) = super::panels::write_bundle(scene, cx.shared, &dir) {
            crate::modules::notify_brief(format!("Export failed: {e}"));
            return;
        }
        let res = crate::export::res_path(&dir);
        let res = {
            let r = res.trim_end_matches('/');
            if r == "res:" { "res:/".to_string() } else { r.to_string() }
        };
        let base = glb::slug(&scene.name);
        let spawn = scene
            .objects
            .iter()
            .enumerate()
            .find(|(_, o)| o.kind == ObjKind::Spawn)
            .map(|(i, _)| scene.world_matrices()[i])
            .unwrap_or_else(|| {
                let e = self.cam.eye();
                Mat4::from_translation(e - Vec3::Y * EYE)
            });
        let (_, q, t) = spawn.to_scale_rotation_translation();
        let d = q * -Vec3::Z;
        let yaw = (-d.x).atan2(-d.z);
        let play = format!(
            "[gd_scene load_steps=4 format=3]\n\n[ext_resource type=\"PackedScene\" path=\"{res}/{base}.tscn\" id=\"1\"]\n[ext_resource type=\"Script\" path=\"res://addons/kiln_player_3d/kiln_player_3d.gd\" id=\"2\"]\n\n[sub_resource type=\"CapsuleShape3D\" id=\"cap\"]\nradius = {R}\nheight = {H}\n\n[node name=\"{base}_play\" type=\"Node3D\"]\n\n[node name=\"Level\" parent=\".\" instance=ExtResource(\"1\")]\n\n[node name=\"Player\" type=\"CharacterBody3D\" parent=\".\"]\ntransform = Transform3D({}, 0, {}, 0, 1, 0, {}, 0, {}, {}, {}, {})\nscript = ExtResource(\"2\")\n\n[node name=\"Shape\" type=\"CollisionShape3D\" parent=\"Player\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, {}, 0)\nshape = SubResource(\"cap\")\n\n[node name=\"Camera\" type=\"Camera3D\" parent=\"Player\"]\ntransform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0, {EYE}, 0)\ncurrent = true\nfov = 75.0\n",
            yaw.cos(),
            yaw.sin(),
            -yaw.sin(),
            yaw.cos(),
            t.x,
            t.y + 0.05,
            t.z,
            H * 0.5
        );
        let files = vec![(format!("{base}_play.tscn"), play.into_bytes())];
        // The player comes from the 3D player package, at the game's root.
        let package: Vec<(String, Vec<u8>)> = crate::project::packages::package("player_3d").map_or_else(Vec::new, |p| p.game_files(""));
        if let Err(e) = glb::write_files(&dir, &files).and_then(|_| glb::write_files(&root, &package)) {
            crate::modules::notify_brief(format!("Could not write the player scene: {e}"));
            return;
        }
        let scene_res = format!("{res}/{base}_play.tscn");
        match crate::quiet_command::quiet_command(&exe)
            .arg("--path")
            .arg(&root)
            .arg(&scene_res)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(_) => crate::modules::notify_brief(format!("Opening {scene_res} in Godot (the first start imports the files)")),
            Err(e) => crate::modules::notify_brief(format!("Could not start Godot: {e}")),
        }
    }
}

/// A Godot editor to open the scene in: KILN_GODOT, then the user's own Godot. Not `platform::engine`: this is about
/// the user's editor, not Kiln's engine.
pub fn godot_exe() -> Option<std::path::PathBuf> {
    if let Ok(p) = std::env::var("KILN_GODOT") {
        let p = std::path::PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    if let Some(p) = crate::shell::data_dir(false)
        .and_then(|d| std::fs::read_to_string(d.join("godot_path.txt")).ok())
        .map(|s| std::path::PathBuf::from(s.trim()))
        .filter(|p| p.exists())
    {
        return Some(p);
    }
    let names: &[&str] = if cfg!(windows) { &["godot.exe", "Godot.exe", "godot4.exe"] } else { &["godot4", "godot", "Godot", "godot-4"] };
    let path = std::env::var_os("PATH")?;
    for d in std::env::split_paths(&path) {
        for n in names {
            let p = d.join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    for p in ["/Applications/Godot.app/Contents/MacOS/Godot", "/usr/local/bin/godot", "/opt/godot/godot"] {
        let p = std::path::PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    None
}
pub fn remember_godot(p: &std::path::Path) {
    if let Some(d) = crate::shell::data_dir(false) {
        let _ = std::fs::write(d.join("godot_path.txt"), p.display().to_string());
    }
}
