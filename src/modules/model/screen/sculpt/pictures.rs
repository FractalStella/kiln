//! A picture of what each brush does: a small piece of clay with one stroke of that brush across it.
use super::{Brush, Clay, Dab, Does, Feel, Kind, Pull, Symmetry, brush};
use crate::{
    gfx::gfx3d::{
        mesh::Mesh,
        pick::{corner_shares, tri_hit},
        transform::PropShape,
    },
    theme,
};
use eframe::egui;
use glam::{Vec2, Vec3};
use std::collections::HashMap;

/// In points; the picture has as many pixels for each.
pub(super) const SIZE: egui::Vec2 = egui::vec2(36.0, 24.0);
const PER_POINT: usize = 2;
/// The points of the clay from one end to the other. It is two wide and lies flat.
const ACROSS: usize = 49;
const DOWN: usize = 33;
const WIDE: f32 = 2.0;
/// The stroke: how long it is, how many dabs it has, and the brush.
const LONG: f32 = 1.3;
const DABS: usize = 14;
const RADIUS: f32 = 0.34;
const ROUGH_STROKES: usize = 4;

#[derive(Default)]
pub(super) struct Pictures(HashMap<Does, egui::TextureHandle>);
impl Pictures {
    pub(super) fn of(&mut self, ctx: &egui::Context, does: Does) -> egui::load::SizedTexture {
        let made = self.0.entry(does).or_insert_with(|| {
            let (w, h) = (SIZE.x as usize * PER_POINT, SIZE.y as usize * PER_POINT);
            crate::ui::texture::upload(ctx, "modelling_sculpt_brush", [w, h], &draw(does, w, h), egui::TextureOptions::LINEAR)
        });
        egui::load::SizedTexture::new(made.id(), SIZE)
    }
}

/// Clay with some hills on it for the brushes that level, smooth or push what is there.
fn sheet(is_rough: bool) -> Mesh {
    let high = WIDE * DOWN as f32 / ACROSS as f32;
    let point = |i: usize| {
        let (x, y) = ((i % ACROSS) as f32 / (ACROSS - 1) as f32 - 0.5, (i / ACROSS) as f32 / (DOWN - 1) as f32 - 0.5);
        let hill = if is_rough { ((x * 21.0).sin() * (y * 15.0).cos()) * 0.09 } else { 0.0 };
        Vec3::new(x * WIDE, -y * high, hill)
    };
    let face = |i: usize| {
        let a = (i / (ACROSS - 1) * ACROSS + i % (ACROSS - 1)) as u32;
        [a, a + ACROSS as u32, a + ACROSS as u32 + 1, a + 1]
    };
    Mesh::new((0..ACROSS * DOWN).map(point).collect(), &[], (0..(ACROSS - 1) * (DOWN - 1)).map(face)).0
}

