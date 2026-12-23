use super::uv_tools;
use super::*;
use crate::ui::canvas2d::{Anchor, View2D};
use egui::{Pos2, Rect, pos2, vec2};

pub type Corner = (usize, usize);
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Grain {
    #[default]
    Point,
    Edge,
    Face,
    Island,
}

pub struct UvState {
    pub grain: Grain,
    pub sync: bool,
    pub live: bool,
    pub stretch: bool,
    pub cursor: [f32; 2],
    pub at_cursor: bool,
    pub active: Option<usize>,
    synced: u64,
    /// Whether the panel is on screen.
    pub shown: bool,
    pub sel: HashSet<Corner>,
    /// Where the layout is drawn, its texture as big as `size`.
    pub view: View2D,
    /// What the view was last fitted to: the panel's size, the texture's and the object. None once the user has moved
    /// or zoomed the view, which then stays as it is.
    pub(super) fitted: Option<(egui::Vec2, (u32, u32), ObjId)>,
    /// How many faces are laid out.
    pub faces: usize,
    /// The size of their texture.
    pub size: (u32, u32),
    /// The layout's place on screen; nothing while it does not show.
    pub canvas: Rect,
    pub(super) drag: Option<(Pos2, Vec<(Corner, [f32; 2])>)>,
    pub(super) boxing: Option<Pos2>,
    pub(super) dragged: bool,
    pub pixel_snap: bool,
    pub(super) tex: Option<(u32, u32, egui::TextureHandle)>,
    pub modal: Option<UvModal>,
}
impl Default for UvState {
    fn default() -> Self {
        UvState {
            grain: Grain::Point,
            sync: false,
            live: false,
            stretch: false,
            cursor: [0.5, 0.5],
            at_cursor: false,
            active: None,
            synced: 0,
            shown: false,
            sel: HashSet::new(),
            view: View2D { fit_pending: true, ..View2D::new(Anchor::Center, 1.0, 0.01, 256.0) },
            fitted: None,
            faces: 0,
            size: (64, 64),
            canvas: Rect::NOTHING,
            drag: None,
            boxing: None,
            dragged: false,
            pixel_snap: true,
            tex: None,
            modal: None,
        }
    }
}

#[derive(Clone)]
pub struct UvModal {
    pub kind: GizmoMode,
    pub from: Pos2,
    pub start: Vec<(Corner, [f32; 2])>,
    pub axis: Option<usize>,
    pub typed: String,
    pub about: Option<[f32; 2]>,
}

pub fn transformed(modal: &UvModal, moved: [f32; 2], turned: f32, grown: f32, size: (u32, u32)) -> Vec<(Corner, [f32; 2])> {
    let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
    let n = modal.start.len().max(1) as f32;
    let middle = modal.about.unwrap_or_else(|| modal.start.iter().fold([0.0f32; 2], |a, c| [a[0] + c.1[0] / n, a[1] + c.1[1] / n]));
    let typed = super::xform::typed_value(&modal.typed);
    modal
        .start
        .iter()
        .map(|(corner, u)| {
            let next = match modal.kind {
                GizmoMode::Translate => {
                    let mut d = moved;
                    if let Some(v) = typed {
                        d = match modal.axis {
                            Some(1) => [0.0, v],
                            _ => [v, 0.0],
                        };
                    }
                    if let Some(a) = modal.axis {
                        d[1 - a] = 0.0;
                    }
                    [u[0] + d[0], u[1] + d[1]]
                }
                GizmoMode::Rotate => {
                    let angle = typed.map_or(turned, f32::to_radians);
                    let (s, c) = angle.sin_cos();
                    let d = [(u[0] - middle[0]) * w, (u[1] - middle[1]) * h];
                    [middle[0] + (d[0] * c - d[1] * s) / w, middle[1] + (d[0] * s + d[1] * c) / h]
                }
                GizmoMode::Scale => {
                    let by = typed.unwrap_or(grown);
                    let each = match modal.axis {
                        Some(0) => [by, 1.0],
                        Some(1) => [1.0, by],
                        _ => [by, by],
                    };
                    [middle[0] + (u[0] - middle[0]) * each[0], middle[1] + (u[1] - middle[1]) * each[1]]
                }
            };
            (*corner, next)
        })
        .collect()
}

