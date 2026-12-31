//! The 3D view: its camera, drawing the scene, and what is under the mouse. All places in it are in points from its top
//! left corner.
use super::{
    aim::{self, Area, Sight},
    paintings::Paintings,
    scene::{Look, Seen},
    select::open_objects,
};
use crate::{
    gfx::gfx3d::{
        camera::{Cam, ViewName},
        environment::Env,
        grab::Eye,
        lines::HelperGeo,
        mesh::{choice::Element, draft::Made, edit::knife},
        pick::{PickHit, Picker, ray_plane},
        render::{Frame, Hover, PickKind, Renderer, take_warnings},
        view::ViewOpts,
        viewcube,
    },
    gpu::Gpu,
    modules::{
        model::doc::{
            Id, Kind,
            steps::Results,
            work::{Selection, State},
        },
        notify_brief,
    },
    theme,
    ui::touchpad::Scroll,
};
use eframe::{
    egui::{self, PointerButton, Pos2, Rect, pos2, vec2},
    egui_wgpu,
};
use glam::{Vec2, Vec3};
use std::collections::BTreeSet;

/// How near to a point or an edge a click still takes it, in points.
const NEAR_POINT: f32 = 12.0;
const NEAR_EDGE: f32 = 9.0;
/// What one point of a drag is worth when it zooms.
const DRAG_ZOOM: f32 = 2.5;
/// How far a place may lie behind the surface and still count as on it, as a share of the way to the eye or, without
/// perspective, of the height of the view.
const ON_SURFACE: f32 = 1e-3;
/// Where looking starts in a view without perspective, in metres.
const FAR: f32 = 1000.0;
/// The room for the view cube in the corner.
const CUBE: egui::Vec2 = vec2(104.0, 104.0);

pub struct View {
    renderer: Renderer,
    picker: Picker<Id>,
    pub cam: Cam,
    pub options: ViewOpts,
    pub look: Look,
    env: Env,
    /// The piece under the mouse.
    pub hover: Hover,
    /// The meshes with their modifiers done, as of the last picture.
    pub results: Results,
    pub paintings: Paintings,
    /// What was selected at the last picture, and a number that changes with it.
    marked: (Selection, u64),
    pub rect: Rect,
    px_per_point: f32,
}