/// The clay after a stroke.
fn stroked(does: Does) -> Clay {
    use Kind::{ClayThumb, Cloth, Fill, Flatten, Mask, Nudge, Pinch, Relax, Scrape, Smooth, SnakeHook};
    let is_rough = matches!(
        does,
        Does::Dab(Smooth | Flatten | Scrape | Fill | Relax | Pinch | Nudge | ClayThumb) | Does::Pull(Pull::Thumb | Pull::Twist)
    );
    let mut clay = Clay::new(sheet(is_rough));
    let kind = match does {
        Does::Pull(pull) => {
            let from = Vec3::new(-0.2, -0.1, 0.0);
            let hold = clay.hold(pull, from, (RADIUS * 1.5, PropShape::Smooth), &Symmetry::default());
            let way = if pull == Pull::Pose { Vec3::new(0.2, 0.1, 0.5) } else { Vec3::new(0.35, 0.2, 0.2) };
            clay.pull(&hold, way, std::f32::consts::FRAC_PI_2);
            return clay;
        }
        Does::Trim => {
            let slit = |z: f32| [(-0.7, -0.35), (0.6, 0.4), (0.7, 0.3), (-0.6, -0.45)].map(|(x, y)| Vec3::new(x, y, z));
            let whole = sheet(false);
            return Clay::new(whole.trimmed(&slit(1.0), &slit(-1.0), &Symmetry::default()).unwrap_or(whole));
        }
        Does::Dab(kind) => kind,
    };
    let brush = Brush {
        kind,
        radius: RADIUS,
        strength: 1.0,
        falloff: PropShape::Smooth,
        symmetry: Symmetry::default(),
        is_inverse: Feel::of(does).carves,
        smooths: 0.0,
        offset: 0.0,
        faces: None,
        holds_edges: false,
    };
    let mut stroke = brush::Stroke::default();
    let lift = if matches!(kind, SnakeHook | Cloth) { Vec3::Z * 0.03 } else { Vec3::ZERO };
    let travel = Vec3::X * LONG / DABS as f32 * if kind == Nudge { 0.5 } else { 1.0 } + lift;
    // One stroke of those that only change what is there would hardly show.
    let strokes = if is_rough { ROUGH_STROKES } else { 1 };
    for i in (0..strokes).flat_map(|_| 0..DABS) {
        let t = i as f32 / (DABS - 1) as f32 - 0.5;
        // A slight bend, as a hand draws.
        let at = Vec3::new(t * LONG, (t * std::f32::consts::PI).sin() * 0.18, 0.0);
        clay.dab(&brush, Dab { at: at + lift * i as f32, travel, force: if kind == Mask { 1.0 } else { 0.9 } }, &mut stroke);
    }
    clay
}

/// Lit from the upper left, over the colour of the clay.
fn draw(does: Does, w: usize, h: usize) -> Vec<u8> {
    let clay = stroked(does);
    let (mesh, normals) = (clay.mesh(), clay.normals());
    let light = Vec3::new(-0.45, 0.6, 0.66).normalize();
    let mut px = vec![0u8; w * h * 4];
    let mut near = vec![f32::NEG_INFINITY; w * h];
    // Seen from right above, so each triangle covers what lies under it.
    let place = |p: Vec3| Vec2::new((p.x / WIDE + 0.5) * w as f32, (0.5 - p.y / WIDE * w as f32 / h as f32) * h as f32);
    for (t, face) in mesh.open_triangles().iter().map(|t| ([t[0], t[1], t[2]], t[3])) {
        let at = t.map(|p| mesh.point(p));
        let flat = at.map(place);
        let (low, high) = (flat[0].min(flat[1]).min(flat[2]), flat[0].max(flat[1]).max(flat[2]));
        for y in low.y.max(0.0) as usize..(high.y.ceil().max(0.0) as usize).min(h) {
            for x in low.x.max(0.0) as usize..(high.x.ceil().max(0.0) as usize).min(w) {
                let here = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let from = Vec3::new((here.x / w as f32 - 0.5) * WIDE, (0.5 - here.y / h as f32) * WIDE * h as f32 / w as f32, 9.0);
                let Some(far) = tri_hit(&at, from, Vec3::NEG_Z).filter(|far| -far > near[y * w + x]) else { continue };
                near[y * w + x] = -far;
                let share = corner_shares(&at, from - Vec3::Z * far);
                let normal = (normals[t[0] as usize] * share.x + normals[t[1] as usize] * share.y + normals[t[2] as usize] * share.z)
                    .normalize_or(Vec3::Z);
                let masked = (0..3).map(|k| clay.mask(t[k]) * share[k]).sum::<f32>();
                let bright = (0.25 + 0.85 * normal.dot(light).max(0.0)) * (1.0 - 0.7 * masked);
                let ink = if mesh.face_set(face) == 0 { theme::TEXT } else { theme::GROUP_4 };
                let [r, g, b, _] = ink.to_array().map(|v| (f32::from(v) * bright).min(255.0) as u8);
                px[(y * w + x) * 4..][..4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    px
}
#[cfg(test)]
#[path = "../../../../../tests/unit/modules/model/screen/sculpt/pictures/tests.rs"]
mod tests;