pub(super) fn shown(o: &Object, sel: &Sel, sync: bool) -> Vec<usize> {
    if !sync && sel.mode == Mode::Face && !sel.faces.is_empty() {
        let mut v: Vec<usize> = sel.faces.iter().copied().filter(|f| *f < o.mesh.faces.len()).collect();
        v.sort_unstable();
        v
    } else {
        (0..o.mesh.faces.len()).collect()
    }
}
pub fn bake_auto(m: &mut emesh::EMesh, scl: [f32; 3], world: Option<&glam::Mat4>, faces: &[usize], size: (u32, u32), texel: f32) {
    for &i in faces {
        if m.faces[i].tx.auto {
            let f = m.faces[i].clone();
            let uv = emesh::project_face_w(m, &f, scl, world, size.0, size.1, texel);
            let g = &mut m.faces[i];
            g.uv = uv;
            g.tx = emesh::Tx { auto: false, ..Default::default() };
        }
    }
}
pub(super) fn bounds(uvs: impl Iterator<Item = [f32; 2]>) -> ([f32; 2], [f32; 2]) {
    uvs.fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), u| ([a[0].min(u[0]), a[1].min(u[1])], [b[0].max(u[0]), b[1].max(u[1])]))
}
pub fn project_view(m: &mut emesh::EMesh, faces: &[usize], right: Vec3, up: Vec3) {
    let raw: Vec<Vec<[f32; 2]>> = faces
        .iter()
        .map(|i| {
            m.faces[*i]
                .v
                .iter()
                .map(|v| {
                    let p = emesh::v3(m.verts[*v as usize]);
                    [p.dot(right), p.dot(up)]
                })
                .collect()
        })
        .collect();
    let (a, b) = bounds(raw.iter().flatten().copied());
    let s = 1.0 / (b[0] - a[0]).max(b[1] - a[1]).max(1e-6);
    for (i, uv) in faces.iter().zip(raw) {
        let f = &mut m.faces[*i];
        f.uv = uv.iter().map(|u| [(u[0] - a[0]) * s, (u[1] - a[1]) * s]).collect();
        f.tx.auto = false;
    }
}
pub fn unwrap_grid(m: &mut emesh::EMesh, faces: &[usize], padding: f32) {
    let n = faces.len().max(1);
    let cols = (n as f32).sqrt().ceil() as usize;
    let rows = n.div_ceil(cols);
    let (cw, ch) = (1.0 / cols as f32, 1.0 / rows as f32);
    for (k, &i) in faces.iter().enumerate() {
        let f = &m.faces[i];
        let nrm = m.face_normal(f).normalize_or_zero();
        let l = f.v.len();
        if l < 3 || nrm == Vec3::ZERO {
            continue;
        }
        let p0 = emesh::v3(m.verts[f.v[0] as usize]);
        let edges: Vec<Vec3> =
            (0..l).map(|e| emesh::v3(m.verts[f.v[(e + 1) % l] as usize]) - emesh::v3(m.verts[f.v[e] as usize])).collect();
        let longest = edges.iter().map(|e| e.length_squared()).fold(0.0f32, f32::max);
        // Several edges can tie for longest (a square); take the most horizontal one, pointing right, so pictures stay upright.
        let u = edges
            .iter()
            .filter(|e| e.length_squared() >= longest * 0.9999)
            .map(|e| e.normalize_or_zero())
            .max_by(|a, b| a.x.abs().total_cmp(&b.x.abs()))
            .unwrap();
        let u = if u.x < 0.0 || (u.x == 0.0 && u.z < 0.0) { -u } else { u };
        let w = nrm.cross(u);
        let raw: Vec<[f32; 2]> =
            f.v.iter()
                .map(|v| {
                    let d = emesh::v3(m.verts[*v as usize]) - p0;
                    [d.dot(u), d.dot(w)]
                })
                .collect();
        let (a, b) = bounds(raw.iter().copied());
        let s = ((cw - padding * 2.0) / (b[0] - a[0]).max(1e-6)).min((ch - padding * 2.0) / (b[1] - a[1]).max(1e-6));
        let (ox, oy) = ((k % cols) as f32 * cw + padding, (k / cols) as f32 * ch + padding);
        let g = &mut m.faces[i];
        g.uv = raw.iter().map(|r| [ox + (r[0] - a[0]) * s, oy + (r[1] - a[1]) * s]).collect();
        g.tx.auto = false;
    }
}
/// Cylinder (kind 0) or sphere (kind 1) projection round the Y axis for the given faces.
pub fn project_round(m: &mut emesh::EMesh, faces: &[usize], kind: u8) {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for &fi in faces {
        for v in &m.faces[fi].v {
            let y = m.verts[*v as usize][1];
            lo = lo.min(y);
            hi = hi.max(y);
        }
    }
    let span = (hi - lo).max(1e-5);
    for &fi in faces {
        let vs = m.faces[fi].v.clone();
        let mut uv: Vec<[f32; 2]> = vs
            .iter()
            .map(|v| {
                let p = Vec3::from(m.verts[*v as usize]);
                let u = p.x.atan2(p.z) / std::f32::consts::TAU + 0.5;
                let vv = if kind == 0 {
                    (p.y - lo) / span
                } else {
                    1.0 - (p.y / p.length().max(1e-6)).clamp(-1.0, 1.0).acos() / std::f32::consts::PI
                };
                [u, vv]
            })
            .collect();
        if let Some(first) = uv.first().map(|u| u[0]) {
            for u in uv.iter_mut() {
                if u[0] - first > 0.5 {
                    u[0] -= 1.0;
                } else if first - u[0] > 0.5 {
                    u[0] += 1.0;
                }
            }
        }
        let f = &mut m.faces[fi];
        f.uv = uv;
        f.tx.auto = false;
    }
}
pub fn share_mirrored(m: &mut emesh::EMesh, faces: &[usize]) -> usize {
    let mut n = 0;
    for &i in faces {
        if m.face_center(&m.faces[i]).x >= -1e-4 {
            continue;
        }
        let one: HashSet<usize> = [i].into();
        let Some(&src) = meshtools::mirror_faces(m, &one).iter().next() else { continue };
        let (a, b) = (m.faces[i].clone(), m.faces[src].clone());
        let uv: Option<Vec<[f32; 2]>> =
            a.v.iter()
                .map(|v| {
                    let p = emesh::v3(m.verts[*v as usize]);
                    b.v.iter()
                        .position(|w| {
                            let q = emesh::v3(m.verts[*w as usize]);
                            (q - Vec3::new(-p.x, p.y, p.z)).length() < 0.002
                        })
                        .map(|k| b.uv[k])
                })
                .collect();
        if let Some(uv) = uv {
            let g = &mut m.faces[i];
            g.uv = uv;
            g.tx.auto = false;
            n += 1;
        }
    }
    n
}
fn welded(m: &emesh::EMesh, faces: &[usize], c: Corner) -> Vec<Corner> {
    let (v, uv) = (m.faces[c.0].v[c.1], m.faces[c.0].uv[c.1]);
    let mut out = vec![];
    for &i in faces {
        let f = &m.faces[i];
        for k in 0..f.v.len() {
            if f.v[k] == v && (f.uv[k][0] - uv[0]).abs() < 1e-5 && (f.uv[k][1] - uv[1]).abs() < 1e-5 {
                out.push((i, k));
            }
        }
    }
    out
}
pub(super) fn point_in(p: Pos2, poly: &[Pos2]) -> bool {
    crate::geom::inside_polygon([p.x, p.y], poly.iter().map(|q| [q.x, q.y]))
}
pub fn layout_png(m: &emesh::EMesh, faces: &[usize], w: u32, h: u32) -> Vec<u8> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    for &i in faces {
        let f = &m.faces[i];
        let l = f.v.len();
        for k in 0..l {
            let (a, b) = (f.uv[k], f.uv[(k + 1) % l]);
            // Scaled to the last pixel, so edges on the UV border (u = 1, v = 0) stay inside the image.
            let (sw, sh) = (w.saturating_sub(1) as f32, h.saturating_sub(1) as f32);
            let (x0, y0, x1, y1) = (a[0] * sw, (1.0 - a[1]) * sh, b[0] * sw, (1.0 - b[1]) * sh);
            let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0) as u32;
            for s in 0..=n {
                let t = s as f32 / n as f32;
                let (x, y) = ((x0 + (x1 - x0) * t) as i64, (y0 + (y1 - y0) * t) as i64);
                if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                    let p = ((y as u32 * w + x as u32) * 4) as usize;
                    px[p..p + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
    }
    crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).unwrap_or_default()
}