impl View {
    pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> View {
        let mut env = Env::default();
        env.fog.on = false;
        View {
            renderer: Renderer::new(gpu, rs),
            picker: Picker::default(),
            cam: Cam::default(),
            // Edges behind the surface show only with X-ray.
            options: ViewOpts { xray: false, side_light: true, ..Default::default() },
            look: Look::default(),
            env,
            hover: Hover::default(),
            results: Results::default(),
            paintings: Paintings::default(),
            marked: Default::default(),
            rect: Rect::from_min_size(Pos2::ZERO, vec2(1.0, 1.0)),
            px_per_point: 1.0,
        }
    }
    pub fn size(&self) -> Vec2 {
        Vec2::new(self.rect.width().max(1.0), self.rect.height().max(1.0))
    }
    pub fn eye(&self) -> Eye<'_> {
        Eye { cam: &self.cam, size: self.size() }
    }
    /// Takes a point of the scene to where it is in the picture, for `project_point3`.
    pub fn seen(&self) -> glam::Mat4 {
        let size = self.size();
        // As wide as it is seen, not as wide as it is high.
        glam::Mat4::from_scale(Vec3::new(size.x / size.y, 1.0, 1.0)) * self.cam.view_proj(size.x / size.y)
    }
    pub fn place(&self, p: Pos2) -> Vec2 {
        let p = p - self.rect.min;
        Vec2::new(p.x, p.y)
    }
    pub fn px_per_point(&self) -> f32 {
        self.px_per_point
    }
    /// Its size in pixels.
    pub fn px(&self) -> (u32, u32) {
        let size = self.size() * self.px_per_point;
        (size.x as u32, size.y as u32)
    }

    /// Does the modifiers of what has changed since the last time.
    pub fn finish(&mut self, state: &State) {
        self.results.update(&state.doc, state.edited().map(|(object, _)| object));
    }
    /// Sees whether something else is selected now.
    pub fn mark(&mut self, state: &State) {
        if self.marked.0 != state.selection {
            self.marked = (state.selection.clone(), self.marked.1 + 1);
        }
    }
    /// A number that changes with the selection, as of the last `mark`.
    pub fn marked(&self) -> u64 {
        self.marked.1
    }
    /// Draws the scene over `rect`, with `tool` for the lines of the tool in use. `is_plain`: without what is selected.
    pub fn draw(&mut self, ui: &egui::Ui, rect: Rect, state: &State, tool: &HelperGeo, is_plain: bool) {
        (self.rect, self.px_per_point) = (rect, ui.ctx().pixels_per_point());
        self.mark(state);
        self.options.game = self.look == Look::Lit;
        self.finish(state);
        let px = self.px();
        let scene = Seen::new(state, self.look, &self.env, &self.paintings, &self.results, self.marked.1).plain(is_plain);
        let frame = Frame { scene: &scene, cam: &self.cam, px, view: &self.options, work_y: 0.0, hover: self.hover, transient: tool };
        if let Some(picture) = self.renderer.render(&frame) {
            ui.painter_at(rect).image(picture, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
        }
        take_warnings().into_iter().for_each(notify_brief);
    }
    /// The directions in the corner; a click looks along one.
    pub fn cube(&mut self, ui: &mut egui::Ui) {
        let corner = self.rect.right_top() + vec2(-CUBE.x - theme::size::GAP_M, theme::size::GAP_M);
        let area = Rect::from_min_size(corner, CUBE);
        let turned = self.cam.view_matrix();
        let seen = |axis: Vec3| {
            let to = turned.transform_vector3(axis);
            (to.x, -to.y, -to.z)
        };
        if let Some(axis) = viewcube::draw(ui, area, &seen) {
            self.look_along(-axis);
        }
    }
    /// Looks along the axis that is nearest to a way.
    pub fn look_along(&mut self, way: Vec3) {
        let names = [ViewName::Right, ViewName::Left, ViewName::Top, ViewName::Bottom, ViewName::Front, ViewName::Back];
        // The first of a view's directions points at the eye.
        let along = |name: &ViewName| -name.basis().0.dot(way);
        if let Some(name) = names.into_iter().max_by(|a, b| along(a).total_cmp(&along(b))) {
            self.cam.set_view(name);
        }
    }
    /// Turns, moves and zooms the view. True while a drag does.
    pub fn steer(&mut self, ctx: &egui::Context, resp: &egui::Response) -> bool {
        let mods = ctx.input(|i| i.modifiers);
        let by = resp.drag_delta();
        let height = self.size().y;
        if resp.hovered() {
            let scroll = Scroll::of(ctx);
            self.cam.zoom(scroll.wheel + (ctx.input(|i| i.zoom_delta()).ln() * 1000.0));
            match scroll.pan {
                pan if pan == egui::Vec2::ZERO => {}
                pan if mods.shift => self.cam.pan(pan.x, pan.y, height),
                pan => self.turn(pan),
            }
        }
        let middle = resp.dragged_by(PointerButton::Middle);
        match () {
            _ if middle && mods.shift => self.cam.pan(by.x, by.y, height),
            _ if middle && mods.command => self.cam.zoom(-by.y * DRAG_ZOOM),
            _ if middle || resp.dragged_by(PointerButton::Secondary) => self.turn(by),
            _ => return false,
        }
        true
    }
    fn turn(&mut self, by: egui::Vec2) {
        if self.cam.view != ViewName::Persp {
            self.cam.dist = self.cam.ortho / (self.cam.fov * 0.5).tan();
            self.cam.free();
        }
        self.cam.orbit(by.x, by.y);
    }
    /// Brings a box into view, from the direction it is looked at now.
    pub fn frame(&mut self, bounds: Option<(Vec3, Vec3)>) {
        let (low, high) = bounds.unwrap_or((Vec3::splat(-1.0), Vec3::ONE));
        let reach = ((high - low).length() / 2.0).max(0.05) * 1.2;
        self.cam.target = (low + high) / 2.0;
        self.cam.ortho = reach;
        self.cam.dist = reach / (self.cam.fov * 0.5).sin();
        self.cam.through = None;
    }
    /// What a place in the view stands for: the surface there, or else the ground, or else as far away as the middle of
    /// the view.
    pub fn place_in_scene(&mut self, state: &State, at: Vec2) -> Vec3 {
        if let Some(hit) = self.object_at(state, at).filter(|h| h.face.is_some()) {
            return hit.point;
        }
        let ray = self.eye().ray(at);
        let ground = ray_plane(ray, Vec3::ZERO, Vec3::Y).filter(|p| p.distance(self.cam.target) < self.cam.dist * 20.0);
        ground.or_else(|| ray_plane(ray, self.cam.target, self.cam.forward())).unwrap_or(self.cam.target)
    }

    /// The object that a click at a place takes.
    pub fn object_at(&mut self, state: &State, at: Vec2) -> Option<PickHit<Id>> {
        let ray = self.eye().ray(at);
        self.picker.look_through(&self.cam, self.rect.height());
        let open: BTreeSet<Id> = open_objects(state).into_iter().collect();
        let objects = state.doc.objects();
        let full: BTreeSet<Id> =
            open.iter().copied().filter(|id| self.results.body_of(&state.doc, *id).is_some_and(|b| b.mesh.bounds().is_some())).collect();
        let scene = Seen::new(state, self.look, &self.env, &self.paintings, &self.results, 0);
        let mesh = |i: usize| full.contains(&objects[i].id);
        self.picker.pick_select(&scene, ray, &mesh, &|i| objects[i].kind == Kind::Empty && open.contains(&objects[i].id))
    }
    /// The point, edge or face of the edited mesh at a place.
    pub fn piece_at(&mut self, state: &State, at: Vec2, kind: Element) -> Option<u32> {
        let (object, _) = state.edited()?;
        let i = state.doc.objects().iter().position(|o| o.id == object)?;
        let scene = Seen::new(state, self.look, &self.env, &self.paintings, &self.results, 0);
        let (kind, near) = match kind {
            Element::Point => (PickKind::Vert, NEAR_POINT),
            Element::Edge => (PickKind::Edge, NEAR_EDGE),
            Element::Face => {
                self.picker.look_through(&self.cam, self.rect.height());
                let ray = self.eye().ray(at);
                return self.picker.pick_one(&scene, i, ray)?.face;
            }
        };
        let (px, k) = (self.px(), self.px_per_point);
        self.renderer.pick_element(&scene, i, state.doc.world(object), kind, &self.cam, px, at * k, near * k, self.options.xray)
    }
    /// Shows which piece a click would take.
    pub fn hover_at(&mut self, state: &State, at: Option<Vec2>, kind: Element) {
        let piece = at.and_then(|at| self.piece_at(state, at, kind));
        let edge = |e: u32| state.edited().and_then(|(_, m)| state.doc.body(m)?.mesh.edges().get(e as usize).copied());
        self.hover = match kind {
            Element::Point => Hover { vert: piece, ..Default::default() },
            Element::Edge => Hover { edge: piece.and_then(edge), ..Default::default() },
            Element::Face => Hover { face: piece, ..Default::default() },
        };
    }

    /// Whether nothing of the edited mesh stands before a place on it.
    fn is_open(&self, state: &State) -> Option<impl Fn(Vec3) -> bool + Sync + use<>> {
        let (object, mesh) = state.edited()?;
        let bvh = state.doc.body(mesh)?.mesh.pick_surface();
        let world = state.doc.world(object);
        let (back, eye, ahead) = (world.inverse(), self.cam.eye(), self.cam.forward());
        let height = self.cam.is_ortho().then(|| self.cam.half_height());
        Some(move |p: Vec3| {
            let there = world.transform_point3(p);
            let from = if height.is_some() { there - ahead * FAR } else { eye };
            let nearly = 1.0 - ON_SURFACE * height.map_or(1.0, |h| h / FAR);
            let from = back.transform_point3(from);
            bvh.raycast(from, p - from, nearly).is_none()
        })
    }
    /// Whether what is behind a surface can be taken too.
    pub fn sees_through(&self) -> bool {
        self.options.xray || self.look == Look::Wire
    }
    /// What an area takes of the edited mesh: with X-ray also what is behind the surface.
    pub fn pieces_in(&self, state: &State, area: Area) -> BTreeSet<u32> {
        let Some((object, mesh)) = state.edited() else { return BTreeSet::new() };
        let Some(body) = state.doc.body(mesh) else { return BTreeSet::new() };
        let sight = Sight::new(self.eye(), state.doc.world(object));
        let kind = state.selection.element();
        match self.is_open(state).filter(|_| !self.sees_through()) {
            Some(open) => aim::pieces_in(&body.mesh, kind, sight, area, &open),
            None => aim::pieces_in(&body.mesh, kind, sight, area, &|_| true),
        }
    }
    pub fn objects_in(&self, state: &State, area: Area) -> Vec<Id> {
        let results = &self.results;
        aim::objects_in(state, &open_objects(state), &|id| results.body_of(&state.doc, id), self.eye(), area)
    }
    /// The edited mesh cut along a line over the view; None when it cuts nothing.
    pub fn knife(&self, state: &State, line: &[Vec2]) -> Option<Made> {
        let (object, id) = state.edited()?;
        let mesh = &state.doc.body(id)?.mesh;
        let world = state.doc.world(object);
        let (sight, back, eye) = (Sight::new(self.eye(), world), world.inverse(), self.eye());
        let ray = |at: Vec2| {
            let (o, d) = eye.ray(at);
            (back.transform_point3(o), back.transform_vector3(d))
        };
        let through = self.sees_through();
        let bvh = mesh.pick_surface();
        let open = |face: u32, at: Vec2| {
            let (o, d) = ray(at);
            through || bvh.raycast(o, d, f32::INFINITY).is_none_or(|hit| hit.face == face)
        };
        mesh.knife(line, &knife::Look { seen: &|p| sight.seen(p), ray: &ray, open: &open })
    }
    pub fn mode_words(&self) -> &'static str {
        match self.cam.view {
            ViewName::Persp if self.cam.flat => "Orthographic",
            view => view.label(),
        }
    }
    /// The size of one point of the view at a place in the scene, in metres.
    pub fn point_size(&self, p: Vec3) -> f32 {
        self.cam.pixel_scale(p, self.size().y)
    }
}