pub fn pick_corners(
    m: &emesh::EMesh,
    faces: &[usize],
    grain: Grain,
    at: Pos2,
    near: Option<Corner>,
    over: Option<usize>,
    polys: &[Vec<Pos2>],
) -> Vec<Corner> {
    let whole = |f: usize| (0..m.faces[f].v.len()).map(move |k| (f, k));
    let under = near.map(|c| c.0).or(over);
    match grain {
        Grain::Face => under.map_or_else(Vec::new, |f| whole(f).collect()),
        Grain::Island => under.map_or_else(Vec::new, |f| {
            super::unwrap::uv_islands(m, faces)
                .into_iter()
                .find(|i| i.contains(&f))
                .unwrap_or_default()
                .into_iter()
                .flat_map(whole)
                .collect()
        }),
        Grain::Edge => {
            let mut best: Option<(f32, Corner, Corner)> = None;
            for (n, &f) in faces.iter().enumerate() {
                let l = polys[n].len();
                for k in 0..l {
                    let (a, b) = (polys[n][k], polys[n][(k + 1) % l]);
                    let d = crate::geom::segment_distance([at.x, at.y], [a.x, a.y], [b.x, b.y]);
                    if d < 8.0 && best.is_none_or(|x| d < x.0) {
                        best = Some((d, (f, k), (f, (k + 1) % l)));
                    }
                }
            }
            match best {
                Some((_, a, b)) => {
                    let mut out = welded(m, faces, a);
                    out.extend(welded(m, faces, b));
                    out
                }
                None => over.map_or_else(Vec::new, |f| whole(f).collect()),
            }
        }
        Grain::Point => match (near, over) {
            (Some(c), _) => welded(m, faces, c),
            (_, Some(f)) => whole(f).collect(),
            _ => vec![],
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UvOp {
    Cube,
    ByAngle,
    Follow,
    Reset,
    Stitch,
    Weld,
    AlignX,
    AlignY,
    Straighten,
    Pin,
    Unpin,
    Relax,
    ToCursor,
    CursorToSelected,
}

impl BuildTab {
    pub(super) fn uv_do(&mut self, scene: &mut BuildScene, id: ObjId, faces: &[usize], size: (u32, u32), op: UvOp) {
        let picked: HashSet<Corner> = self.uv.sel.clone();
        let needs = !matches!(op, UvOp::Cube | UvOp::ByAngle | UvOp::Follow | UvOp::Reset | UvOp::Relax);
        if needs && picked.is_empty() {
            crate::modules::notify_brief("Select something in the layout first");
            return;
        }
        let texel = scene.texel;
        let world = scene.world_of(id);
        let cursor = self.uv.cursor;
        let active = self.uv.active;
        if op == UvOp::CursorToSelected {
            let Some(o) = scene.obj(id) else { return };
            let points: Vec<[f32; 2]> = picked.iter().filter_map(|c| o.mesh.faces.get(c.0).and_then(|f| f.uv.get(c.1)).copied()).collect();
            if !points.is_empty() {
                let n = points.len() as f32;
                self.uv.cursor = points.iter().fold([0.0, 0.0], |a, u| [a[0] + u[0] / n, a[1] + u[1] / n]);
            }
            return;
        }
        let Some(o) = scene.obj_mut(id) else { return };
        let scale = o.scl;
        let m = o.mesh_mut();
        bake_auto(m, scale, Some(&world), faces, size, texel);
        let valid: HashSet<Corner> = picked.into_iter().filter(|c| c.0 < m.faces.len() && c.1 < m.faces[c.0].uv.len()).collect();
        let said: Result<Option<String>, &str> = match op {
            UvOp::Cube => {
                uv_tools::cube_project(m, faces);
                Ok(None)
            }
            UvOp::ByAngle => {
                Ok(Some(format!("{} island(s), split where faces turn more than 66° or at seams", uv_tools::by_angle(m, faces, 66.0))))
            }
            UvOp::Reset => {
                uv_tools::reset(m, faces);
                Ok(None)
            }
            UvOp::Follow => {
                let first = active.filter(|f| faces.contains(f)).or_else(|| faces.first().copied()).unwrap_or(0);
                uv_tools::follow_active(m, faces, first).map(|n| Some(format!("{n} quads follow the active one")))
            }
            UvOp::Stitch => uv_tools::stitch(m, faces, &valid).map(|n| Some(format!("Stitched {n} island(s)"))),
            UvOp::Weld => Ok(Some(format!("Welded {} point(s)", uv_tools::weld(m, &valid)))),
            UvOp::AlignX => {
                uv_tools::align(m, &valid, 0, 1);
                Ok(None)
            }
            UvOp::AlignY => {
                uv_tools::align(m, &valid, 1, 1);
                Ok(None)
            }
            UvOp::Straighten => {
                uv_tools::straighten(m, &valid);
                Ok(None)
            }
            UvOp::Pin => Ok(Some(format!("Pinned {} point(s)", uv_tools::pin(m, &valid, true)))),
            UvOp::Unpin => Ok(Some(format!("Unpinned {} point(s)", uv_tools::pin(m, &valid, false)))),
            UvOp::Relax => Ok(Some(format!("Relaxed {} point(s)", uv_tools::relax(m, faces, &valid, 200)))),
            UvOp::ToCursor => {
                let n = valid.len().max(1) as f32;
                let middle = valid.iter().fold([0.0f32; 2], |a, c| {
                    let u = m.faces[c.0].uv[c.1];
                    [a[0] + u[0] / n, a[1] + u[1] / n]
                });
                for c in &valid {
                    let u = &mut m.faces[c.0].uv[c.1];
                    *u = [u[0] + cursor[0] - middle[0], u[1] + cursor[1] - middle[1]];
                }
                Ok(None)
            }
            UvOp::CursorToSelected => Ok(None),
        };
        match said {
            Err(why) => {
                crate::modules::notify_brief(why);
                self.key = (scene.sgen, scene.xgen);
            }
            Ok(note) => {
                scene.touch();
                self.commit(scene, "edit UV layout");
                self.picker.invalidate();
                if let Some(n) = note {
                    crate::modules::notify_brief(n);
                }
            }
        }
    }

    pub(super) fn live_unwrap(&mut self, scene: &mut BuildScene, id: ObjId, faces: &[usize]) {
        let Some(o) = scene.obj_mut(id) else { return };
        if !o.mesh.faces.iter().any(|f| f.pins != 0) {
            return;
        }
        if super::unwrap::unwrap(o.mesh_mut(), faces, 0.005).is_ok() {
            scene.touch();
            self.commit(scene, "live unwrap");
        }
    }

    pub(super) fn uv_follow_view(&mut self, scene: &BuildScene, id: ObjId) {
        if self.sel.rev == self.uv.synced || self.sel.mode == Mode::Object {
            return;
        }
        self.uv.synced = self.sel.rev;
        let Some(o) = scene.obj(id) else { return };
        let verts = self.sel.sel_verts(&o.mesh);
        self.uv.sel = o
            .mesh
            .faces
            .iter()
            .enumerate()
            .flat_map(|(f, face)| {
                let all = self.sel.mode == Mode::Face;
                let chosen = &self.sel.faces;
                let verts = &verts;
                face.v
                    .iter()
                    .enumerate()
                    .filter(move |(_, v)| if all { chosen.contains(&f) } else { verts.contains(v) })
                    .map(move |(k, _)| (f, k))
            })
            .collect();
    }

    pub(super) fn uv_push_view(&mut self, scene: &BuildScene, id: ObjId) {
        if self.sel.mode == Mode::Object {
            return;
        }
        let Some(o) = scene.obj(id) else { return };
        let m = &o.mesh;
        let verts: HashSet<u32> = self.uv.sel.iter().filter_map(|c| m.faces.get(c.0).and_then(|f| f.v.get(c.1)).copied()).collect();
        self.sel.clear_sub();
        match self.sel.mode {
            Mode::Face => {
                self.sel.faces = (0..m.faces.len()).filter(|&f| (0..m.faces[f].v.len()).all(|k| self.uv.sel.contains(&(f, k)))).collect()
            }
            Mode::Edge => self.sel.edges = emesh::edges_of_verts(m, &verts),
            _ => self.sel.verts = verts,
        }
        self.sel.touch();
        self.uv.synced = self.sel.rev;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn uv_keys(
        &mut self,
        ui: &mut egui::Ui,
        scene: &mut BuildScene,
        id: ObjId,
        m: &emesh::EMesh,
        faces: &[usize],
        size: (u32, u32),
        ptr: Option<Pos2>,
        near: Option<Corner>,
        over: Option<usize>,
        to: &dyn Fn([f32; 2]) -> Pos2,
        from: &dyn Fn(Pos2) -> [f32; 2],
    ) -> bool {
        if ui.ctx().text_edit_focused() {
            return false;
        }
        let (keys, mods, confirm, give_up): (Vec<egui::Key>, egui::Modifiers, bool, bool) = ui.input(|i| {
            (
                i.events
                    .iter()
                    .filter_map(|e| if let egui::Event::Key { key, pressed: true, repeat: false, .. } = e { Some(*key) } else { None })
                    .collect(),
                i.modifiers,
                i.pointer.primary_pressed(),
                i.pointer.secondary_pressed(),
            )
        });
        if let Some(mut modal) = self.uv.modal.take() {
            let mut done = if confirm {
                Some(true)
            } else if give_up {
                Some(false)
            } else {
                None
            };
            for k in keys {
                match k {
                    egui::Key::Escape => done = Some(false),
                    egui::Key::Enter => done = Some(true),
                    egui::Key::X => modal.axis = if modal.axis == Some(0) { None } else { Some(0) },
                    egui::Key::Y => modal.axis = if modal.axis == Some(1) { None } else { Some(1) },
                    egui::Key::Num0
                    | egui::Key::Num1
                    | egui::Key::Num2
                    | egui::Key::Num3
                    | egui::Key::Num4
                    | egui::Key::Num5
                    | egui::Key::Num6
                    | egui::Key::Num7
                    | egui::Key::Num8
                    | egui::Key::Num9 => modal.typed.push(k.name().chars().last().unwrap_or('0')),
                    egui::Key::Period => super::xform::push_dot(&mut modal.typed),
                    egui::Key::Minus => {
                        if modal.typed.starts_with('-') {
                            modal.typed.remove(0);
                        } else {
                            modal.typed.insert(0, '-');
                        }
                    }
                    egui::Key::Backspace => {
                        modal.typed.pop();
                    }
                    _ => {}
                }
            }
            let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or(modal.from);
            let n = modal.start.len().max(1) as f32;
            let middle =
                to(modal.about.unwrap_or_else(|| modal.start.iter().fold([0.0f32; 2], |a, c| [a[0] + c.1[0] / n, a[1] + c.1[1] / n])));
            let (a, b) = (modal.from - middle, at - middle);
            let mut moved = {
                let (p, q) = (from(modal.from), from(at));
                [q[0] - p[0], q[1] - p[1]]
            };
            if mods.ctrl || mods.command {
                let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
                moved = [(moved[0] * w).round() / w, (moved[1] * h).round() / h];
            }
            let turned = a.y.atan2(a.x) - b.y.atan2(b.x);
            let grown = if a.length() > 1.0 { b.length() / a.length() } else { 1.0 };
            let next = if done == Some(false) { modal.start.clone() } else { transformed(&modal, moved, turned, grown, size) };
            let texel = scene.texel;
            let wmx = scene.world_of(id);
            if let Some(o) = scene.obj_mut(id) {
                let scl = o.scl;
                let mesh = o.mesh_mut();
                bake_auto(mesh, scl, Some(&wmx), faces, size, texel);
                for (c, u) in next {
                    if let Some(slot) = mesh.faces.get_mut(c.0).and_then(|f| f.uv.get_mut(c.1)) {
                        *slot = u;
                    }
                }
                scene.touch();
            }
            match done {
                Some(keep) => {
                    self.painting = false;
                    if keep {
                        self.commit(scene, "transform UV layout");
                    } else {
                        self.key = (scene.sgen, scene.xgen);
                    }
                    self.picker.invalidate();
                }
                None => {
                    self.painting = true;
                    self.uv.modal = Some(modal);
                    ui.ctx().request_repaint();
                }
            }
            if done == Some(true) && self.uv.live {
                self.live_unwrap(scene, id, faces);
            }
            return true;
        }
        let Some(p) = ptr else { return false };
        for k in keys {
            // The layout has no gizmo to pick, so W, E and R start at once. G moves too, as in the 3D view.
            let mode = if k == egui::Key::G { Some(GizmoMode::Translate) } else { gizmo::mode_for_key(k) };
            if let Some(kind) = mode.filter(|_| !mods.ctrl && !mods.command && !mods.alt) {
                let start: Vec<(Corner, [f32; 2])> = self
                    .uv
                    .sel
                    .iter()
                    .filter(|c| c.0 < m.faces.len() && c.1 < m.faces[c.0].uv.len())
                    .map(|c| (*c, m.faces[c.0].uv[c.1]))
                    .collect();
                if start.is_empty() {
                    crate::modules::notify_brief("Select something in the layout first");
                } else {
                    let about = self.uv.at_cursor.then_some(self.uv.cursor);
                    self.uv.modal = Some(UvModal { kind, from: p, start, axis: None, typed: String::new(), about });
                    self.uv.drag = None;
                    self.uv.boxing = None;
                    return true;
                }
                continue;
            }
            match k {
                egui::Key::P if !mods.ctrl && !mods.command => {
                    self.uv_do(scene, id, faces, size, if mods.alt { UvOp::Unpin } else { UvOp::Pin });
                }
                egui::Key::V if !mods.ctrl && !mods.command => {
                    self.uv_do(scene, id, faces, size, UvOp::Stitch);
                }
                egui::Key::M if !mods.ctrl && !mods.command => {
                    self.uv_do(scene, id, faces, size, UvOp::Weld);
                }
                egui::Key::A if !mods.ctrl && !mods.command => {
                    let all: HashSet<Corner> = faces.iter().flat_map(|&f| (0..m.faces[f].uv.len()).map(move |k| (f, k))).collect();
                    if mods.alt || all.iter().all(|c| self.uv.sel.contains(c)) {
                        self.uv.sel.clear();
                    } else {
                        self.uv.sel = all;
                    }
                }
                egui::Key::L if !mods.ctrl && !mods.command => {
                    if let Some(face) = near.map(|c| c.0).or(over) {
                        if !mods.shift {
                            self.uv.sel.clear();
                        }
                        for island in super::unwrap::uv_islands(m, faces) {
                            if island.contains(&face) {
                                for f in island {
                                    for k in 0..m.faces[f].uv.len() {
                                        self.uv.sel.insert((f, k));
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        false
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/uv_editor/tests.rs"]
mod tests;
