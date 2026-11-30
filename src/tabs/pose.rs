use crate::{
    tabs::{
        Level, Tab, TabCtx, fd, notify,
        rooms::{self, Cam, Mesh},
    },
    theme,
};
use eframe::egui::{self, Color32, PointerButton, Rect, pos2, vec2};
use glam::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};
mod clips;
mod glbfig;
mod look;
use look::Look;

const SIZES: [(u32, u32); 5] = [(1280, 720), (1920, 1080), (2560, 1440), (1200, 1600), (1080, 1920)];
const SETS: [&str; 4] = ["Posing corner", "Grid floor", "White void", "Room"];
const PROPS: [&str; 12] = ["Mannequin", "Box", "Cylinder", "Ball", "Ramp", "Stairs", "Wall", "Chair", "Stool", "Table", "Bed", "Sofa"];
const JN: [&str; 17] = [
    "Hips",
    "Waist",
    "Chest",
    "Neck",
    "Head",
    "Left upper arm",
    "Left forearm",
    "Left hand",
    "Right upper arm",
    "Right forearm",
    "Right hand",
    "Left thigh",
    "Left shin",
    "Left foot",
    "Right thigh",
    "Right shin",
    "Right foot",
];
const J: [(i8, [f32; 3], [f32; 3], [f32; 3], f32); 17] = [
    (-1, [0.0, 0.95, 0.0], [0.0, -0.02, 0.0], [0.17, 0.11, 0.11], 0.0),
    (0, [0.0, 0.06, 0.0], [0.0, 0.09, 0.0], [0.13, 0.11, 0.095], 0.0),
    (1, [0.0, 0.2, 0.0], [0.0, 0.12, -0.005], [0.18, 0.15, 0.11], 0.0),
    (2, [0.0, 0.27, 0.0], [0.0, 0.04, 0.0], [0.045, 0.06, 0.045], 0.0),
    (3, [0.0, 0.07, 0.0], [0.0, 0.1, 0.012], [0.088, 0.11, 0.1], 0.0),
    (2, [0.19, 0.22, 0.0], [0.0, -0.14, 0.0], [0.052, 0.15, 0.052], 0.058),
    (5, [0.0, -0.29, 0.0], [0.0, -0.13, 0.0], [0.042, 0.14, 0.042], 0.045),
    (6, [0.0, -0.26, 0.0], [0.0, -0.08, 0.0], [0.024, 0.085, 0.048], 0.034),
    (2, [-0.19, 0.22, 0.0], [0.0, -0.14, 0.0], [0.052, 0.15, 0.052], 0.058),
    (8, [0.0, -0.29, 0.0], [0.0, -0.13, 0.0], [0.042, 0.14, 0.042], 0.045),
    (9, [0.0, -0.26, 0.0], [0.0, -0.08, 0.0], [0.024, 0.085, 0.048], 0.034),
    (0, [0.095, -0.06, 0.0], [0.0, -0.21, 0.0], [0.078, 0.23, 0.078], 0.07),
    (11, [0.0, -0.42, 0.0], [0.0, -0.2, 0.0], [0.056, 0.215, 0.056], 0.055),
    (12, [0.0, -0.4, 0.0], [0.0, -0.035, 0.06], [0.045, 0.035, 0.12], 0.045),
    (0, [-0.095, -0.06, 0.0], [0.0, -0.21, 0.0], [0.078, 0.23, 0.078], 0.07),
    (14, [0.0, -0.42, 0.0], [0.0, -0.2, 0.0], [0.056, 0.215, 0.056], 0.055),
    (15, [0.0, -0.4, 0.0], [0.0, -0.035, 0.06], [0.045, 0.035, 0.12], 0.045),
];
const ENDS: [usize; 4] = [7, 10, 13, 16];
const PRESETS: [&str; 12] =
    ["Stand", "Relaxed", "T-pose", "A-pose", "Walk", "Run", "Sit", "Kneel", "Lie down", "Reach up", "Hands on hips", "Think"];
fn preset(i: usize) -> Vec<(usize, [f32; 3])> {
    match i {
        0 => vec![(5, [0.0, 0.0, 6.0]), (8, [0.0, 0.0, -6.0]), (6, [-8.0, 0.0, 0.0]), (9, [-8.0, 0.0, 0.0])],
        1 => vec![
            (0, [0.0, -6.0, 4.0]),
            (2, [0.0, 6.0, -4.0]),
            (4, [4.0, -12.0, 3.0]),
            (5, [4.0, 0.0, 5.0]),
            (8, [4.0, 0.0, -7.0]),
            (6, [-14.0, 0.0, 0.0]),
            (9, [-10.0, 0.0, 0.0]),
            (11, [0.0, 0.0, 3.0]),
            (14, [-10.0, 0.0, -3.0]),
            (15, [18.0, 0.0, 0.0]),
            (16, [-6.0, 10.0, 0.0]),
        ],
        2 => vec![(5, [0.0, 0.0, 90.0]), (8, [0.0, 0.0, -90.0])],
        3 => vec![(5, [0.0, 0.0, 45.0]), (8, [0.0, 0.0, -45.0])],
        4 => vec![
            (0, [0.0, -6.0, 0.0]),
            (2, [0.0, 10.0, 0.0]),
            (5, [18.0, 0.0, 5.0]),
            (6, [-18.0, 0.0, 0.0]),
            (8, [-22.0, 0.0, -5.0]),
            (9, [-30.0, 0.0, 0.0]),
            (11, [-24.0, 0.0, 0.0]),
            (12, [12.0, 0.0, 0.0]),
            (13, [-6.0, 0.0, 0.0]),
            (14, [16.0, 0.0, 0.0]),
            (15, [28.0, 0.0, 0.0]),
            (16, [8.0, 0.0, 0.0]),
        ],
        5 => vec![
            (1, [10.0, 0.0, 0.0]),
            (2, [8.0, 14.0, 0.0]),
            (4, [-10.0, 0.0, 0.0]),
            (5, [45.0, 0.0, 8.0]),
            (6, [-90.0, 0.0, 0.0]),
            (8, [-50.0, 0.0, -8.0]),
            (9, [-95.0, 0.0, 0.0]),
            (11, [-55.0, 0.0, 0.0]),
            (12, [45.0, 0.0, 0.0]),
            (14, [30.0, 0.0, 0.0]),
            (15, [95.0, 0.0, 0.0]),
            (16, [20.0, 0.0, 0.0]),
        ],
        6 => vec![
            (5, [-10.0, 0.0, 6.0]),
            (8, [-10.0, 0.0, -6.0]),
            (6, [-40.0, 0.0, 0.0]),
            (9, [-40.0, 0.0, 0.0]),
            (11, [-90.0, 0.0, 4.0]),
            (12, [90.0, 0.0, 0.0]),
            (14, [-90.0, 0.0, -4.0]),
            (15, [90.0, 0.0, 0.0]),
        ],
        7 => vec![
            (1, [8.0, 0.0, 0.0]),
            (5, [-20.0, 0.0, 8.0]),
            (6, [-60.0, 0.0, 0.0]),
            (8, [0.0, 0.0, -6.0]),
            (9, [-10.0, 0.0, 0.0]),
            (11, [-90.0, 0.0, 0.0]),
            (12, [90.0, 0.0, 0.0]),
            (15, [90.0, 0.0, 0.0]),
            (16, [50.0, 0.0, 0.0]),
        ],
        8 => vec![(0, [-90.0, 0.0, 0.0]), (4, [-5.0, 0.0, 0.0]), (5, [0.0, 0.0, 10.0]), (8, [0.0, 0.0, -10.0])],
        9 => vec![(2, [-6.0, 0.0, 0.0]), (4, [-15.0, 0.0, 0.0]), (5, [-165.0, 0.0, 8.0]), (8, [-165.0, 0.0, -8.0])],
        10 => vec![(5, [8.0, 0.0, 38.0]), (6, [-20.0, 0.0, -100.0]), (8, [8.0, 0.0, -38.0]), (9, [-20.0, 0.0, 100.0])],
        _ => vec![
            (2, [6.0, 0.0, 0.0]),
            (4, [12.0, -10.0, 0.0]),
            (5, [-25.0, 0.0, 6.0]),
            (6, [-95.0, 0.0, -20.0]),
            (8, [-35.0, 0.0, -12.0]),
            (9, [-135.0, 0.0, 0.0]),
        ],
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Body {
    head: f32,
    neck: f32,
    shoulders: f32,
    chest: f32,
    bust: f32,
    waist: f32,
    belly: f32,
    hips: f32,
    glutes: f32,
    groin: f32,
    arms: f32,
    upper_arms: f32,
    legs: f32,
    thighs: f32,
    calves: f32,
    hands: f32,
    feet: f32,
}
impl Default for Body {
    fn default() -> Self {
        Body {
            head: 1.0,
            neck: 1.0,
            shoulders: 1.0,
            chest: 1.0,
            bust: 0.0,
            waist: 1.0,
            belly: 1.0,
            hips: 1.0,
            glutes: 1.0,
            groin: 0.0,
            arms: 1.0,
            upper_arms: 1.0,
            legs: 1.0,
            thighs: 1.0,
            calves: 1.0,
            hands: 1.0,
            feet: 1.0,
        }
    }
}
const BODIES: [&str; 5] = ["Average", "Feminine", "Curvy", "Masculine", "Heroic"];
fn body_preset(i: usize) -> Body {
    let d = Body::default();
    match i {
        1 => Body {
            shoulders: 0.9,
            chest: 0.92,
            bust: 1.0,
            waist: 0.82,
            hips: 1.12,
            glutes: 1.15,
            upper_arms: 0.88,
            thighs: 1.05,
            neck: 0.92,
            hands: 0.9,
            feet: 0.9,
            ..d
        },
        2 => Body {
            shoulders: 0.92,
            chest: 0.95,
            bust: 1.6,
            waist: 0.8,
            hips: 1.28,
            glutes: 1.45,
            upper_arms: 0.92,
            thighs: 1.2,
            calves: 1.05,
            hands: 0.9,
            feet: 0.9,
            ..d
        },
        3 => Body {
            shoulders: 1.1,
            chest: 1.08,
            waist: 1.02,
            hips: 0.95,
            glutes: 0.95,
            groin: 1.0,
            upper_arms: 1.1,
            thighs: 1.05,
            calves: 1.08,
            neck: 1.1,
            hands: 1.08,
            feet: 1.05,
            ..d
        },
        4 => Body {
            head: 0.9,
            shoulders: 1.25,
            chest: 1.2,
            waist: 0.95,
            hips: 0.95,
            groin: 1.0,
            upper_arms: 1.25,
            thighs: 1.15,
            calves: 1.15,
            neck: 1.2,
            legs: 1.06,
            arms: 1.03,
            hands: 1.1,
            feet: 1.05,
            ..d
        },
        _ => d,
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Prop {
    kind: u8,
    mesh: Option<usize>,
    pos: [f32; 3],
    rot: [f32; 3],
    size: [f32; 3],
    color: [u8; 3],
    height: f32,
    build: f32,
    body: Body,
    pose: Vec<[f32; 3]>,
    figure: u8,
    custom: u64,
    look: Look,
}
impl Default for Prop {
    fn default() -> Self {
        Prop {
            kind: 1,
            mesh: None,
            pos: [0.0; 3],
            rot: [0.0; 3],
            size: [1.0; 3],
            color: [205, 205, 205],
            height: 1.75,
            build: 1.0,
            body: Body::default(),
            pose: vec![],
            figure: 0,
            custom: 0,
            look: Look::default(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct View {
    pos: [f32; 3],
    yaw: f32,
    pitch: f32,
    fov: f32,
}
impl Default for View {
    fn default() -> Self {
        look(Vec3::new(2.4, 1.45, 3.3), Vec3::new(0.0, 0.9, 0.0))
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Scene {
    name: String,
    set: u8,
    props: Vec<Prop>,
    view: View,
    floor: [u8; 3],
    walls: [u8; 3],
    grid: bool,
    sun: [f32; 2],
    shadows: bool,
    style: u8,
    guides: bool,
    guides_file: bool,
}
impl Default for Scene {
    fn default() -> Self {
        Scene::new(0)
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Doc {
    scenes: Vec<Scene>,
    cur: usize,
    size: u8,
}
impl Default for Doc {
    fn default() -> Self {
        Doc { scenes: vec![Scene::new(0)], cur: 0, size: 3 }
    }
}

fn look(eye: Vec3, at: Vec3) -> View {
    let d = (at - eye).normalize();
    View { pos: eye.into(), yaw: d.x.atan2(-d.z).to_degrees(), pitch: d.y.asin().to_degrees(), fov: 50.0 }
}
impl Scene {
    fn new(set: u8) -> Scene {
        let view = match set {
            1 | 2 => look(Vec3::new(2.2, 1.4, 3.0), Vec3::new(0.0, 0.9, 0.0)),
            3 => look(Vec3::new(2.3, 1.6, 2.1), Vec3::new(-0.5, 0.9, -0.5)),
            _ => View::default(),
        };
        Scene {
            name: SETS[set as usize % 4].into(),
            set,
            props: vec![figure_prop(1, 0.0, 0.0)],
            view,
            floor: [232, 232, 228],
            walls: [244, 244, 240],
            grid: set != 2,
            sun: [35.0, 50.0],
            shadows: true,
            style: 0,
            guides: false,
            guides_file: true,
        }
    }
}
fn figure_prop(f: u8, x: f32, z: f32) -> Prop {
    let mut p = mannequin(x, z);
    if f > 0 {
        if let Some(h) = human(f) {
            p.figure = f;
            p.height = h.h;
            p.color = SKIN;
            p.pos[1] = 0.0;
            apply_preset(&mut p, 0);
            let lo = lowest(&p);
            p.pos[1] -= lo;
        }
    }
    p
}
fn mannequin(x: f32, z: f32) -> Prop {
    let mut p = Prop { kind: 0, pos: [x, 0.0, z], color: [214, 184, 146], pose: vec![[0.0; 3]; 17], ..Prop::default() };
    apply_preset(&mut p, 0);
    let lo = lowest(&p);
    p.pos[1] -= lo;
    p
}
fn is_mann(p: &Prop) -> bool {
    p.kind == 0 && p.mesh.is_none()
}

fn prop_rot(p: &Prop) -> Quat {
    Quat::from_euler(EulerRot::YXZ, p.rot[0].to_radians(), p.rot[1].to_radians(), p.rot[2].to_radians())
}
fn natural(p: &Prop) -> f32 {
    body_of(p).map_or(1.75, |h| h.h)
}
fn base_mat(p: &Prop) -> Mat4 {
    let k = if is_mann(p) { Vec3::splat(p.height.clamp(0.5, 2.5) / natural(p)) } else { Vec3::from(p.size).max(Vec3::splat(0.01)) };
    Mat4::from_scale_rotation_translation(k, prop_rot(p), Vec3::from(p.pos))
}
fn jq(p: &Prop, j: usize) -> Quat {
    let e = p.pose.get(j).copied().unwrap_or([0.0; 3]);
    Quat::from_euler(EulerRot::YXZ, e[1].to_radians(), e[0].to_radians(), e[2].to_radians())
}
fn set_jq(p: &mut Prop, j: usize, q: Quat) {
    if p.pose.len() < 17 {
        p.pose.resize(17, [0.0; 3]);
    }
    let (y, x, z) = q.normalize().to_euler(EulerRot::YXZ);
    p.pose[j] = [x.to_degrees(), y.to_degrees(), z.to_degrees()];
}
fn fk(p: &Prop) -> [Mat4; 17] {
    if p.figure > 0 {
        if let Some(h) = body_of(p) {
            return human_mats(p, h).0;
        }
    }
    let m = base_mat(p);
    let mut w = [Mat4::IDENTITY; 17];
    for j in 0..17 {
        let par = if J[j].0 < 0 { m } else { w[J[j].0 as usize] };
        w[j] = par * Mat4::from_translation(offset(p, j)) * Mat4::from_quat(jq(p, j));
    }
    w
}
fn offset(p: &Prop, j: usize) -> Vec3 {
    let b = &p.body;
    let o = Vec3::from(J[j].1);
    match j {
        0 => Vec3::new(0.0, 0.13 + 0.82 * b.legs.clamp(0.6, 1.5), 0.0),
        3 => o * b.neck.clamp(0.5, 2.0),
        4 => o * b.neck.clamp(0.5, 2.0).sqrt(),
        5 | 8 => Vec3::new(o.x * b.shoulders.clamp(0.6, 1.6), o.y, o.z),
        6 | 7 | 9 | 10 => o * b.arms.clamp(0.6, 1.5),
        12 | 13 | 15 | 16 => o * b.legs.clamp(0.6, 1.5),
        11 | 14 => Vec3::new(o.x * b.hips.clamp(0.6, 1.8).sqrt(), o.y, o.z),
        _ => o,
    }
}
fn parent_rot(p: &Prop, w: &[Mat4; 17], j: usize) -> Quat {
    if J[j].0 < 0 { prop_rot(p) } else { w[J[j].0 as usize].to_scale_rotation_translation().1 }
}
fn kfac(p: &Prop, j: usize) -> Vec3 {
    let (b, y) = (p.build.clamp(0.6, 1.6), &p.body);
    let cl = |v: f32| v.clamp(0.3, 2.5);
    let (kx, ky, kz) = match j {
        0 => (cl(y.hips), 1.0, cl(y.hips).sqrt()),
        1 => (cl(y.waist), 1.0, cl(y.waist) * cl(y.belly)),
        2 => (cl(y.chest) * cl(y.shoulders).sqrt(), 1.0, cl(y.chest)),
        3 => (cl(y.neck), cl(y.neck), cl(y.neck)),
        4 => (cl(y.head), cl(y.head), cl(y.head)),
        5 | 8 => (cl(y.upper_arms), cl(y.arms), cl(y.upper_arms)),
        6 | 9 => (cl(y.upper_arms).sqrt(), cl(y.arms), cl(y.upper_arms).sqrt()),
        7 | 10 => (cl(y.hands), cl(y.hands), cl(y.hands)),
        11 | 14 => (cl(y.thighs), cl(y.legs), cl(y.thighs)),
        12 | 15 => (cl(y.calves), cl(y.legs), cl(y.calves)),
        13 | 16 => (cl(y.feet), 1.0, cl(y.feet)),
        _ => (1.0, 1.0, 1.0),
    };
    Vec3::new(kx, ky, kz) * if j == 4 { Vec3::ONE } else { Vec3::new(b, 1.0, b) }
}
fn shape(p: &Prop, j: usize) -> (Vec3, Vec3) {
    let k = kfac(p, j);
    let (r, c) = (Vec3::from(J[j].3), Vec3::from(J[j].2));
    (c * Vec3::new(1.0, k.y, if j == 13 || j == 16 { k.z } else { 1.0 }), r * k)
}
fn extras(p: &Prop, j: usize) -> Vec<(Vec3, Vec3)> {
    let y = &p.body;
    let mut v = vec![];
    let b = p.build.clamp(0.6, 1.6).sqrt();
    match j {
        2 if y.bust > 0.02 => {
            let r = 0.068 * y.bust.clamp(0.0, 3.0).powf(0.6) * b;
            let w = 0.085 * y.chest.clamp(0.5, 2.0).sqrt();
            let dz = 0.08 * y.chest.clamp(0.5, 2.0) + r * 0.45;
            for sx in [1.0, -1.0] {
                v.push((Vec3::new(sx * w, 0.085 - r * 0.35, dz), Vec3::new(r * 0.95, r * 0.9, r * 0.85)));
            }
        }
        0 if y.glutes > 0.02 => {
            let r = 0.085 * y.glutes.clamp(0.0, 3.0).powf(0.6) * b;
            let w = 0.075 * y.hips.clamp(0.5, 2.0).sqrt();
            for sx in [1.0, -1.0] {
                v.push((Vec3::new(sx * w, -0.07, -0.07 * y.hips.clamp(0.5, 2.0).sqrt() - r * 0.15), Vec3::new(r * 0.95, r, r * 0.85)));
            }
        }
        _ => {}
    }
    if j == 0 && y.groin > 0.02 {
        let r = 0.03 * y.groin.clamp(0.0, 3.0).powf(0.7);
        v.push((Vec3::new(0.0, -0.1, 0.085 * y.hips.clamp(0.5, 2.0).sqrt() + r * 0.3), Vec3::new(r * 1.1, r * 1.3, r)));
    }
    v
}
fn joint_pos(w: &[Mat4; 17], j: usize) -> Vec3 {
    w[j].w_axis.truncate()
}
fn aim(p: &mut Prop, j: usize, from: Vec3, to: Vec3) {
    let (a, b) = (from.normalize_or_zero(), to.normalize_or_zero());
    if a == Vec3::ZERO || b == Vec3::ZERO {
        return;
    }
    let w = fk(p);
    let pw = parent_rot(p, &w, j);
    let q = (pw.inverse() * Quat::from_rotation_arc(a, b) * pw) * jq(p, j);
    set_jq(p, j, q);
}
fn reach(p: &mut Prop, end: usize, target: Vec3) {
    let lo = J[end].0 as usize;
    let up = J[lo].0 as usize;
    let w = fk(p);
    let (s, e, t) = (joint_pos(&w, up), joint_pos(&w, lo), joint_pos(&w, end));
    let (la, lb) = ((e - s).length(), (t - e).length());
    let d = target - s;
    let dir = d.normalize_or_zero();
    if la < 1e-4 || lb < 1e-4 || dir == Vec3::ZERO {
        return;
    }
    let dist = d.length().clamp((la - lb).abs() + 1e-3, la + lb - 1e-3);
    let mut perp = (e - s) - dir * (e - s).dot(dir);
    if perp.length() < 1e-3 * la {
        perp = prop_rot(p) * if end >= 13 { Vec3::Z } else { -Vec3::Z };
        perp -= dir * perp.dot(dir);
    }
    let perp = perp.normalize_or_zero();
    let ca = ((la * la + dist * dist - lb * lb) / (2.0 * la * dist)).clamp(-1.0, 1.0);
    let sa = (1.0 - ca * ca).max(0.0).sqrt();
    let (e2, t2) = (s + dir * la * ca + perp * la * sa, s + dir * dist);
    aim(p, up, e - s, e2 - s);
    let w = fk(p);
    let (e, t) = (joint_pos(&w, lo), joint_pos(&w, end));
    aim(p, lo, t - e, t2 - e);
}
fn lowest(p: &Prop) -> f32 {
    if !is_mann(p) {
        return p.pos[1];
    }
    if p.figure > 0 {
        if let Some(h) = body_of(p) {
            return skin(p, h).0.iter().step_by(7).fold(f32::MAX, |m, v| m.min(v.y));
        }
    }
    let w = fk(p);
    let mut lo = f32::MAX;
    for j in 0..17 {
        let (c, r) = shape(p, j);
        for t in unit_sphere() {
            for u in t {
                lo = lo.min(w[j].transform_point3(c + *u * r).y);
            }
        }
    }
    lo
}
fn apply_preset(p: &mut Prop, i: usize) {
    let before = lowest(p);
    p.pose = vec![[0.0; 3]; 17];
    for (j, e) in preset(i) {
        p.pose[j] = e;
    }
    let after = lowest(p);
    p.pos[1] += before - after;
}
fn mirror(p: &mut Prop) {
    p.pose.resize(17, [0.0; 3]);
    let o = p.pose.clone();
    for j in 0..17 {
        let s = match j {
            5..=7 | 11..=13 => j + 3,
            8..=10 | 14..=16 => j - 3,
            _ => j,
        };
        p.pose[j] = [o[s][0], -o[s][1], -o[s][2]];
    }
}

const FIGS: [&str; 5] = ["Wooden mannequin", "Woman", "Man", "Stylised woman (rigged)", "Stylised man (rigged)"];
const SKIN: [u8; 3] = [226, 190, 165];
const KHM: [&[u8]; 2] =
    [include_bytes!("../../assets/humans/female_realistic.khm"), include_bytes!("../../assets/humans/male_realistic.khm")];
const RIGS: [&[u8]; 2] =
    [include_bytes!("../../assets/humans/stylized_female.rig"), include_bytes!("../../assets/humans/stylized_male.rig")];
fn load_rig(z: &[u8]) -> Option<Human> {
    use std::io::Read;
    let mut b = vec![];
    flate2::read::ZlibDecoder::new(z).read_to_end(&mut b).ok()?;
    build_human(&serde_json::from_slice::<Rig>(&b).ok()?)
}
struct Human {
    cols: Option<Vec<[u8; 3]>>,
    v: Vec<Vec3>,
    n: Vec<Vec3>,
    t: Vec<[u32; 3]>,
    w: Vec<[(u8, f32); 3]>,
    dom: Vec<u8>,
    h: f32,
    off: [Vec3; 17],
    inv_bind: [Mat4; 17],
    ends: [Vec3; 17],
    bulges: Vec<(u8, Vec3, f32)>,
}
fn human(f: u8) -> Option<&'static Human> {
    static H: [OnceLock<Option<Human>>; 4] = [const { OnceLock::new() }; 4];
    let i = (f as usize).checked_sub(1).filter(|i| *i < 4)?;
    H[i].get_or_init(|| if i < 2 { load_human(KHM[i]) } else { load_rig(RIGS[i - 2]) }).as_ref()
}
static CUSTOM: std::sync::Mutex<Option<HashMap<u64, &'static Human>>> = std::sync::Mutex::new(None);
fn body_of(p: &Prop) -> Option<&'static Human> {
    if p.figure == 9 { CUSTOM.lock().ok()?.as_ref()?.get(&p.custom).copied() } else { human(p.figure) }
}
fn rig_key(r: &Rig) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    r.v.len().hash(&mut s);
    r.t.len().hash(&mut s);
    for q in r.v.iter().step_by((r.v.len() / 512).max(1)) {
        for f in q {
            f.to_bits().hash(&mut s);
        }
    }
    s.finish().max(1)
}
fn register(r: &Rig) -> Option<u64> {
    let key = rig_key(r);
    if CUSTOM.lock().ok()?.as_ref().is_some_and(|c| c.contains_key(&key)) {
        return Some(key);
    }
    let hm = build_human(r)?;
    let leaked: &'static Human = Box::leak(Box::new(hm));
    CUSTOM.lock().ok()?.get_or_insert_with(HashMap::new).insert(key, leaked);
    Some(key)
}
fn weld(m: &Mesh) -> (Vec<Vec3>, Vec<[u32; 3]>, Vec<[u8; 3]>) {
    let mut idx: HashMap<(i32, i32, i32), u32> = HashMap::new();
    let (mut v, mut t, mut cols) = (vec![], vec![], vec![]);
    for (tr, c) in m.tris.iter().zip(&m.cols) {
        let f = [0, 1, 2].map(|k| {
            let p = Vec3::new(tr[k * 3], tr[k * 3 + 1], tr[k * 3 + 2]);
            *idx.entry(((p.x * 1e4) as i32, (p.y * 1e4) as i32, (p.z * 1e4) as i32)).or_insert_with(|| {
                v.push(p);
                v.len() as u32 - 1
            })
        });
        if f[0] != f[1] && f[1] != f[2] && f[0] != f[2] {
            t.push(f);
            cols.push(*c);
        }
    }
    (v, t, cols)
}
fn bone_words(name: &str) -> Vec<String> {
    let cs: Vec<char> = name.chars().collect();
    let mut out = vec![];
    let mut cur = String::new();
    for (i, ch) in cs.iter().enumerate() {
        if !ch.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if ch.is_uppercase() && i > 0 && cs[i - 1].is_lowercase() && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.extend(ch.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    const BODY: [&str; 15] = [
        "thigh", "upperarm", "forearm", "hand", "foot", "calf", "clavicle", "shin", "arm", "leg", "upleg", "toe", "shoulder", "knee",
        "elbow",
    ];
    out.into_iter()
        .flat_map(|t| {
            for pre in ["l", "r"] {
                if let Some(rest) = t.strip_prefix(pre) {
                    if BODY.contains(&rest) {
                        return vec![pre.to_string(), rest.to_string()];
                    }
                }
            }
            vec![t]
        })
        .collect()
}
static VRM_ROLES: std::sync::LazyLock<std::sync::Mutex<HashMap<String, (u8, i8)>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));
fn bone_role(name: &str) -> Option<(u8, i8)> {
    if let Some(r) = VRM_ROLES.lock().ok().and_then(|g| g.get(name).copied()) {
        return Some(r);
    }
    let tk = bone_words(name);
    let has = |w: &str| tk.iter().any(|t| t == w);
    let pre = |w: &str| tk.iter().any(|t| t.starts_with(w));
    for bad in [
        "twist",
        "roll",
        "ik",
        "pole",
        "target",
        "end",
        "nub",
        "ctrl",
        "mch",
        "helper",
        "jiggle",
        "tweak",
        "socket",
        "adjust",
        "null",
        "offset",
        "weapon",
        "prop",
        "breast",
        "boob",
        "butt",
        "hair",
        "skirt",
        "tail",
        "thumb",
        "index",
        "middle",
        "ring",
        "pinky",
        "finger",
        "eye",
        "jaw",
        "tongue",
        "lip",
        "brow",
        "cheek",
        "ear",
        "nose",
        "teeth",
        "corrective",
        "piston",
        "dummy",
        "attach",
        "carpal",
        "metacarpal",
        "physics",
        "dyn",
        "cloth",
    ] {
        if tk.iter().any(|t| t == bad || (bad.len() > 3 && t.starts_with(bad))) {
            return None;
        }
    }
    let side = if has("l") || has("left") {
        1
    } else if has("r") || has("right") {
        -1
    } else {
        0
    };
    let (arm, leg) = (has("arm"), has("leg"));
    if pre("head") && !pre("headtop") {
        return Some((3, 0));
    }
    if pre("neck") {
        return Some((2, 0));
    }
    if side != 0 {
        let r = if has("clavicle") || has("collar") || has("collarbone") || has("shoulder") {
            11
        } else if has("forearm") || has("lowerarm") || (arm && (has("lower") || has("fore"))) || has("elbow") {
            5
        } else if has("upperarm") || has("uparm") || arm || has("bicep") {
            4
        } else if has("hand") || has("wrist") {
            6
        } else if has("thigh") || has("upleg") || has("upperleg") || (leg && (has("up") || has("upper"))) || has("femur") || has("hip") {
            7
        } else if has("shin") || has("calf") || has("knee") || has("lowerleg") || has("crus") || leg {
            8
        } else if has("foot") || has("ankle") {
            9
        } else if pre("toe") || has("ball") {
            10
        } else {
            return None;
        };
        return Some((r, side));
    }
    if has("pelvis") || has("hips") || has("hip") {
        return Some((0, 0));
    }
    if pre("spine") || pre("chest") || has("abdomen") || has("torso") || has("waist") || has("belly") || has("stomach") {
        return Some((1, 0));
    }
    None
}
fn rig_from_scene(sc: &crate::tabs::build::model::BuildScene, shared: &crate::tabs::Shared, name: &str) -> Option<Rig> {
    use crate::tabs::build::import::srgb_enc;
    let skinned: Vec<usize> = (0..sc.objects.len()).filter(|i| sc.objects[*i].visible && sc.objects[*i].valid_skin().is_some()).collect();
    if skinned.is_empty() {
        return None;
    }
    let avg = |t: u32| {
        shared
            .textures
            .iter()
            .find(|x| x.id == t)
            .map(|x| {
                let n = (x.rgba.len() / 4).max(1);
                let st = (n / 4096).max(1);
                let (mut a, mut c) = ([0f32; 3], 0f32);
                for i in (0..n).step_by(st) {
                    for k in 0..3 {
                        a[k] += x.rgba[i * 4 + k] as f32;
                    }
                    c += 1.0;
                }
                a.map(|v| v / c.max(1.0) / 255.0)
            })
            .unwrap_or([1.0; 3])
    };
    let mut bind: HashMap<u32, Mat4> = HashMap::new();
    let mut wsum: HashMap<u32, f32> = HashMap::new();
    let (mut v, mut t, mut cols, mut raw): (Vec<Vec3>, Vec<[u32; 3]>, Vec<[u8; 3]>, Vec<[(u32, f32); 4]>) =
        (vec![], vec![], vec![], vec![]);
    for &i in &skinned {
        let o = &sc.objects[i];
        let sk = o.valid_skin()?;
        let mw = sc.world_of(o.id);
        for (k, jid) in sk.joints.iter().enumerate() {
            bind.entry(*jid)
                .or_insert_with(|| mw * Mat4::from_cols_array(&sk.ibm.get(k).copied().unwrap_or(Mat4::IDENTITY.to_cols_array())).inverse());
        }
        let base = v.len() as u32;
        for (vi, q) in o.mesh.verts.iter().enumerate() {
            v.push(mw.transform_point3(Vec3::from(*q)));
            let (jj, ww) = (sk.j[vi], sk.w[vi]);
            raw.push(std::array::from_fn(|k| {
                let id = sk.joints.get(jj[k] as usize).copied().unwrap_or(0);
                if ww[k] > 0.0 {
                    *wsum.entry(id).or_default() += ww[k];
                }
                (id, ww[k])
            }));
        }
        for f in &o.mesh.faces {
            if f.v.len() < 3 {
                continue;
            }
            let col = match f.m.and_then(|id| sc.mat(id)) {
                Some(mt) => {
                    let tx = mt.tex.map_or([1.0; 3], avg);
                    [0, 1, 2].map(|k| (srgb_enc(mt.color[k]) * tx[k] * 255.0) as u8)
                }
                None => [225, 200, 180],
            };
            for k in 1..f.v.len() - 1 {
                t.push([base + f.v[0], base + f.v[k], base + f.v[k + 1]]);
                cols.push(col);
            }
        }
    }
    fn bind_of(sc: &crate::tabs::build::model::BuildScene, bind: &mut HashMap<u32, Mat4>, id: u32, depth: u32) -> Mat4 {
        if let Some(m) = bind.get(&id) {
            return *m;
        }
        let me = sc.world_of(id);
        let m = match sc.objects.iter().find(|o| o.id == id).and_then(|o| o.parent) {
            Some(pid) if depth < 64 => {
                let pb = bind_of(sc, bind, pid, depth + 1);
                pb * sc.world_of(pid).inverse() * me
            }
            _ => me,
        };
        bind.insert(id, m);
        m
    }
    let parent = |id: u32| sc.objects.iter().find(|o| o.id == id).and_then(|o| o.parent);
    let depth = |mut id: u32| {
        let mut d = 0;
        while let Some(p) = parent(id) {
            id = p;
            d += 1;
            if d > 200 {
                break;
            }
        }
        d
    };
    let mut best: HashMap<(u8, i8), (u32, f32, i32)> = HashMap::new();
    for o in
        sc.objects.iter().filter(|o| matches!(o.kind, crate::tabs::build::model::ObjKind::Bone | crate::tabs::build::model::ObjKind::Empty))
    {
        if let Some(rs) = bone_role(&o.name) {
            let ws = wsum.get(&o.id).copied().unwrap_or(0.0);
            let d = -(depth(o.id) as i32);
            let e = best.entry(rs).or_insert((o.id, ws, d));
            if (ws > 0.0) as u8 > (e.1 > 0.0) as u8 || ((ws > 0.0) == (e.1 > 0.0) && d > e.2) {
                *e = (o.id, ws, d);
            }
        }
    }
    let get = |r: u8, sd: i8| best.get(&(r, sd)).map(|e| e.0);
    let mut j: [Option<u32>; 17] = [None; 17];
    for (sd, base) in [(1i8, 0usize), (-1, 3)] {
        j[5 + base] = get(4, sd);
        j[6 + base] = get(5, sd);
        j[7 + base] = get(6, sd);
        j[11 + base] = get(7, sd);
        j[12 + base] = get(8, sd);
        j[13 + base] = get(9, sd);
    }
    j[4] = get(3, 0);
    j[3] = get(2, 0);
    j[0] = get(0, 0).or_else(|| j[11].and_then(parent));
    if [0, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16].iter().any(|k| j[*k].is_none()) {
        return None;
    }
    let top = j[3].or(j[4]).and_then(parent).or_else(|| j[5].and_then(parent));
    let mut chain = vec![];
    let mut cur = top;
    while let Some(c) = cur {
        if Some(c) == j[0] || chain.len() > 32 {
            break;
        }
        let nm = &sc.objects.iter().find(|o| o.id == c)?.name;
        if bone_role(nm).is_none_or(|r| r.0 != 11) {
            chain.push(c);
        }
        cur = parent(c);
    }
    if cur != j[0] {
        chain.clear();
    }
    j[2] = chain.first().copied().or(j[0]);
    j[1] = chain.last().copied().or(j[0]);
    let mut pts: Vec<Vec3> = (0..17).map(|k| bind_of(sc, &mut bind, j[k].unwrap_or(0), 0).w_axis.truncate()).collect();
    if j[3].is_none() {
        pts[3] = pts[2].lerp(pts[4], 0.6);
    }
    let toes = [get(10, 1), get(10, -1)];
    for tid in toes {
        pts.push(tid.map_or(Vec3::NAN, |id| bind_of(sc, &mut bind, id, 0).w_axis.truncate()));
    }
    let h = normalize(&mut v, &mut pts)?;
    if pts[5].x < pts[8].x {
        for (a, b) in [(5, 8), (6, 9), (7, 10), (11, 14), (12, 15), (13, 16), (17, 18)] {
            pts.swap(a, b);
            j.swap(a.min(16), b.min(16));
        }
    }
    let mut owner: HashMap<u32, u8> = HashMap::new();
    for (k, id) in j.iter().enumerate() {
        if let Some(id) = id {
            owner.entry(*id).or_insert(k as u8);
        }
    }
    let joint_of = |mut id: u32| -> u8 {
        for _ in 0..200 {
            if let Some(k) = owner.get(&id) {
                return *k;
            }
            match parent(id) {
                Some(p) => id = p,
                None => break,
            }
        }
        0
    };
    let mut cache: HashMap<u32, u8> = HashMap::new();
    let w: Vec<[(u8, f32); 3]> = raw
        .iter()
        .map(|r| {
            let mut acc = [0f32; 17];
            for (id, wt) in r {
                if *wt > 0.0 {
                    let k = *cache.entry(*id).or_insert_with(|| joint_of(*id));
                    acc[k as usize] += wt;
                }
            }
            let mut c: Vec<(u8, f32)> = acc.iter().enumerate().map(|(k, w)| (k as u8, *w)).collect();
            c.sort_by(|a, b| b.1.total_cmp(&a.1));
            let s: f32 = c.iter().take(3).map(|q| q.1).sum();
            if s <= 0.0 { [(0, 1.0), (0, 0.0), (0, 0.0)] } else { std::array::from_fn(|i| (c[i].0, c[i].1 / s)) }
        })
        .collect();
    let far_of = |jt: u8, from: Vec3| {
        v.iter()
            .zip(&w)
            .filter(|(_, ww)| ww[0].0 == jt && ww[0].1 > 0.5)
            .map(|(q, _)| *q)
            .max_by(|a, b| (*a - from).length_squared().total_cmp(&(*b - from).length_squared()))
    };
    let p: [Vec3; 17] = std::array::from_fn(|k| pts[k]);
    let mut ends = [Vec3::ZERO; 17];
    ends[0] = Vec3::new(p[0].x, (p[11].y + p[14].y) * 0.5 - 0.03 * h, p[0].z);
    ends[1] = p[2];
    ends[2] = p[3];
    ends[3] = p[4];
    ends[4] = Vec3::new(p[4].x, h, p[4].z);
    for (u, f, hd, th, sh, ft, toe) in [(5usize, 6usize, 7usize, 11usize, 12usize, 13usize, 17usize), (8, 9, 10, 14, 15, 16, 18)] {
        ends[u] = p[f];
        ends[f] = p[hd];
        ends[hd] = far_of(hd as u8, p[hd]).unwrap_or(p[hd] + (p[hd] - p[f]) * 0.45);
        ends[th] = p[sh];
        ends[sh] = p[ft];
        ends[ft] = if pts[toe].is_finite() {
            pts[toe]
        } else {
            far_of(ft as u8, p[ft]).map(|q| Vec3::new(q.x, p[ft].y * 0.4, q.z)).unwrap_or(p[ft] + Vec3::new(0.0, -0.04, 0.15) * h / 1.7)
        };
    }
    let f3 = |q: Vec3| q.to_array();
    Some(Rig {
        name: name.to_string(),
        v: v.iter().map(|q| f3(*q)).collect(),
        t,
        cols,
        w,
        p: p.iter().map(|q| f3(*q)).collect(),
        ends: ends.iter().map(|q| f3(*q)).collect(),
        rigged: true,
    })
}
fn normals(v: &[Vec3], t: &[[u32; 3]]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; v.len()];
    for f in t {
        let (a, b, c) = (v[f[0] as usize], v[f[1] as usize], v[f[2] as usize]);
        let fnm = (b - a).cross(c - a);
        for i in f {
            n[*i as usize] += fnm;
        }
    }
    n.iter().map(|q| q.normalize_or_zero()).collect()
}
fn load_human(z: &[u8]) -> Option<Human> {
    use std::io::Read;
    let mut b = vec![];
    flate2::read::ZlibDecoder::new(z).read_to_end(&mut b).ok()?;
    if b.len() < 36 || &b[0..4] != b"KHM1" {
        return None;
    }
    let u = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let fl = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let (nv, nt) = (u(4) as usize, u(8) as usize);
    let (lo, hi) = (Vec3::new(fl(12), fl(16), fl(20)), Vec3::new(fl(24), fl(28), fl(32)));
    let mut o = 36;
    let h16 = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let mut v: Vec<Vec3> = (0..nv)
        .map(|_| {
            let q = Vec3::new(h16(o) as f32, h16(o + 2) as f32, h16(o + 4) as f32) / 65535.0;
            o += 6;
            lo + (hi - lo) * q
        })
        .collect();
    let big = nv >= 65536;
    let t: Vec<[u32; 3]> = (0..nt)
        .map(|_| {
            if big {
                let r = [u(o), u(o + 4), u(o + 8)];
                o += 12;
                r
            } else {
                let r = [h16(o) as u32, h16(o + 2) as u32, h16(o + 4) as u32];
                o += 6;
                r
            }
        })
        .collect();
    if t.iter().any(|f| f.iter().any(|i| *i as usize >= nv)) {
        return None;
    }
    let _ = &mut v;
    build_human(&fit_rig(v, t, vec![], String::new())?)
}
fn nz(v: Vec3, fb: Vec3) -> Vec3 {
    let n = v.normalize_or_zero();
    if n == Vec3::ZERO { fb } else { n }
}
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Rig {
    pub name: String,
    v: Vec<[f32; 3]>,
    t: Vec<[u32; 3]>,
    cols: Vec<[u8; 3]>,
    w: Vec<[(u8, f32); 3]>,
    p: Vec<[f32; 3]>,
    ends: Vec<[f32; 3]>,
    rigged: bool,
}
fn normalize(v: &mut [Vec3], pts: &mut [Vec3]) -> Option<f32> {
    if v.len() < 100 {
        return None;
    }
    let (lo, hi) = v.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |a, q| (a.0.min(*q), a.1.max(*q)));
    let mut h = hi.y - lo.y;
    if h <= 1e-6 {
        return None;
    }
    let k = if !(0.05..=12.0).contains(&h) { 1.7 / h } else { 1.0 };
    let c = Vec3::new((lo.x + hi.x) * 0.5, lo.y, 0.0);
    for q in v.iter_mut().chain(pts.iter_mut()) {
        *q = (*q - c) * k;
    }
    h *= k;
    let cen = |s: Vec<Vec3>| if s.is_empty() { Vec3::ZERO } else { s.iter().copied().sum::<Vec3>() / s.len() as f32 };
    let band = |v: &[Vec3], y0: f32, y1: f32, f: &dyn Fn(&Vec3) -> bool| -> Vec<Vec3> {
        v.iter().filter(|p| p.y >= y0 * h && p.y <= y1 * h && f(p)).copied().collect()
    };
    let z0 = cen(band(v, 0.45, 0.6, &|p| p.x.abs() < 0.08 * h)).z;
    for q in v.iter_mut().chain(pts.iter_mut()) {
        q.z -= z0;
    }
    let (feet, shins) = (cen(band(v, 0.0, 0.025, &|_| true)), cen(band(v, 0.1, 0.14, &|_| true)));
    if feet.z < shins.z {
        for q in v.iter_mut().chain(pts.iter_mut()) {
            q.x = -q.x;
            q.z = -q.z;
        }
    }
    Some(h)
}
fn fit_rig(mut v: Vec<Vec3>, t: Vec<[u32; 3]>, cols: Vec<[u8; 3]>, name: String) -> Option<Rig> {
    if t.is_empty() {
        return None;
    }
    let h = normalize(&mut v, &mut [])?;
    let cen = |s: &[Vec3]| if s.is_empty() { Vec3::ZERO } else { s.iter().copied().sum::<Vec3>() / s.len() as f32 };
    let band = |v: &[Vec3], y0: f32, y1: f32, f: &dyn Fn(&Vec3) -> bool| -> Vec<Vec3> {
        v.iter().filter(|p| p.y >= y0 * h && p.y <= y1 * h && f(p)).copied().collect()
    };
    let zc = |y: f32| cen(&band(&v, y - 0.01, y + 0.01, &|p| p.x.abs() < 0.07 * h)).z;
    let leg = |y: f32| cen(&band(&v, y - 0.008, y + 0.008, &|p| p.x > 0.008 * h && p.x < 0.15 * h));
    let tip = v.iter().copied().filter(|p| p.y > 0.3 * h).max_by(|a, b| a.x.total_cmp(&b.x))?;
    let slice = |yc: f32| -> Option<Vec3> {
        let mut s: Vec<Vec3> = band(&v, yc / h - 0.008, yc / h + 0.008, &|p| p.x > 0.0);
        s.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut cut = None;
        let mut best = 0.0;
        for w in s.windows(2) {
            if w[0].x > 0.04 * h && w[1].x - w[0].x > best {
                best = w[1].x - w[0].x;
                cut = Some(w[1].x);
            }
        }
        let c = cut.filter(|_| best > 0.006 * h)?;
        Some(cen(&s.into_iter().filter(|p| p.x >= c).collect::<Vec<_>>()))
    };
    let (wrist, elbow, sh) = if tip.y > 0.7 * h {
        let sh = Vec3::new(0.105 * h, 0.815 * h, 0.0);
        let (dir, len) = ((tip - sh).normalize_or_zero(), (tip - sh).length());
        let slab = |t: f32| {
            let s: Vec<Vec3> = v
                .iter()
                .copied()
                .filter(|p| p.x > 0.09 * h && ((*p - sh).dot(dir) - t).abs() < 0.01 * h && (*p - (sh + dir * t)).length() < 0.08 * h)
                .collect();
            if s.is_empty() { sh + dir * t } else { cen(&s) }
        };
        (slab(0.755 * len), slab(0.43 * len), sh)
    } else {
        let wrist = slice(tip.y + 0.07 * h)?;
        let elbow = slice(wrist.y + 0.105 * h)?;
        let d = (elbow - wrist).normalize_or_zero();
        (wrist, elbow, elbow + d * (elbow - wrist).length() * 1.27)
    };
    let sh = Vec3::new(sh.x, sh.y.clamp(0.78 * h, 0.84 * h), zc(0.8));
    let knee = {
        let c = leg(0.285);
        Vec3::new(c.x, 0.285 * h, c.z)
    };
    let ankle = {
        let c = leg(0.06);
        Vec3::new(c.x, 0.045 * h, c.z - 0.01 * h)
    };
    let toe = v.iter().copied().filter(|p| p.y < 0.03 * h && p.x > 0.0).max_by(|a, b| a.z.total_cmp(&b.z))?;
    let hipj = Vec3::new(leg(0.42).x, 0.52 * h, zc(0.52));
    let mut p = [Vec3::ZERO; 17];
    p[0] = Vec3::new(0.0, 0.545 * h, zc(0.545));
    p[1] = Vec3::new(0.0, 0.6 * h, zc(0.6));
    p[2] = Vec3::new(0.0, 0.7 * h, zc(0.7));
    p[3] = Vec3::new(0.0, 0.835 * h, zc(0.83));
    p[4] = Vec3::new(0.0, 0.88 * h, zc(0.88));
    p[5] = sh;
    p[6] = elbow;
    p[7] = wrist;
    p[11] = hipj;
    p[12] = knee;
    p[13] = ankle;
    let mx = |q: Vec3| Vec3::new(-q.x, q.y, q.z);
    for (l, r) in [(5, 8), (6, 9), (7, 10), (11, 14), (12, 15), (13, 16)] {
        p[r] = mx(p[l]);
    }
    let mut ends = [Vec3::ZERO; 17];
    ends[0] = Vec3::new(0.0, 0.47 * h, zc(0.48));
    ends[1] = p[2];
    ends[2] = p[3];
    ends[3] = p[4];
    ends[4] = Vec3::new(0.0, h, zc(0.95));
    ends[5] = p[6];
    ends[6] = p[7];
    ends[7] = tip;
    ends[11] = p[12];
    ends[12] = p[13];
    ends[13] = toe;
    for (l, r) in [(5, 8), (6, 9), (7, 10), (11, 14), (12, 15), (13, 16)] {
        ends[r] = mx(ends[l]);
    }
    let seg = |x: Vec3, a: Vec3, b: Vec3| {
        let ab = b - a;
        let t = ((x - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (a + ab * t - x).length()
    };
    let left = [5, 6, 7, 11, 12, 13];
    let right = [8, 9, 10, 14, 15, 16];
    let e2 = (0.012 * h).powi(2);
    let w: Vec<[(u8, f32); 3]> = v
        .iter()
        .map(|x| {
            let mut c: Vec<(u8, f32)> = (0..17)
                .filter(|j| !(x.x > 0.02 * h && right.contains(j)) && !(x.x < -0.02 * h && left.contains(j)))
                .map(|j| {
                    let mut wt = 1.0 / (seg(*x, p[j], ends[j]).powi(2) + e2).powi(2);
                    if j == 5 || j == 8 {
                        let k = ((x.x.abs() - (sh.x - 0.035 * h)) / (0.045 * h)).clamp(0.0, 1.0);
                        wt *= k * k * (3.0 - 2.0 * k) + 1e-4;
                        if x.y < sh.y - 0.06 * h && x.x.abs() < sh.x + 0.02 * h {
                            wt *= 1e-3;
                        }
                    }
                    (j as u8, wt)
                })
                .collect();
            c.sort_by(|a, b| b.1.total_cmp(&a.1));
            let s: f32 = c.iter().take(3).map(|q| q.1).sum();
            let g = |i: usize| c.get(i).map_or((0, 0.0), |q| (q.0, q.1 / s));
            [g(0), g(1), g(2)]
        })
        .collect();
    let w = {
        let n = v.len();
        let mut dense: Vec<[f32; 17]> = w
            .iter()
            .map(|q| {
                let mut d = [0.0f32; 17];
                for (b, x) in q {
                    d[*b as usize] += *x;
                }
                d
            })
            .collect();
        let mut nb: Vec<Vec<u32>> = vec![vec![]; n];
        for f in &t {
            for k in 0..3 {
                let (a, b) = (f[k], f[(k + 1) % 3]);
                if !nb[a as usize].contains(&b) {
                    nb[a as usize].push(b);
                }
                if !nb[b as usize].contains(&a) {
                    nb[b as usize].push(a);
                }
            }
        }
        for _ in 0..10 {
            let prev = dense.clone();
            for i in 0..n {
                if nb[i].is_empty() {
                    continue;
                }
                let mut avg = [0.0f32; 17];
                for j in &nb[i] {
                    for b in 0..17 {
                        avg[b] += prev[*j as usize][b];
                    }
                }
                let k = 1.0 / nb[i].len() as f32;
                let x = v[i];
                for b in 0..17 {
                    let mut val = prev[i][b] * 0.5 + avg[b] * k * 0.5;
                    if (x.x > 0.02 * h && right.contains(&b)) || (x.x < -0.02 * h && left.contains(&b)) {
                        val = 0.0;
                    }
                    dense[i][b] = val;
                }
            }
        }
        dense
            .iter()
            .map(|d| {
                let mut c: Vec<(u8, f32)> = d.iter().enumerate().map(|(b, x)| (b as u8, *x)).collect();
                c.sort_by(|a, b| b.1.total_cmp(&a.1));
                let s: f32 = c.iter().take(3).map(|q| q.1).sum::<f32>().max(1e-6);
                let g = |i: usize| (c[i].0, c[i].1 / s);
                [g(0), g(1), g(2)]
            })
            .collect::<Vec<[(u8, f32); 3]>>()
    };
    let f3 = |q: Vec3| q.to_array();
    Some(Rig {
        name,
        v: v.iter().map(|q| f3(*q)).collect(),
        t,
        cols,
        w,
        p: p.iter().map(|q| f3(*q)).collect(),
        ends: ends.iter().map(|q| f3(*q)).collect(),
        rigged: false,
    })
}
fn build_human(r: &Rig) -> Option<Human> {
    if r.p.len() != 17
        || r.ends.len() != 17
        || r.w.len() != r.v.len()
        || r.v.len() < 100
        || r.t.iter().any(|f| f.iter().any(|i| *i as usize >= r.v.len()))
    {
        return None;
    }
    let v: Vec<Vec3> = r.v.iter().map(|q| Vec3::from(*q)).collect();
    let t = r.t.clone();
    let w = r.w.clone();
    let cols = (r.cols.len() == t.len()).then(|| r.cols.clone());
    let p: [Vec3; 17] = std::array::from_fn(|j| Vec3::from(r.p[j]));
    let ends: [Vec3; 17] = std::array::from_fn(|j| Vec3::from(r.ends[j]));
    let h = v.iter().fold(0.0f32, |m, q| m.max(q.y));
    let band = |v: &[Vec3], y0: f32, y1: f32, f: &dyn Fn(&Vec3) -> bool| -> Vec<Vec3> {
        v.iter().filter(|p| p.y >= y0 * h && p.y <= y1 * h && f(p)).copied().collect()
    };
    let mx = |q: Vec3| Vec3::new(-q.x, q.y, q.z);
    let tw = (p[5].x - 0.02 * h).max(0.05 * h);
    let mut off = [Vec3::ZERO; 17];
    let mut q = [Quat::IDENTITY; 17];
    off[0] = p[0];
    for j in [1, 2, 3, 4] {
        off[j] = p[j] - p[j - 1];
    }
    off[5] = p[5] - p[2];
    off[8] = p[8] - p[2];
    off[11] = p[11] - p[0];
    off[14] = p[14] - p[0];
    for (a, b2, c, e) in [(5, 6, 7, 10usize), (8, 9, 10, 7)] {
        let _ = e;
        off[b2] = Vec3::new(0.0, -(p[b2] - p[a]).length(), 0.0);
        off[c] = Vec3::new(0.0, -(p[c] - p[b2]).length(), 0.0);
        q[a] = Quat::from_rotation_arc(-Vec3::Y, (p[b2] - p[a]).normalize_or(-Vec3::Y));
        q[b2] = Quat::from_rotation_arc(-Vec3::Y, q[a].inverse() * (p[c] - p[b2]).normalize_or(-Vec3::Y));
        q[c] = Quat::from_rotation_arc(-Vec3::Y, (q[a] * q[b2]).inverse() * (ends[c] - p[c]).normalize_or(-Vec3::Y));
    }
    for (a, b2, c) in [(11, 12, 13usize), (14, 15, 16)] {
        off[b2] = Vec3::new(0.0, -(p[b2] - p[a]).length(), 0.0);
        off[c] = Vec3::new(0.0, -(p[c] - p[b2]).length(), 0.0);
        q[a] = Quat::from_rotation_arc(-Vec3::Y, (p[b2] - p[a]).normalize_or(-Vec3::Y));
        q[b2] = Quat::from_rotation_arc(-Vec3::Y, q[a].inverse() * (p[c] - p[b2]).normalize_or(-Vec3::Y));
        q[c] = Quat::from_rotation_arc(
            Vec3::new(0.0, -0.3, 1.0).normalize_or(-Vec3::Y),
            (q[a] * q[b2]).inverse() * (ends[c] - p[c]).normalize_or(-Vec3::Y),
        );
    }
    let bind = fk_h(&off, Mat4::IDENTITY, |j| q[j], &[Vec3::ONE; 17]);
    let inv_bind = bind.map(|m| m.inverse());
    let dom = t.iter().map(|f| w[f[0] as usize][0].0).collect();
    let n = normals(&v, &t);
    let far = |y0: f32, y1: f32, f: &dyn Fn(&Vec3) -> bool, front: bool| {
        band(&v, y0, y1, f).into_iter().max_by(|a, b| if front { a.z.total_cmp(&b.z) } else { b.z.total_cmp(&a.z) })
    };
    let mut bulges = vec![];
    if let Some(bp) = far(0.68, 0.78, &|q| q.x > 0.025 * h && q.x < tw, true) {
        for b in [bp, mx(bp)] {
            bulges.push((0u8, b, 0.055 * h));
        }
    }
    if let Some(gp) = far(0.44, 0.54, &|q| q.x > 0.01 * h && q.x < 0.14 * h, false) {
        for b in [gp, mx(gp)] {
            bulges.push((1u8, b, 0.07 * h));
        }
    }
    if let Some(cp) = far(0.44, 0.52, &|q| q.x.abs() < 0.025 * h, true) {
        bulges.push((2u8, cp - Vec3::Z * 0.01 * h - Vec3::Y * 0.005 * h, 0.032 * h));
    }
    Some(Human { v, n, t, w, dom, h, off, inv_bind, ends, bulges, cols })
}
fn fk_h(off: &[Vec3; 17], base: Mat4, q: impl Fn(usize) -> Quat, s: &[Vec3; 17]) -> [Mat4; 17] {
    let mut w = [Mat4::IDENTITY; 17];
    for j in 0..17 {
        let (par, ps) = if J[j].0 < 0 { (base, Vec3::ONE) } else { (w[J[j].0 as usize], s[J[j].0 as usize]) };
        w[j] = par * Mat4::from_translation(off[j] * ps) * Mat4::from_quat(q(j));
    }
    w
}
fn human_mats(p: &Prop, h: &Human) -> ([Mat4; 17], [Mat4; 17]) {
    let s: [Vec3; 17] = std::array::from_fn(|j| kfac(p, j));
    let wp = fk_h(&h.off, base_mat(p), |j| jq(p, j), &s);
    (wp, std::array::from_fn(|j| wp[j] * Mat4::from_scale(s[j]) * h.inv_bind[j]))
}
fn bulged(p: &Prop, h: &Human) -> Vec<Vec3> {
    let y = &p.body;
    let amt =
        [y.bust.clamp(0.0, 3.0) * 0.045, (y.glutes.clamp(0.0, 3.0) - 1.0) * 0.045, y.groin.clamp(0.0, 3.0) * 0.02].map(|a| a * h.h / 1.7);
    h.v.iter()
        .enumerate()
        .map(|(i, x)| {
            let mut x = *x;
            for (k, c, r) in &h.bulges {
                let a = amt[*k as usize];
                if a == 0.0 {
                    continue;
                }
                let d = x - *c;
                if *k == 2 {
                    let d2 = d.length_squared();
                    if d2 < 9.0 * r * r {
                        x += h.n[i] * a * (-d2 / (r * r)).exp();
                    }
                    continue;
                }
                let fwd = if *k == 0 { Vec3::Z } else { -Vec3::Z };
                if d.dot(fwd) < -0.6 * r || h.n[i].dot(fwd) < -0.1 {
                    continue;
                }
                let dy = if (*k == 0) == (d.y > 0.0) { d.y * 0.75 } else { d.y * 1.25 };
                let q = (Vec2::new(d.x, dy).length() / r).powi(2);
                if q > 5.0 {
                    continue;
                }
                let dir = (h.n[i] * 0.55 + fwd * 0.45 + if *k == 0 { -Vec3::Y * 0.12 } else { Vec3::ZERO }).normalize_or_zero();
                x += dir * a * (-q * 1.2).exp();
            }
            x
        })
        .collect()
}
fn skin(p: &Prop, h: &Human) -> (Vec<Vec3>, Vec<Vec3>) {
    let (_, m) = human_mats(p, h);
    let rest = bulged(p, h);
    let v: Vec<Vec3> = rest
        .iter()
        .enumerate()
        .map(|(i, x)| h.w[i].iter().filter(|q| q.1 > 0.0).fold(Vec3::ZERO, |acc, (b, wt)| acc + m[*b as usize].transform_point3(*x) * *wt))
        .collect();
    let n = normals(&v, &h.t);
    (v, n)
}
fn import_figure(p: &std::path::Path) -> Result<(Rig, u64), String> {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut tmp = None;
    let name = p.file_stem().map_or_else(|| "Figure".into(), |s| s.to_string_lossy().to_string());
    let src = if ext == "fbx" && crate::import::convert::engine_bin().is_some() {
        let out = crate::import::convert::fbx_to_glb(p)?;
        tmp = Some(out.clone());
        out
    } else if matches!(ext.as_str(), "fbx" | "blend" | "dae") {
        let out = std::env::temp_dir().join(format!("kiln_figure_{}.glb", std::process::id()));
        let py = "import bpy, sys\na = sys.argv[sys.argv.index('--') + 1:]\nsrc, out = a[0], a[1]\next = src.lower().rsplit('.', 1)[-1]\nif ext == 'fbx': bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.fbx(filepath=src)\nelif ext == 'dae': bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.wm.collada_import(filepath=src)\nfor ob in bpy.data.objects:\n    if ob.type == 'ARMATURE': ob.data.pose_position = 'REST'\nbpy.ops.export_scene.gltf(filepath=out, export_format='GLB', export_apply=True, export_animations=False, export_skins=True)\n";
        let mut cmd = crate::engine_command::engine_command(crate::blender::program());
        cmd.arg("-b");
        if ext == "blend" {
            cmd.arg(p);
        }
        cmd.args(["--python-expr", py, "--"]).arg(p).arg(&out);
        let st =
            cmd.output().map_err(|_| "Reading .fbx, .blend and .dae needs Blender installed (or export the model as .glb)".to_string())?;
        if !out.exists() {
            return Err(format!(
                "Blender couldn't convert {}: {}",
                p.display(),
                String::from_utf8_lossy(&st.stderr).lines().last().unwrap_or("")
            ));
        }
        tmp = Some(out.clone());
        out
    } else {
        p.to_path_buf()
    };
    if let Ok(mut g) = VRM_ROLES.lock() {
        g.clear();
        if matches!(src.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(), Some("glb" | "vrm")) {
            if let Ok(b) = std::fs::read(&src) {
                if let Some(v) = crate::import::vrm::parse(&b) {
                    *g = crate::import::vrm::roles(&b, &v);
                }
            }
        }
    }
    let rig = if matches!(src.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(), Some("glb" | "gltf" | "vrm")) {
        let mut sc = crate::tabs::build::model::BuildScene::default();
        let mut sh = crate::tabs::Shared::default();
        let r = crate::tabs::build::import::import_file(&mut sc, &mut sh, &src).map_err(|e| e.to_string());
        if let Some(t) = &tmp {
            let _ = std::fs::remove_file(t);
        }
        r?;
        match rig_from_scene(&sc, &sh, &name) {
            Some(r) => r,
            None => {
                let m = rooms::mesh_from_scene(&sc, &sh, None, &name);
                let (v, t, c) = weld(&m);
                fit_rig(v, t, c, name.clone()).ok_or(NO_FIT)?
            }
        }
    } else {
        let m = rooms::mesh_from_file(&src)?;
        let (v, t, c) = weld(&m);
        fit_rig(v, t, c, name.clone()).ok_or(NO_FIT)?
    };
    let key = register(&rig).ok_or(NO_FIT)?;
    Ok((rig, key))
}
const NO_FIT: &str =
    "Couldn't find the arms and legs: a model without a skeleton should stand upright in a T- or A-pose, arms away from the body";
fn tip_of(p: &Prop, w: &[Mat4; 17], j: usize) -> Vec3 {
    if p.figure > 0 {
        if let Some(h) = body_of(p) {
            return human_mats(p, h).1[j].transform_point3(h.ends[j]);
        }
    }
    w[j].transform_point3(Vec3::from(J[j].2) * 2.0)
}

struct T {
    v: [Vec3; 3],
    n: [Vec3; 3],
    c: [f32; 3],
    id: u32,
    env: u8,
}
fn unit_sphere() -> &'static [[Vec3; 3]] {
    static S: OnceLock<Vec<[Vec3; 3]>> = OnceLock::new();
    S.get_or_init(|| {
        let (seg, rings) = (16, 10);
        let p = |i: usize, r: usize| {
            let (a, b) = (i as f32 / seg as f32 * std::f32::consts::TAU, r as f32 / rings as f32 * std::f32::consts::PI);
            Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin())
        };
        let mut v = vec![];
        for r in 0..rings {
            for i in 0..seg {
                let (a, b, c, d) = (p(i, r), p(i + 1, r), p(i + 1, r + 1), p(i, r + 1));
                if r > 0 {
                    v.push([a, b, c]);
                }
                if r + 1 < rings {
                    v.push([a, c, d]);
                }
            }
        }
        v
    })
}
fn rgbf(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| v as f32 / 255.0)
}
fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] * (1.0 - k) + b[i] * k)
}
const EMBER: [f32; 3] = [1.0, 0.55, 0.25];
struct Emit<'a> {
    out: &'a mut Vec<T>,
    m: Mat4,
    nm: Mat3,
    c: [f32; 3],
    id: u32,
}
impl Emit<'_> {
    fn new(out: &mut Vec<T>, m: Mat4, c: [f32; 3], id: u32) -> Emit<'_> {
        Emit { out, m, nm: Mat3::from_mat4(m).inverse().transpose(), c, id }
    }
    fn tri(&mut self, v: [Vec3; 3], n: [Vec3; 3]) {
        let v = v.map(|p| self.m.transform_point3(p));
        let n = n.map(|q| (self.nm * q).normalize_or_zero());
        self.out.push(T { v, n, c: self.c, id: self.id, env: 0 });
    }
    fn flat(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.tri([a, b, c], [n; 3]);
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.flat(a, b, c);
        self.flat(a, c, d);
    }
    fn cuboid(&mut self, lo: [f32; 3], hi: [f32; 3]) {
        let p = |i: usize| {
            Vec3::new(if i & 1 > 0 { hi[0] } else { lo[0] }, if i & 2 > 0 { hi[1] } else { lo[1] }, if i & 4 > 0 { hi[2] } else { lo[2] })
        };
        for f in [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]] {
            self.quad(p(f[0]), p(f[1]), p(f[2]), p(f[3]));
        }
    }
    fn ellipsoid(&mut self, c: Vec3, r: Vec3) {
        for t in unit_sphere() {
            self.tri(t.map(|u| c + u * r), t.map(|u| u / r));
        }
    }
    fn cylinder(&mut self, c: Vec3, r: f32, h: f32) {
        let n = 24;
        let at = |i: usize| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            Vec3::new(a.cos(), 0.0, a.sin())
        };
        for i in 0..n {
            let (a, b) = (at(i), at(i + 1));
            let (a0, b0, a1, b1) = (c + a * r, c + b * r, c + a * r + Vec3::Y * h, c + b * r + Vec3::Y * h);
            self.tri([a0, b0, b1], [a, b, b]);
            self.tri([a0, b1, a1], [a, b, a]);
            self.tri([c + Vec3::Y * h, a1, b1], [Vec3::Y; 3]);
            self.tri([c, b0, a0], [-Vec3::Y; 3]);
        }
    }
}
fn prop_tris(out: &mut Vec<T>, p: &Prop, pi: usize, meshes: &[Arc<Mesh>], sel_id: u32) {
    let base = rgbf(p.color);
    let idp = (pi as u32 + 1) << 5;
    if is_mann(p) && p.figure > 0 {
        if let Some(h) = body_of(p) {
            let (v, n) = skin(p, h);
            let plain = p.color == [255, 255, 255];
            for (k, t) in h.t.iter().enumerate() {
                let id = idp | (h.dom[k] as u32 + 1);
                let own = h.cols.as_ref().map(|c| rgbf(c[k]));
                let b0 = match own {
                    Some(o) if plain => o,
                    Some(o) => [0, 1, 2].map(|i| o[i] * base[i]),
                    None => base,
                };
                let c = if id == sel_id { mix(b0, EMBER, 0.5) } else { b0 };
                out.push(T { v: t.map(|i| v[i as usize]), n: t.map(|i| n[i as usize]), c, id, env: 0 });
            }
            let rest = bulged(p, h);
            let (_, m) = human_mats(p, h);
            for pc in look::pieces(p, h, &rest) {
                let sv: Vec<Vec3> =
                    pc.v.iter()
                        .zip(&pc.w)
                        .map(|(x, w)| {
                            w.iter().filter(|q| q.1 > 0.0).fold(Vec3::ZERO, |a, (b, wt)| a + m[*b as usize].transform_point3(*x) * *wt)
                        })
                        .collect();
                let sn: Vec<Vec3> =
                    pc.n.iter()
                        .zip(&pc.w)
                        .map(|(x, w)| {
                            w.iter()
                                .filter(|q| q.1 > 0.0)
                                .fold(Vec3::ZERO, |a, (b, wt)| a + Mat3::from_mat4(m[*b as usize]) * *x * *wt)
                                .normalize_or_zero()
                        })
                        .collect();
                for (k, t) in pc.t.iter().enumerate() {
                    let id = idp | (pc.src[k] as u32 + 1);
                    let c = if id == sel_id { mix(pc.color, EMBER, 0.5) } else { pc.color };
                    out.push(T { v: t.map(|i| sv[i as usize]), n: t.map(|i| sn[i as usize]), c, id, env: 0 });
                    if pc.double {
                        out.push(T {
                            v: [sv[t[0] as usize], sv[t[2] as usize], sv[t[1] as usize]],
                            n: [-sn[t[0] as usize], -sn[t[2] as usize], -sn[t[1] as usize]],
                            c,
                            id,
                            env: 0,
                        });
                    }
                }
            }
            return;
        }
    }
    if is_mann(p) {
        let w = fk(p);
        for j in 0..17 {
            let id = idp | (j as u32 + 1);
            let col = if id == sel_id { mix(base, EMBER, 0.5) } else { base };
            let (c, r) = shape(p, j);
            let mut e = Emit::new(out, w[j], col, id);
            e.ellipsoid(c, r);
            for (xc, xr) in extras(p, j) {
                e.ellipsoid(xc, xr);
            }
            if J[j].4 > 0.0 {
                e.c = mix(col, [0.2, 0.15, 0.1], 0.18);
                e.ellipsoid(Vec3::ZERO, Vec3::splat(J[j].4 * p.build.clamp(0.6, 1.6).sqrt()));
            }
        }
        return;
    }
    let mut e = Emit::new(out, base_mat(p), base, idp);
    if let Some(m) = p.mesh {
        if let Some(ms) = meshes.get(m) {
            let plain = p.color == [255, 255, 255];
            for (t, c) in ms.tris.iter().zip(&ms.cols) {
                let cc = rgbf(*c);
                e.c = if plain { cc } else { [0, 1, 2].map(|i| cc[i] * base[i]) };
                e.flat(Vec3::new(t[0], t[1], t[2]), Vec3::new(t[3], t[4], t[5]), Vec3::new(t[6], t[7], t[8]));
            }
        }
        return;
    }
    match p.kind {
        2 => e.cylinder(Vec3::ZERO, 0.25, 0.5),
        3 => e.ellipsoid(Vec3::new(0.0, 0.25, 0.0), Vec3::splat(0.25)),
        4 => {
            let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
            let (a, b, c, d, f, g) =
                (v(-0.3, 0.0, 0.5), v(0.3, 0.0, 0.5), v(0.3, 0.0, -0.5), v(-0.3, 0.0, -0.5), v(-0.3, 0.5, -0.5), v(0.3, 0.5, -0.5));
            e.quad(a, b, c, d);
            e.quad(d, c, g, f);
            e.quad(a, f, g, b);
            e.flat(a, d, f);
            e.flat(b, g, c);
        }
        5 => {
            for i in 0..4 {
                let z1 = 0.56 - i as f32 * 0.28;
                e.cuboid([-0.45, 0.0, z1 - 0.28], [0.45, (i + 1) as f32 * 0.18, z1]);
            }
        }
        6 => e.cuboid([-1.0, 0.0, -0.05], [1.0, 2.5, 0.05]),
        7 => {
            e.cuboid([-0.22, 0.38, -0.22], [0.22, 0.42, 0.22]);
            for (x, z) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                e.cuboid([x - 0.018, 0.0, z - 0.018], [x + 0.018, 0.38, z + 0.018]);
            }
            e.cuboid([-0.22, 0.42, -0.22], [0.22, 0.9, -0.185]);
        }
        8 => {
            e.cylinder(Vec3::new(0.0, 0.6, 0.0), 0.17, 0.04);
            for (x, z) in [(-0.1, -0.1), (0.1, -0.1), (-0.1, 0.1), (0.1, 0.1)] {
                e.cuboid([x - 0.015, 0.0, z - 0.015], [x + 0.015, 0.6, z + 0.015]);
            }
        }
        9 => {
            e.cuboid([-0.6, 0.71, -0.4], [0.6, 0.75, 0.4]);
            for (x, z) in [(-0.55, -0.35), (0.55, -0.35), (-0.55, 0.35), (0.55, 0.35)] {
                e.cuboid([x - 0.025, 0.0, z - 0.025], [x + 0.025, 0.71, z + 0.025]);
            }
        }
        10 => {
            e.cuboid([-0.7, 0.0, -1.0], [0.7, 0.3, 1.0]);
            e.cuboid([-0.68, 0.3, -0.98], [0.68, 0.5, 0.98]);
            e.cuboid([-0.7, 0.0, -1.06], [0.7, 1.0, -1.0]);
            e.cuboid([-0.5, 0.5, -0.95], [0.5, 0.6, -0.6]);
        }
        11 => {
            e.cuboid([-1.0, 0.0, -0.45], [1.0, 0.42, 0.45]);
            e.cuboid([-1.0, 0.42, -0.45], [1.0, 0.85, -0.25]);
            e.cuboid([-1.0, 0.42, -0.45], [-0.85, 0.62, 0.45]);
            e.cuboid([0.85, 0.42, -0.45], [1.0, 0.62, 0.45]);
        }
        _ => e.cuboid([-0.25, 0.0, -0.25], [0.25, 0.5, 0.25]),
    }
}
fn env_tris(sc: &Scene, out: &mut Vec<T>) {
    let (fc, wc) = (rgbf(sc.floor), rgbf(sc.walls));
    let mut q = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3, env: u8, col: [f32; 3]| {
        out.push(T { v: [a, b, c], n: [n; 3], c: col, id: 0, env });
        out.push(T { v: [a, c, d], n: [n; 3], c: col, id: 0, env });
    };
    let v = Vec3::new;
    match sc.set {
        0 => {
            let (lo, hi, h) = (-2.5, 8.0, 3.2);
            q(v(lo, 0.0, lo), v(hi, 0.0, lo), v(hi, 0.0, hi), v(lo, 0.0, hi), Vec3::Y, 1, fc);
            q(v(lo, 0.0, lo), v(hi, 0.0, lo), v(hi, h, lo), v(lo, h, lo), Vec3::Z, 2, wc);
            q(v(lo, 0.0, lo), v(lo, 0.0, hi), v(lo, h, hi), v(lo, h, lo), Vec3::X, 3, wc);
        }
        3 => {
            let (x, z, h) = (3.0, 2.5, 2.7);
            q(v(-x, 0.0, -z), v(x, 0.0, -z), v(x, 0.0, z), v(-x, 0.0, z), Vec3::Y, 1, fc);
            q(v(-x, 0.0, -z), v(x, 0.0, -z), v(x, h, -z), v(-x, h, -z), Vec3::Z, 2, wc);
            q(v(-x, 0.0, z), v(x, 0.0, z), v(x, h, z), v(-x, h, z), -Vec3::Z, 4, wc);
            q(v(-x, 0.0, -z), v(-x, 0.0, z), v(-x, h, z), v(-x, h, -z), Vec3::X, 3, wc);
            q(v(x, 0.0, -z), v(x, 0.0, z), v(x, h, z), v(x, h, -z), -Vec3::X, 5, wc);
        }
        _ => {
            let s = 20.0;
            q(v(-s, 0.0, -s), v(s, 0.0, -s), v(s, 0.0, s), v(-s, 0.0, s), Vec3::Y, 1, fc);
        }
    }
}
fn cam_of(v: &View) -> Cam {
    let (y, p) = (v.yaw.to_radians(), v.pitch.clamp(-89.0, 89.0).to_radians());
    let fwd = Vec3::new(y.sin() * p.cos(), p.sin(), -y.cos() * p.cos());
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    Cam { eye: Vec3::from(v.pos), fwd, right, up, f: 1.0 / (v.fov.clamp(15.0, 110.0).to_radians() * 0.5).tan() }
}
fn sun_dir(sc: &Scene) -> Vec3 {
    let (y, h) = (sc.sun[0].to_radians(), sc.sun[1].clamp(5.0, 89.0).to_radians());
    Vec3::new(y.sin() * h.cos(), h.sin(), y.cos() * h.cos())
}

struct Smap {
    sx: Vec3,
    sy: Vec3,
    l: Vec3,
    lo: Vec2,
    k: f32,
    n: usize,
    d: Vec<f32>,
}
impl Smap {
    fn new(tris: &[T], l: Vec3) -> Option<Smap> {
        let sx = if l.y.abs() > 0.99 { Vec3::X } else { l.cross(Vec3::Y).normalize() };
        let sy = sx.cross(l);
        let n = 1024;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for t in tris.iter().filter(|t| t.env == 0) {
            for p in t.v {
                let q = Vec2::new(p.dot(sx), p.dot(sy));
                lo = lo.min(q);
                hi = hi.max(q);
            }
        }
        if lo.x > hi.x {
            return None;
        }
        lo -= Vec2::splat(0.1);
        hi += Vec2::splat(0.1);
        let k = n as f32 / (hi - lo).max_element();
        let mut d = vec![f32::MIN; n * n];
        for t in tris.iter().filter(|t| t.env == 0) {
            let s = t.v.map(|p| (Vec2::new(p.dot(sx), p.dot(sy)) - lo) * k);
            let z = t.v.map(|p| p.dot(l));
            let area = (s[1] - s[0]).perp_dot(s[2] - s[0]);
            if area.abs() < 1e-9 {
                continue;
            }
            let (x0, x1) = (
                s.iter().map(|q| q.x).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.x).fold(f32::MIN, f32::max).ceil() as usize).min(n),
            );
            let (y0, y1) = (
                s.iter().map(|q| q.y).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.y).fold(f32::MIN, f32::max).ceil() as usize).min(n),
            );
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = (s[2] - s[1]).perp_dot(q - s[1]) / area;
                    let w1 = (s[0] - s[2]).perp_dot(q - s[2]) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let zz = w0 * z[0] + w1 * z[1] + w2 * z[2];
                    let i = y * n + x;
                    if zz > d[i] {
                        d[i] = zz;
                    }
                }
            }
        }
        Some(Smap { sx, sy, l, lo, k, n, d })
    }
    fn lit(&self, p: Vec3) -> f32 {
        let q = (Vec2::new(p.dot(self.sx), p.dot(self.sy)) - self.lo) * self.k;
        let z = p.dot(self.l) + 0.03;
        let mut sum = 0.0;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (q.x as i32 + dx * 2, q.y as i32 + dy * 2);
                let lit = x < 0 || y < 0 || x >= self.n as i32 || y >= self.n as i32 || self.d[y as usize * self.n + x as usize] <= z;
                sum += lit as i32 as f32;
            }
        }
        sum / 9.0
    }
}

fn render(sc: &Scene, meshes: &[Arc<Mesh>], w: usize, h: usize, sel: Option<usize>, sel_id: u32) -> (Vec<u8>, Vec<u32>) {
    let cam = cam_of(&sc.view);
    let aspect = w as f32 / h as f32;
    let line = sc.style == 1;
    let mut tris = vec![];
    env_tris(sc, &mut tris);
    for (i, p) in sc.props.iter().enumerate() {
        prop_tris(&mut tris, p, i, meshes, sel_id);
    }
    let l = sun_dir(sc);
    let smap = if sc.shadows && !line { Smap::new(&tris, l) } else { None };
    let bg = if line || sc.set == 2 { [1.0; 3] } else { [0.83, 0.84, 0.86] };
    let mut zbuf = vec![f32::MAX; w * h];
    let mut out = vec![bg; w * h];
    let mut ids = vec![0u32; w * h];
    let mut surf = vec![0u32; w * h];
    let mut nbuf = vec![Vec3::ZERO; w * h];
    let px_k = 1.0 / (cam.f * h as f32 * 0.5);
    let shade = |p: Vec3, n: Vec3, t: &T, z: f32| -> [f32; 3] {
        let mut g = 1.0f32;
        if sc.grid && t.env > 0 {
            let pw = z * px_k * 0.8;
            let on = |v: f32, s: f32| {
                let r = v / s;
                (r - r.round()).abs() * s < pw
            };
            let (a, b) = match t.env {
                1 => (p.x, p.z),
                2 | 4 => (p.x, p.y),
                _ => (p.z, p.y),
            };
            let fade = |s: f32| (1.0 - (pw / s - 0.03) / 0.06).clamp(0.0, 1.0) * (1.0 - (z - 9.0) / 9.0).clamp(0.0, 1.0);
            if on(a, 1.0) || on(b, 1.0) {
                g = 1.0 - (1.0 - if line { 0.62 } else { 0.68 }) * fade(1.0);
            } else if on(a, 0.5) || on(b, 0.5) {
                g = 1.0 - (1.0 - if line { 0.82 } else { 0.84 }) * fade(0.5);
            }
        }
        if line {
            return [g; 3];
        }
        let sh = smap.as_ref().map_or(1.0, |s| s.lit(p));
        let lam = n.dot(l).max(0.0);
        let sky = n.y * 0.5 + 0.5;
        let k = 0.5 + 0.55 * lam * sh + 0.12 * sky;
        t.c.map(|c| (c * g * k).min(1.0))
    };
    let near = 0.03;
    struct Flat<'a> {
        t: &'a T,
        s: [Vec2; 3],
        iz: [f32; 3],
        b: [Vec3; 3],
        sid: u32,
        area: f32,
        x: (usize, usize),
        y: (usize, usize),
    }
    let mut flat: Vec<Flat> = Vec::with_capacity(tris.len());
    for t in &tris {
        if t.env > 0 && (cam.eye - t.v[0]).dot(t.n[0]) < 0.0 {
            continue;
        }
        let vs: Vec<(Vec3, usize)> = (0..3).map(|i| (cam.view(t.v[i]), i)).collect();
        let mut poly: Vec<(Vec3, Vec3)> = vec![];
        let bw = [Vec3::X, Vec3::Y, Vec3::Z];
        for i in 0..3 {
            let (a, b) = (vs[i], vs[(i + 1) % 3]);
            if a.0.z >= near {
                poly.push((a.0, bw[a.1]));
            }
            if (a.0.z >= near) != (b.0.z >= near) {
                let k = (near - a.0.z) / (b.0.z - a.0.z);
                poly.push((a.0 + (b.0 - a.0) * k, bw[a.1] + (bw[b.1] - bw[a.1]) * k));
            }
        }
        if poly.len() < 3 {
            continue;
        }
        let sid = if t.env > 0 { t.env as u32 } else { t.id };
        let proj = |v: Vec3| Vec2::new((v.x / v.z * cam.f / aspect * 0.5 + 0.5) * w as f32, (0.5 - v.y / v.z * cam.f * 0.5) * h as f32);
        for k in 1..poly.len() - 1 {
            let tri = [poly[0], poly[k], poly[k + 1]];
            let s = tri.map(|v| proj(v.0));
            let iz = tri.map(|v| 1.0 / v.0.z);
            let area = (s[1] - s[0]).perp_dot(s[2] - s[0]);
            if area.abs() < 1e-7 {
                continue;
            }
            let (x0, x1) = (
                s.iter().map(|q| q.x).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.x).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(w),
            );
            let (y0, y1) = (
                s.iter().map(|q| q.y).fold(f32::MAX, f32::min).floor().max(0.0) as usize,
                (s.iter().map(|q| q.y).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(h),
            );
            if x0 < x1 && y0 < y1 {
                flat.push(Flat { t, s, iz, b: [tri[0].1, tri[1].1, tri[2].1], sid, area, x: (x0, x1), y: (y0, y1) });
            }
        }
    }
    const BAND: usize = 24;
    zbuf.par_chunks_mut(w * BAND)
        .zip(out.par_chunks_mut(w * BAND))
        .zip(ids.par_chunks_mut(w * BAND))
        .zip(surf.par_chunks_mut(w * BAND))
        .zip(nbuf.par_chunks_mut(w * BAND))
        .enumerate()
        .for_each(|(band, ((((zbuf, out), ids), surf), nbuf))| {
            let top = band * BAND;
            let end = top + zbuf.len() / w;
            for f in &flat {
                let (y0, y1) = (f.y.0.max(top), f.y.1.min(end));
                if y0 >= y1 {
                    continue;
                }
                let (s, t, iz, area) = (f.s, f.t, f.iz, f.area);
                for y in y0..y1 {
                    for x in f.x.0..f.x.1 {
                        let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let w0 = (s[2] - s[1]).perp_dot(q - s[1]) / area;
                        let w1 = (s[0] - s[2]).perp_dot(q - s[2]) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                            continue;
                        }
                        let z = 1.0 / (w0 * iz[0] + w1 * iz[1] + w2 * iz[2]);
                        let i = (y - top) * w + x;
                        if z >= zbuf[i] {
                            continue;
                        }
                        zbuf[i] = z;
                        let b = (f.b[0] * (w0 * iz[0]) + f.b[1] * (w1 * iz[1]) + f.b[2] * (w2 * iz[2])) * z;
                        let wp = t.v[0] * b.x + t.v[1] * b.y + t.v[2] * b.z;
                        let mut n = (t.n[0] * b.x + t.n[1] * b.y + t.n[2] * b.z).normalize_or_zero();
                        if n.dot(cam.eye - wp) < 0.0 && t.env == 0 {
                            n = -n;
                        }
                        out[i] = shade(wp, n, t, z);
                        ids[i] = t.id;
                        surf[i] = f.sid;
                        nbuf[i] = n;
                    }
                }
            }
        });
    let mut px = vec![0u8; w * h * 4];
    let r = if line { ((w as f32 / 1100.0).round() as i32).max(1) } else { 1 };
    let sel_k = sel.map(|s| s as u32 + 1);
    px.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        for x in 0..w {
            let i = y * w + x;
            let z = zbuf[i];
            let mut edge = 0.0f32;
            let nb = |dx: i32, dy: i32| {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                (nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32).then(|| ny as usize * w + nx as usize)
            };
            if line {
                'n: for dy in -r..=r {
                    for dx in -r..=r {
                        if let Some(j) = nb(dx, dy) {
                            if surf[i] == 0 && surf[j] == 0 {
                                continue;
                            }
                            if surf[i] != surf[j] || (zbuf[j] - z).abs() > 0.03 * z.min(zbuf[j]) || nbuf[i].dot(nbuf[j]) < 0.8 {
                                edge = 1.0;
                                break 'n;
                            }
                        }
                    }
                }
            } else {
                for (dx, dy) in [(1, 0), (0, 1)] {
                    if let Some(j) = nb(dx, dy) {
                        if (ids[i] >> 5) != (ids[j] >> 5) && (ids[i] != 0 || ids[j] != 0) {
                            edge = 0.45;
                        } else if ids[i] != ids[j] && (zbuf[j] - z).abs() > 0.01 * z.min(zbuf[j]) {
                            edge = edge.max(0.25);
                        }
                    }
                }
            }
            if let Some(sk) = sel_k {
                if [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dy)| nb(dx, dy).is_some_and(|j| ((ids[i] >> 5) == sk) != ((ids[j] >> 5) == sk)))
                {
                    row[x * 4..x * 4 + 4].copy_from_slice(&[255, 166, 92, 255]);
                    continue;
                }
            }
            let c = out[i];
            row[x * 4..x * 4 + 4]
                .copy_from_slice(&[0, 1, 2, 3].map(|k| if k == 3 { 255 } else { ((c[k] * (1.0 - edge)).clamp(0.0, 1.0) * 255.0) as u8 }));
        }
    });
    (px, ids)
}

#[derive(Clone, Copy, PartialEq)]
enum Pad {
    Plane(usize),
    Free,
    View,
    Uniform,
}
fn snap(v: f32, step: f32) -> f32 {
    (v / step).round() * step
}
fn plane_hit(eye: Vec3, ray: Vec3, at: Vec3, normal: Vec3) -> Option<Vec3> {
    let d = ray.dot(normal);
    if d.abs() < 0.05 {
        return None;
    }
    let t = (at - eye).dot(normal) / d;
    (t > 0.0).then(|| eye + ray * t)
}
fn scale_by(centre: egui::Pos2, from: egui::Pos2, to: egui::Pos2) -> f32 {
    (1.0 + (to.distance(centre) - from.distance(centre)) / 90.0).clamp(0.05, 20.0)
}
fn inside_quad(q: egui::Pos2, pts: &[egui::Pos2]) -> bool {
    let side = |i: usize| {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)
    };
    (0..pts.len()).all(|i| side(i) >= 0.0) || (0..pts.len()).all(|i| side(i) <= 0.0)
}
#[derive(Clone, Copy, PartialEq)]
enum Carry {
    Prop(u8),
    Mesh(usize),
    Figure(u8),
    Custom(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Drag {
    GMove(usize, Vec3),
    GTurn(usize, Option<usize>, Vec3, f32),
    Move(usize, Vec2),
    Lift(usize),
    Turn(usize),
    Joint(usize, usize),
    Twist(usize, usize),
    Reach(usize, usize, Vec3),
    Orbit(Vec3),
    Pan,
    GPlane(usize, Vec3),
    GScale(usize, Option<usize>),
}
#[derive(Clone, Copy, Default)]
struct Grabbed {
    pos: [f32; 3],
    size: [f32; 3],
    height: f32,
    turned: f32,
    applied: f32,
    centre: Vec3,
}
pub struct Pose {
    grabbed: Grabbed,
    gizmo: u8,
    figures: Vec<(u64, Arc<Rig>)>,
    pending: Option<std::sync::mpsc::Receiver<Result<(Rig, u64), String>>>,
    doc: Doc,
    seen: Doc,
    last: Doc,
    undo: Vec<Doc>,
    redo: Vec<Doc>,
    rev: u64,
    meshes: Vec<Arc<Mesh>>,
    sel: Option<usize>,
    joint: Option<usize>,
    drag: Option<Drag>,
    flying: bool,
    speed: f32,
    carry: Option<Carry>,
    from_model: bool,
    tex: Option<(egui::TextureHandle, (u64, usize, Option<usize>, Option<usize>))>,
    ids: Vec<u32>,
    todo: Vec<&'static str>,
    last_body: (Body, f32, Option<usize>),
    insp: u8,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Pose::fresh())
}
fn still(d: &Doc) -> Doc {
    let mut d = d.clone();
    for s in &mut d.scenes {
        s.view = View::default();
    }
    d
}
impl Pose {
    fn fresh() -> Pose {
        Pose {
            grabbed: Grabbed::default(),
            gizmo: 0,
            figures: vec![],
            pending: None,
            doc: Doc::default(),
            seen: Doc::default(),
            last: Doc::default(),
            undo: vec![],
            redo: vec![],
            rev: 0,
            meshes: vec![],
            sel: None,
            joint: None,
            drag: None,
            flying: false,
            speed: 2.0,
            carry: None,
            from_model: false,
            tex: None,
            ids: vec![],
            todo: vec![],
            last_body: (Body::default(), 1.75, None),
            insp: 0,
        }
    }
    fn cur(&self) -> usize {
        self.doc.cur.min(self.doc.scenes.len().saturating_sub(1))
    }
    fn sc(&self) -> &Scene {
        &self.doc.scenes[self.cur()]
    }
    fn sc_mut(&mut self) -> &mut Scene {
        let c = self.cur();
        &mut self.doc.scenes[c]
    }
    fn label(&self, p: &Prop) -> String {
        match p.mesh {
            Some(m) => self.meshes.get(m).map_or_else(|| "Missing mesh".into(), |m| m.name.clone()),
            None if is_mann(p) && p.figure == 9 => {
                self.figures.iter().find(|f| f.0 == p.custom).map_or_else(|| "Missing figure".into(), |f| f.1.name.clone())
            }
            None if is_mann(p) => FIGS[p.figure as usize % FIGS.len()].into(),
            None => PROPS[p.kind as usize % PROPS.len()].into(),
        }
    }
    fn spot(&self) -> Vec3 {
        let c = cam_of(&self.sc().view);
        if c.fwd.y < -0.05 {
            let t = -c.eye.y / c.fwd.y;
            if t < 8.0 {
                return c.eye + c.fwd * t;
            }
        }
        let p = c.eye + Vec3::new(c.fwd.x, 0.0, c.fwd.z).normalize_or_zero() * 2.5;
        Vec3::new(p.x, 0.0, p.z)
    }
    fn add(&mut self, c: Carry, at: Vec3) {
        let p = match c {
            Carry::Custom(k) => {
                let Some((key, _)) = self.figures.get(k) else { return };
                let mut p = mannequin(at.x, at.z);
                p.figure = 9;
                p.custom = *key;
                p.color = [255, 255, 255];
                p.height = natural(&p);
                p.pos[1] = 0.0;
                apply_preset(&mut p, 0);
                let lo = lowest(&p);
                p.pos[1] -= lo;
                p
            }
            Carry::Figure(f) => figure_prop(f, at.x, at.z),
            Carry::Prop(0) => mannequin(at.x, at.z),
            Carry::Prop(k) => Prop { kind: k, pos: [at.x, 0.0, at.z], ..Prop::default() },
            Carry::Mesh(m) => Prop { kind: 1, mesh: Some(m), pos: [at.x, 0.0, at.z], color: [255, 255, 255], ..Prop::default() },
        };
        let cam = cam_of(&self.sc().view);
        let mut p = p;
        p.rot[0] = (-cam.fwd.x).atan2(-cam.fwd.z).to_degrees() + 180.0;
        p.rot[0] = (p.rot[0] / 15.0).round() * 15.0;
        let s = self.sc_mut();
        s.props.push(p);
        self.sel = Some(s.props.len() - 1);
        self.joint = None;
    }
    fn add_mesh(&mut self, m: Mesh) {
        if m.tris.is_empty() {
            notify(Level::Warn, "That file has no 3D mesh Kiln can use. Export it again as .glb with the model included");
            return;
        }
        self.meshes.push(Arc::new(m));
        let at = self.spot();
        self.add(Carry::Mesh(self.meshes.len() - 1), at);
        self.rev += 1;
    }
    fn focus(&self) -> Vec3 {
        let sc = self.sc();
        match self.sel.and_then(|i| sc.props.get(i)) {
            Some(p) if is_mann(p) => {
                let w = fk(p);
                joint_pos(&w, self.joint.unwrap_or(2).min(16))
            }
            Some(p) => Vec3::from(p.pos) + Vec3::Y * 0.4 * p.size[1],
            None => {
                let c = cam_of(&sc.view);
                if c.fwd.y < -0.05 {
                    let t = (-c.eye.y / c.fwd.y).min(10.0);
                    c.eye + c.fwd * t
                } else {
                    c.eye + c.fwd * 3.0
                }
            }
        }
    }
    fn run(&mut self, what: &str) {
        match what {
            "render" => {
                let (w, h) = SIZES[self.doc.size as usize % SIZES.len()];
                let sc = self.sc().clone();
                let meshes = self.meshes.clone();
                let name = format!("{}.png", sc.name);
                fd::save(
                    move || {
                        crate::tabs::fd::Dialog::new()
                            .for_module(Some("pose"))
                            .set_title("Save the picture")
                            .add_filter("PNG", &["png"])
                            .set_file_name(name)
                    },
                    move |path| {
                        let (px, _) = render(&sc, &meshes, w as usize * 2, h as usize * 2, None, 0);
                        let big = image::RgbaImage::from_raw(w * 2, h * 2, px).ok_or("render failed")?;
                        let small = image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle);
                        std::fs::write(
                            path,
                            crate::project::png(w, h, small.as_raw(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?,
                        )
                        .map_err(|e| e.to_string())?;
                        let extra = if sc.guides && sc.guides_file {
                            let g = rooms::lines_png(rooms::guides_cam(&cam_of(&sc.view), w as f32, h as f32), w as usize, h as usize);
                            let gp = path.with_file_name(format!(
                                "{}_guides.png",
                                path.file_stem().map_or_else(|| "pose".into(), |s| s.to_string_lossy().to_string())
                            ));
                            std::fs::write(&gp, crate::project::png(w, h, &g, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?)
                                .map_err(|e| e.to_string())?;
                            format!(" and the guides to {}", gp.display())
                        } else {
                            String::new()
                        };
                        Ok(format!("Rendered {w}x{h} to {}{extra}", path.display()))
                    },
                );
            }
            "dup" => {
                if let Some(k) = self.sel {
                    let s = self.sc_mut();
                    if let Some(p) = s.props.get(k).cloned() {
                        let mut p = p;
                        p.pos[0] += 0.6;
                        s.props.push(p);
                        self.sel = Some(s.props.len() - 1);
                    }
                }
            }
            "delete" => {
                if let Some(k) = self.sel.take() {
                    self.joint = None;
                    let s = self.sc_mut();
                    if k < s.props.len() {
                        s.props.remove(k);
                    }
                }
            }
            "turn" | "turnback" => {
                if let Some(k) = self.sel {
                    let d = if what == "turn" { 15.0 } else { -15.0 };
                    if let Some(p) = self.sc_mut().props.get_mut(k) {
                        p.rot[0] = (p.rot[0] + d).rem_euclid(360.0);
                    }
                }
            }
            "look_random" => {
                if let Some(k) = self.sel {
                    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64);
                    if let Some(p) = self.sc_mut().props.get_mut(k) {
                        look::randomize(&mut p.look, seed);
                    }
                }
            }
            "char_save" | "char_glb" | "char_vrm" => {
                if let Some(k) = self.sel {
                    if let Some(p) = self.sc().props.get(k).cloned() {
                        if p.figure == 9 || body_of(&p).is_none() {
                            notify(Level::Warn, "Pick Woman, Man or a stylised figure first");
                        } else {
                            let (vrm, save) = (what == "char_vrm", what == "char_save");
                            let nm = format!(
                                "character.{}",
                                if save {
                                    "kchar"
                                } else if vrm {
                                    "vrm"
                                } else {
                                    "glb"
                                }
                            );
                            fd::save(
                                move || {
                                    let d = crate::tabs::fd::Dialog::new()
                                        .for_module(Some("pose"))
                                        .set_title(if save { "Save the character" } else { "Export the character" })
                                        .set_file_name(nm);
                                    if save {
                                        d.add_filter("Kiln character", &["kchar"])
                                    } else if vrm {
                                        d.add_filter("VRM", &["vrm"])
                                    } else {
                                        d.add_filter("glTF", &["glb"])
                                    }
                                },
                                move |path| {
                                    if save {
                                        let c = serde_json::json!({"kiln_character": 1, "figure": p.figure, "height": p.height, "build": p.build, "color": p.color, "body": p.body, "look": p.look});
                                        std::fs::write(path, serde_json::to_string_pretty(&c).unwrap_or_default())
                                            .map(|_| format!("Saved {}", path.display()))
                                            .map_err(|e| e.to_string())
                                    } else {
                                        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                                        let bytes = glbfig::build(&p, vrm, &name)?;
                                        std::fs::write(path, bytes)
                                            .map(|_| format!("Exported {}", path.display()))
                                            .map_err(|e| e.to_string())
                                    }
                                },
                            );
                        }
                    }
                }
            }
            "clip_glb" | "clip_vrm" => {
                if let Some(k) = self.sel {
                    if let Some(p) = self.sc().props.get(k).cloned() {
                        if p.figure == 9 || body_of(&p).is_none() {
                            notify(Level::Warn, "Pick Woman, Man or a stylised figure first");
                        } else {
                            let vrm = what == "clip_vrm";
                            let (cname, keys) = clips::STATE
                                .lock()
                                .ok()
                                .and_then(|g| {
                                    g.as_ref().map(|s| {
                                        (if s.clip_name.is_empty() { "clip".to_string() } else { s.clip_name.clone() }, s.keys.clone())
                                    })
                                })
                                .unwrap_or_default();
                            let nm = format!("{cname}.{}", if vrm { "vrm" } else { "glb" });
                            fd::save(
                                move || {
                                    let d = crate::tabs::fd::Dialog::new()
                                        .for_module(Some("pose"))
                                        .set_title("Export the animation")
                                        .set_file_name(nm);
                                    if vrm { d.add_filter("VRM", &["vrm"]) } else { d.add_filter("glTF", &["glb"]) }
                                },
                                move |path| {
                                    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                                    let bytes = glbfig::build_clip(&p, vrm, &name, &cname, &keys)?;
                                    std::fs::write(path, bytes).map(|_| format!("Exported {}", path.display())).map_err(|e| e.to_string())
                                },
                            );
                        }
                    }
                }
            }
            "char_load" => fd::pick("pose_char", || {
                crate::tabs::fd::Dialog::new()
                    .for_module(Some("pose"))
                    .set_title("A saved character")
                    .add_filter("Kiln character", &["kchar"])
            }),
            "mirror" => {
                if let Some(k) = self.sel {
                    if let Some(p) = self.sc_mut().props.get_mut(k) {
                        if is_mann(p) {
                            mirror(p);
                        }
                    }
                }
            }
            "floor" => {
                if let Some(k) = self.sel {
                    if let Some(p) = self.sc_mut().props.get_mut(k) {
                        let lo = lowest(p);
                        p.pos[1] -= if is_mann(p) { lo } else { p.pos[1] };
                    }
                }
            }
            "frame" => {
                let f = self.focus();
                let tall = self.sel.and_then(|i| self.sc().props.get(i)).map_or(1.8, |p| {
                    if is_mann(p) { if self.joint.is_some_and(|j| j > 0) { 0.8 } else { p.height } } else { p.size[1].max(p.size[0]) }
                });
                let s = self.sc_mut();
                let c = cam_of(&s.view);
                let at = f;
                s.view.pos = (at - c.fwd * (tall * 1.9 + 0.4)).into();
            }
            "home" => {
                let set = self.sc().set;
                self.sc_mut().view = Scene::new(set).view;
            }
            "undo" => {
                if let Some(d) = self.undo.pop() {
                    let views: Vec<View> = self.doc.scenes.iter().map(|s| s.view.clone()).collect();
                    self.redo.push(std::mem::replace(&mut self.doc, d));
                    for (s, v) in self.doc.scenes.iter_mut().zip(views) {
                        s.view = v;
                    }
                    self.last = self.doc.clone();
                    self.fix_sel();
                }
            }
            "redo" => {
                if let Some(d) = self.redo.pop() {
                    let views: Vec<View> = self.doc.scenes.iter().map(|s| s.view.clone()).collect();
                    self.undo.push(std::mem::replace(&mut self.doc, d));
                    for (s, v) in self.doc.scenes.iter_mut().zip(views) {
                        s.view = v;
                    }
                    self.last = self.doc.clone();
                    self.fix_sel();
                }
            }
            "dupscene" => {
                let mut s = self.sc().clone();
                s.name = format!("{} copy", s.name);
                self.doc.scenes.insert(self.cur() + 1, s);
                self.doc.cur = self.cur() + 1;
                self.sel = None;
            }
            "delscene" => {
                if self.doc.scenes.len() > 1 {
                    let c = self.cur();
                    self.doc.scenes.remove(c);
                    self.doc.cur = c.min(self.doc.scenes.len() - 1);
                    self.sel = None;
                    self.joint = None;
                }
            }
            s if s.starts_with("new") => {
                let set = s[3..].parse::<u8>().unwrap_or(0);
                let mut sc = Scene::new(set);
                let n = self.doc.scenes.iter().filter(|x| x.name.starts_with(SETS[set as usize % 4])).count();
                if n > 0 {
                    sc.name = format!("{} {}", sc.name, n + 1);
                }
                self.doc.scenes.push(sc);
                self.doc.cur = self.doc.scenes.len() - 1;
                self.sel = None;
                self.joint = None;
            }
            _ => {}
        }
    }
    fn fix_sel(&mut self) {
        let n = self.sc().props.len();
        self.sel = self.sel.filter(|k| *k < n);
        if self.sel.is_none() {
            self.joint = None;
        }
    }

    fn library(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        theme::section(ui, "In this scene");
        let mut pick = None;
        let n = self.sc().props.len();
        if n == 0 {
            ui.label(egui::RichText::new("Nothing yet: add a figure below").small().color(theme::BONE3));
        }
        for i in 0..n {
            let p = &self.sc().props[i];
            let name = self.label(p);
            let mann = is_mann(p);
            let on = self.sel == Some(i);
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::click());
            let pt = ui.painter();
            if on {
                pt.rect_filled(r, 5.0, theme::a_ember(40));
                pt.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 1.0, theme::EMBER);
            } else if resp.hovered() {
                pt.rect_filled(r, 5.0, theme::INK2);
            }
            theme::glyph(
                pt,
                if mann { "pose" } else { "cube" },
                pos2(r.left() + 14.0, r.center().y),
                if on { theme::EMBER_HI } else { theme::BONE2 },
            );
            pt.text(
                pos2(r.left() + 28.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                &name,
                egui::FontId::proportional(13.0),
                if on { Color32::WHITE } else { theme::BONE },
            );
            if resp.clicked() {
                pick = Some(i);
            }
        }
        if let Some(i) = pick {
            self.sel = Some(i);
            self.joint = if self.sc().props.get(i).is_some_and(is_mann) { Some(0) } else { None };
        }
        let row = |ui: &mut egui::Ui, name: &str, c: [u8; 3], hot: bool| -> egui::Response {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::click_and_drag());
            if hot || resp.hovered() {
                ui.painter().rect_filled(r, 5.0, theme::INK2);
            }
            ui.painter().rect_filled(
                Rect::from_center_size(pos2(r.left() + 12.0, r.center().y), vec2(12.0, 12.0)),
                3.0,
                Color32::from_rgb(c[0], c[1], c[2]),
            );
            let font = egui::FontId::proportional(13.0);
            let shown = theme::elide(ui.painter(), name, &font, r.width() - 30.0, false);
            ui.painter().text(pos2(r.left() + 26.0, r.center().y), egui::Align2::LEFT_CENTER, shown, font, theme::BONE);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
            resp.on_hover_text(name).on_hover_cursor(egui::CursorIcon::Grab)
        };
        theme::section(ui, "Add a figure");
        ui.label(egui::RichText::new("Click to add, or drag into the view").small().color(theme::BONE3));
        for (f, name) in FIGS.iter().enumerate() {
            let c = if f == 0 { [214, 184, 146] } else { SKIN };
            let resp = row(ui, name, c, self.carry == Some(Carry::Figure(f as u8)));
            if resp.drag_started() {
                self.carry = Some(Carry::Figure(f as u8));
            }
            if resp.clicked() {
                let at = self.spot();
                self.add(Carry::Figure(f as u8), at);
            }
        }
        for k in 0..self.figures.len() {
            let name = self.figures[k].1.name.clone();
            let resp = row(ui, &name, [255, 255, 255], self.carry == Some(Carry::Custom(k))).on_hover_text("An imported figure");
            if resp.drag_started() {
                self.carry = Some(Carry::Custom(k));
            }
            if resp.clicked() {
                let at = self.spot();
                self.add(Carry::Custom(k), at);
            }
        }
        if self.pending.is_some() { ui.horizontal(|ui| { ui.spinner(); ui.label(egui::RichText::new("Reading the figure…").small().color(theme::BONE3)); }); }
        else if ui.button("Import figure…").on_hover_text("Your own character to pose: .glb, .gltf, .obj, or .fbx / .blend / .dae (read through Blender if it's installed). It should stand in a T- or A-pose").clicked() {
            fd::pick("pose_fig", || crate::tabs::fd::Dialog::new().for_module(Some("pose")).set_title("A character to pose (standing in a T- or A-pose)").add_filter("Characters", &["glb", "gltf", "vrm", "obj", "fbx", "blend", "dae"])); }
        theme::section(ui, "Add a prop");
        for (k, name) in PROPS.iter().enumerate().skip(1) {
            let c = [205, 205, 205];
            let resp = row(ui, name, c, self.carry == Some(Carry::Prop(k as u8)));
            if resp.drag_started() {
                self.carry = Some(Carry::Prop(k as u8));
            }
            if resp.clicked() {
                let at = self.spot();
                self.add(Carry::Prop(k as u8), at);
            }
        }
        theme::section(ui, "Your meshes");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Import…").on_hover_text("A .glb, .gltf or .obj file").clicked() {
                fd::pick("pose_mesh", || {
                    crate::tabs::fd::Dialog::new()
                        .for_module(Some("pose"))
                        .set_title("A mesh for the scene")
                        .add_filter("Meshes", &["glb", "gltf", "obj"])
                });
            }
            if ui.selectable_label(self.from_model, "From Model").on_hover_text("Bring in what's in the Model tab").clicked() {
                self.from_model = !self.from_model;
            }
        });
        if self.from_model {
            if let Ok(sc) = crate::tabs::build::scene_handle().read() {
                let roots: Vec<(u32, String)> = sc
                    .objects
                    .iter()
                    .filter(|o| o.parent.is_none() && (o.is_mesh() || sc.objects.iter().any(|c| c.parent == Some(o.id))))
                    .map(|o| (o.id, o.name.clone()))
                    .collect();
                if roots.is_empty() {
                    ui.label(egui::RichText::new("The Model tab is empty").small().color(theme::BONE3));
                } else {
                    let mut pick = None;
                    if crate::theme::small(ui, "Everything as one").clicked() {
                        pick = Some(None);
                    }
                    for (id, n) in &roots {
                        if crate::theme::small(ui, n).clicked() {
                            pick = Some(Some((*id, n.clone())));
                        }
                    }
                    if let Some(pk) = pick {
                        let m = match &pk {
                            None => rooms::mesh_from_scene(&sc, cx.shared, None, "Model scene"),
                            Some((id, n)) => rooms::mesh_from_scene(&sc, cx.shared, Some(&[*id]), n),
                        };
                        drop(sc);
                        self.add_mesh(m);
                        self.from_model = false;
                    }
                }
            }
        }
        for i in 0..self.meshes.len() {
            let c = self.meshes[i].cols.first().copied().unwrap_or([200; 3]);
            let name = self.meshes[i].name.clone();
            let resp = row(ui, &name, c, self.carry == Some(Carry::Mesh(i)));
            if resp.drag_started() {
                self.carry = Some(Carry::Mesh(i));
            }
            if resp.clicked() {
                let at = self.spot();
                self.add(Carry::Mesh(i), at);
            }
        }
    }

    fn props_panel(&mut self, ui: &mut egui::Ui) {
        fn row(ui: &mut egui::Ui, l: &str, f: impl FnOnce(&mut egui::Ui)) {
            ui.horizontal(|ui| {
                ui.add_sized([62.0, 20.0], egui::Label::new(egui::RichText::new(l).color(theme::BONE2)));
                f(ui);
            });
        }
        let dv = |ui: &mut egui::Ui, v: &mut f32, sp: f64, suf: &str| {
            ui.add(theme::drag_value(v).speed(sp).suffix(suf.to_string()).max_decimals(2));
        };
        match self.sel.filter(|k| *k < self.sc().props.len()) {
            Some(k) => {
                let lb = self.last_body.clone();
                let name = self.label(&self.sc().props[k]);
                let joint = self.joint;
                let mut todo = vec![];
                let mut pick_joint = None;
                let mut preset_i = None;
                let mut insp = self.insp;
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&name).size(15.0).strong().color(theme::BONE)).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if theme::tool_button(ui, "delete", false, "Delete", "Del", "Take it out of the scene").clicked() {
                            todo.push("delete");
                        }
                        if theme::tool_button(ui, "duplicate", false, "Duplicate", "Shift+D", "Another one next to it").clicked() {
                            todo.push("dup");
                        }
                    });
                });
                let p = &mut self.sc_mut().props[k];
                let mann = is_mann(p);
                if mann {
                    if let Some(t) = theme::tab_bar(ui, &["Pose", "Body", "Look", "Place"], insp as usize) {
                        insp = t as u8;
                    }
                    ui.add_space(2.0);
                } else {
                    insp = 3;
                }
                if mann && insp == 0 {
                    theme::section(ui, "Presets");
                    let gap = ui.spacing().item_spacing.x;
                    let bw = ((ui.available_width() - gap * 2.0) / 3.0).floor();
                    ui.horizontal_wrapped(|ui| {
                        for (i, n) in PRESETS.iter().enumerate() {
                            if ui.add_sized([bw, 24.0], egui::Button::new(egui::RichText::new(*n).size(12.0))).clicked() {
                                preset_i = Some(i);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Mirror").on_hover_text("Swap left and right (M)").clicked() {
                            todo.push("mirror");
                        }
                        if ui.button("Reset").on_hover_text("Back to standing").clicked() {
                            preset_i = Some(0);
                        }
                    });
                    theme::section(ui, "Pose library");
                    {
                        let mut st = clips::STATE.lock().ok().and_then(|mut g| g.take()).unwrap_or_default();
                        if !st.loaded {
                            let (a, b) = clips::load_all();
                            st.poses = a;
                            st.clips = b;
                            st.loaded = true;
                        }
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut st.name)
                                    .hint_text("name this pose")
                                    .desired_width(ui.available_width() - 60.0),
                            );
                            if ui.button("Save").on_hover_text("Keep this pose for any figure").clicked() && !st.name.trim().is_empty() {
                                let mut v = p.pose.clone();
                                v.resize(17, [0.0; 3]);
                                st.poses.insert(st.name.trim().to_string(), v);
                                st.msg = match clips::save_all(&st.poses, &st.clips) {
                                    Ok(_) => format!("Saved pose {}", st.name.trim()),
                                    Err(e) => e,
                                };
                            }
                        });
                        ui.horizontal(|ui| {
                            if crate::theme::small(ui, "Copy pose").on_hover_text("Take this figure's pose to paste on another").clicked() {
                                let mut v = p.pose.clone();
                                v.resize(17, [0.0; 3]);
                                st.copied = Some(v);
                            }
                            if ui
                                .add_enabled(st.copied.is_some(), egui::Button::new("Paste pose").small())
                                .on_disabled_hover_text("Copy a pose first")
                                .clicked()
                            {
                                if let Some(v) = &st.copied {
                                    p.pose = v.clone();
                                }
                            }
                        });
                        let names: Vec<String> = st.poses.keys().cloned().collect();
                        let mut del: Option<String> = None;
                        ui.horizontal_wrapped(|ui| {
                            for n in &names {
                                if crate::theme::small(ui, n).on_hover_text("Apply this pose").clicked() {
                                    if let Some(v) = st.poses.get(n) {
                                        p.pose = v.clone();
                                    }
                                }
                                if crate::theme::small(ui, "×").on_hover_text("Delete").clicked() {
                                    del = Some(n.clone());
                                }
                            }
                        });
                        if let Some(n) = del {
                            st.poses.remove(&n);
                            let _ = clips::save_all(&st.poses, &st.clips);
                        }
                        theme::section(ui, "Animation");
                        ui.horizontal(|ui| {
                            ui.add(theme::drag_value(&mut st.t).range(0.0..=600.0).speed(0.05).suffix(" s"));
                            if ui.button("Key this pose").on_hover_text("Add a keyframe at this time").clicked() {
                                let mut v = p.pose.clone();
                                v.resize(17, [0.0; 3]);
                                st.keys.retain(|k| (k.0 - st.t).abs() > 1e-4);
                                st.keys.push((st.t, v));
                                st.keys = clips::clean(&st.keys);
                                st.t += 0.5;
                            }
                        });
                        let mut kdel: Option<usize> = None;
                        for (i, (t, pose)) in st.keys.clone().iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("{t:.2} s")).monospace().size(12.0));
                                if crate::theme::small(ui, "Go").on_hover_text("Show this key").clicked() {
                                    p.pose = pose.clone();
                                }
                                if crate::theme::small(ui, "×").clicked() {
                                    kdel = Some(i);
                                }
                            });
                        }
                        if let Some(i) = kdel {
                            st.keys.remove(i);
                        }
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut st.clip_name)
                                    .hint_text("clip name")
                                    .desired_width(ui.available_width() - 100.0),
                            );
                            if ui.button("Save clip").clicked() && !st.clip_name.trim().is_empty() && !st.keys.is_empty() {
                                st.clips.insert(st.clip_name.trim().to_string(), st.keys.clone());
                                st.msg = match clips::save_all(&st.poses, &st.clips) {
                                    Ok(_) => format!("Saved clip {}", st.clip_name.trim()),
                                    Err(e) => e,
                                };
                            }
                        });
                        let cn: Vec<String> = st.clips.keys().cloned().collect();
                        ui.horizontal_wrapped(|ui| {
                            for n in &cn {
                                if crate::theme::small(ui, n).on_hover_text("Load this clip").clicked() {
                                    if let Some(k) = st.clips.get(n) {
                                        st.keys = k.clone();
                                        st.clip_name = n.clone();
                                    }
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(!st.keys.is_empty(), egui::Button::new("Export animation (.glb)"))
                                .on_disabled_hover_text("Add keyframes first")
                                .clicked()
                            {
                                todo.push("clip_glb");
                            }
                            if ui
                                .add_enabled(!st.keys.is_empty(), egui::Button::new("(.vrm)"))
                                .on_disabled_hover_text("Add keyframes first")
                                .clicked()
                            {
                                todo.push("clip_vrm");
                            }
                        });
                        if !st.msg.is_empty() {
                            ui.label(egui::RichText::new(&st.msg).small().color(theme::BONE3));
                        }
                        if let Ok(mut g) = clips::STATE.lock() {
                            *g = Some(st);
                        }
                    }
                    theme::section(ui, "Joint");
                    row(ui, "Joint", |ui| {
                        egui::ComboBox::from_id_salt("pose_joint")
                            .width(ui.available_width() - 8.0)
                            .selected_text(joint.map_or("Click a body part", |j| JN[j]))
                            .show_ui(ui, |ui| {
                                for (j, n) in JN.iter().enumerate() {
                                    if ui.selectable_label(joint == Some(j), *n).clicked() {
                                        pick_joint = Some(j);
                                    }
                                }
                            });
                    });
                    if let Some(j) = joint {
                        p.pose.resize(17, [0.0; 3]);
                        for (a, l, tip) in
                            [(0, "Bend", "Forward and back"), (1, "Twist", "Round its own length"), (2, "Side", "Left and right")]
                        {
                            row(ui, l, |ui| {
                                ui.add(theme::slider(&mut p.pose[j][a], -180.0..=180.0).suffix("°")).on_hover_text(tip);
                            });
                        }
                        if crate::theme::small(ui, "Straighten this joint").clicked() {
                            p.pose[j] = [0.0; 3];
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Click a body part (or a dot) in the view to pick a joint").small().color(theme::BONE3),
                        );
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Drag to swing. Drag a hand or foot to reach. Ctrl+drag twists.").small().color(theme::BONE3),
                    );
                }
                if mann && insp == 1 {
                    let mut refig = None;
                    theme::section(ui, "Figure");
                    row(ui, "Figure", |ui| {
                        egui::ComboBox::from_id_salt("pose_fig").width(140.0).selected_text(FIGS[p.figure as usize % FIGS.len()]).show_ui(
                            ui,
                            |ui| {
                                for (i, n) in FIGS.iter().enumerate() {
                                    if ui.selectable_label(p.figure as usize == i, *n).clicked() {
                                        refig = Some(i as u8);
                                    }
                                }
                            },
                        );
                    });
                    if let Some(f) = refig {
                        let lo = lowest(p);
                        let keep = (p.pose.clone(), p.body.clone(), p.build);
                        p.figure = f;
                        p.height = natural(p);
                        p.color = if f == 0 { [214, 184, 146] } else { SKIN };
                        (p.pose, p.body, p.build) = keep;
                        let lo2 = lowest(p);
                        p.pos[1] += lo - lo2;
                    }
                    row(ui, "Height", |ui| {
                        ui.add(theme::drag_value(&mut p.height).range(0.5..=2.5).speed(0.01).suffix(" m"));
                    });
                    row(ui, "Build", |ui| {
                        ui.add(theme::slider(&mut p.build, 0.7..=1.4).show_value(false)).on_hover_text("Slim to broad");
                    });
                    theme::section(ui, "Body type");
                    let mut bp = None;
                    ui.horizontal_wrapped(|ui| {
                        for (i, n) in BODIES.iter().enumerate() {
                            if crate::theme::small(ui, *n).clicked() {
                                bp = Some(i);
                            }
                        }
                    });
                    if let Some(i) = bp {
                        p.body = body_preset(i);
                    }
                    theme::section(ui, "Proportions");
                    let b = &mut p.body;
                    for (l, v, r) in [
                        ("Head", &mut b.head, 0.6..=1.6),
                        ("Neck", &mut b.neck, 0.5..=2.0),
                        ("Shoulders", &mut b.shoulders, 0.6..=1.6),
                        ("Chest", &mut b.chest, 0.6..=1.8),
                        ("Bust", &mut b.bust, 0.0..=3.0),
                        ("Waist", &mut b.waist, 0.5..=1.8),
                        ("Belly", &mut b.belly, 0.6..=2.2),
                        ("Hips", &mut b.hips, 0.6..=1.8),
                        ("Buttocks", &mut b.glutes, 0.0..=3.0),
                        ("Groin", &mut b.groin, 0.0..=3.0),
                        ("Arm length", &mut b.arms, 0.7..=1.4),
                        ("Upper arms", &mut b.upper_arms, 0.6..=2.0),
                        ("Hands", &mut b.hands, 0.6..=1.6),
                        ("Leg length", &mut b.legs, 0.7..=1.4),
                        ("Thighs", &mut b.thighs, 0.6..=2.0),
                        ("Calves", &mut b.calves, 0.6..=2.0),
                        ("Feet", &mut b.feet, 0.6..=1.6),
                    ] {
                        ui.horizontal(|ui| {
                            ui.add_sized([74.0, 18.0], egui::Label::new(egui::RichText::new(l).color(theme::BONE2)));
                            ui.add(theme::slider(v, r).max_decimals(2));
                        });
                    }
                    if crate::theme::small(ui, "Average body").clicked() {
                        *b = Body::default();
                    }
                }
                if mann && insp == 2 && p.figure > 0 {
                    look::ui(ui, p, &mut todo);
                } else if mann && insp == 2 {
                    ui.label(egui::RichText::new("The mannequin has no clothes or hair.").small().color(theme::BONE3));
                }
                if insp == 3 {
                    theme::section(ui, "Place");
                    row(ui, "Position", |ui| {
                        for a in 0..3 {
                            dv(ui, &mut p.pos[a], 0.01, "");
                        }
                    });
                    row(ui, "Turn", |ui| {
                        dv(ui, &mut p.rot[0], 1.0, "°");
                        ui.label(egui::RichText::new("tilt").small().color(theme::BONE3));
                        dv(ui, &mut p.rot[1], 1.0, "°");
                        dv(ui, &mut p.rot[2], 1.0, "°");
                    });
                    if ui.button("To floor").on_hover_text("Stand it on the floor").clicked() {
                        todo.push("floor");
                    }
                    if !mann {
                        theme::section(ui, "Size");
                        row(ui, "Size", |ui| {
                            for a in 0..3 {
                                ui.add(theme::drag_value(&mut p.size[a]).range(0.05..=20.0).speed(0.01));
                            }
                        });
                    }
                    theme::section(ui, "Colour");
                    row(ui, "Colour", |ui| {
                        ui.color_edit_button_srgb(&mut p.color).on_hover_text(if p.mesh.is_some() {
                            "White keeps the mesh's own colours"
                        } else {
                            ""
                        });
                    });
                    ui.label(
                        egui::RichText::new("In the view: drag slides it on the floor, Shift+drag raises it, Ctrl+drag turns it")
                            .small()
                            .color(theme::BONE3),
                    );
                }
                if let Some(i) = preset_i {
                    apply_preset(p, i);
                }
                if mann && (p.body != lb.0 || p.height != lb.1) && lb.2 == Some(k) {
                    let lo = lowest(p);
                    if lo.abs() < 0.3 {
                        p.pos[1] -= lo;
                    }
                }
                let p = &self.doc.scenes[self.cur()].props[k];
                self.last_body = (p.body.clone(), p.height, Some(k));
                if let Some(j) = pick_joint {
                    self.joint = Some(j);
                }
                self.todo.extend(todo);
                if mann {
                    self.insp = insp;
                }
                ui.add_space(12.0);
                if theme::quiet_button(ui, "‹  Scene settings", "Set, light and lens of this scene (Esc)").clicked() {
                    self.sel = None;
                    self.joint = None;
                }
            }
            None => {
                let s = self.sc_mut();
                ui.label(egui::RichText::new("Scene").size(15.0).strong().color(theme::BONE));
                ui.label(egui::RichText::new("Click something in the view to pose or move it").small().color(theme::BONE3));
                theme::section(ui, "Scene");
                row(ui, "Name", |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut s.name).id(egui::Id::new("pose_name")).desired_width(ui.available_width() - 8.0),
                    );
                });
                row(ui, "Set", |ui| {
                    egui::ComboBox::from_id_salt("pose_set").width(130.0).selected_text(SETS[s.set as usize % 4]).show_ui(ui, |ui| {
                        for (i, n) in SETS.iter().enumerate() {
                            ui.selectable_value(&mut s.set, i as u8, *n);
                        }
                    });
                });
                row(ui, "Floor", |ui| {
                    ui.color_edit_button_srgb(&mut s.floor);
                    ui.label(egui::RichText::new("walls").color(theme::BONE2));
                    ui.color_edit_button_srgb(&mut s.walls);
                });
                ui.horizontal(|ui| {
                    crate::forge_ui::toggle(ui, &mut s.grid, "Grid", "");
                    crate::forge_ui::toggle(ui, &mut s.shadows, "Shadows", "");
                });
                theme::section(ui, "Light");
                row(ui, "Sun", |ui| {
                    ui.add(theme::slider(&mut s.sun[0], -180.0..=180.0).show_value(false)).on_hover_text("Where the light comes from");
                });
                row(ui, "Height", |ui| {
                    ui.add(theme::slider(&mut s.sun[1], 5.0..=89.0).show_value(false)).on_hover_text("How high the sun is");
                });
                theme::section(ui, "Camera");
                row(ui, "Lens", |ui| {
                    ui.add(theme::slider(&mut s.view.fov, 15.0..=100.0).suffix("°"))
                        .on_hover_text("Narrow (long lens, flat) to wide (strong perspective)");
                });
            }
        }
    }
}
impl Tab for Pose {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.todo.push(if redo { "redo" } else { "undo" });
        true
    }
    fn id(&self) -> &'static str {
        "pose"
    }
    fn title(&self) -> &'static str {
        "POSE"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "pose_name");
        }
        if let Some(p) = fd::take("pose_fig") {
            let (tx, rx) = std::sync::mpsc::channel();
            self.pending = Some(rx);
            let ctx2 = ui.ctx().clone();
            std::thread::spawn(move || {
                let r = import_figure(&p);
                let _ = tx.send(r);
                ctx2.request_repaint();
            });
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok((m, key))) => {
                    self.pending = None;
                    notify(
                        Level::Success,
                        if m.rigged {
                            format!("{}: posed with its own skeleton", m.name)
                        } else {
                            format!("{}: no skeleton in the file, so Kiln fitted one", m.name)
                        },
                    );
                    if !self.figures.iter().any(|f| f.0 == key) {
                        self.figures.push((key, Arc::new(m)));
                    }
                    let k = self.figures.iter().position(|f| f.0 == key).unwrap_or(0);
                    let at = self.spot();
                    self.add(Carry::Custom(k), at);
                    self.rev += 1;
                }
                Ok(Err(e)) => {
                    self.pending = None;
                    notify(Level::Error, e);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(_) => {}
            }
        }
        if let Some(path) = fd::take("pose_char") {
            match std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
                Some(c) if c["kiln_character"].is_number() => {
                    if let Some(k) = self.sel {
                        if let Some(p) = self.sc_mut().props.get_mut(k) {
                            let f = c["figure"].as_u64().unwrap_or(1) as u8;
                            if f > 0 && f < 5 {
                                p.figure = f;
                            }
                            if let Some(v) = c["height"].as_f64() {
                                p.height = v as f32;
                            }
                            if let Some(v) = c["build"].as_f64() {
                                p.build = v as f32;
                            }
                            if let Ok(v) = serde_json::from_value(c["color"].clone()) {
                                p.color = v;
                            }
                            if let Ok(v) = serde_json::from_value(c["body"].clone()) {
                                p.body = v;
                            }
                            if let Ok(v) = serde_json::from_value(c["look"].clone()) {
                                p.look = v;
                            }
                        }
                    } else {
                        notify(Level::Warn, "Pick a figure in the scene first");
                    }
                }
                _ => notify(Level::Error, "That is not a Kiln character file"),
            }
        }
        if let Some(p) = fd::take("pose_mesh") {
            match rooms::mesh_from_file(&p) {
                Ok(m) => self.add_mesh(m),
                Err(e) => notify(Level::Error, format!("Couldn't read {}: {e}", p.display())),
            }
        }
        let ctx = ui.ctx().clone();
        if self.doc.scenes.is_empty() {
            self.doc.scenes.push(Scene::new(0));
        }
        self.fix_sel();
        let names: Vec<String> = self.doc.scenes.iter().map(|s| s.name.clone()).collect();
        let cur = self.cur();
        let nsc = names.len();
        let (mut gizmo, mut style, mut guides, mut size, mut guides_file, mut speed) =
            (self.gizmo, self.sc().style, self.sc().guides, self.doc.size, self.sc().guides_file, self.speed);
        let mut todo: Vec<&'static str> = vec![];
        let mut todo_l: Vec<&'static str> = vec![];
        let mut go = None;
        let guides_on = guides;
        theme::top_bar(
            ui,
            "pose",
            |ui| {
                let r = theme::quiet_button(
                    ui,
                    &format!("{}  ▾", names[cur]),
                    "Scenes in this file: each keeps its own set, figures, props and camera",
                );
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_min_width(220.0);
                    theme::section(ui, "Scenes");
                    for (i, n) in names.iter().enumerate() {
                        if ui.selectable_label(i == cur, n).clicked() {
                            go = Some(i);
                            ui.close();
                        }
                    }
                    ui.separator();
                    theme::section(ui, "New scene");
                    for (k, s) in SETS.iter().enumerate() {
                        if ui.button(*s).clicked() {
                            todo_l.push(["new0", "new1", "new2", "new3"][k]);
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button("Duplicate this scene").clicked() {
                        todo_l.push("dupscene");
                        ui.close();
                    }
                    if ui
                        .add_enabled(nsc > 1, egui::Button::new(egui::RichText::new("Delete this scene").color(theme::DANGER)))
                        .on_disabled_hover_text("The last scene has to stay")
                        .clicked()
                    {
                        todo_l.push("delscene");
                        ui.close();
                    }
                });
                ui.separator();
                theme::segmented(
                    ui,
                    &mut gizmo,
                    &[
                        (0u8, "Move", "Arrows to slide along an axis (W)"),
                        (1, "Turn", "Rings to turn round an axis; with a joint picked they turn the joint (E)"),
                        (3, "Size", "Squares to stretch along an axis, the middle one for all of it (S)"),
                        (2, "No gizmo", "Hide the arrows and rings"),
                    ],
                );
                ui.separator();
                theme::segmented(
                    ui,
                    &mut style,
                    &[(0u8, "Shaded", "Light and shadow"), (1, "Line art", "White with black outlines, ready to colour")],
                );
                ui.toggle_value(&mut guides, "Guides")
                    .on_hover_text("Perspective lines through the vanishing points, to line up a drawing");
            },
            |ui| {
                let r = theme::primary_button(ui, "export", "Export", "Save this scene as a PNG: pick the size here");
                crate::theme::export_window(&r, |ui| {
                    theme::section(ui, "Render this scene");
                    for (i, (s, l)) in SIZES.iter().zip(["wide", "wide", "wide", "portrait", "phone"]).enumerate() {
                        ui.selectable_value(&mut size, i as u8, format!("{} x {}   ({l})", s.0, s.1));
                    }
                    ui.label(egui::RichText::new("The frame in the view follows the size").small().color(theme::BONE3));
                    ui.add_space(4.0);
                    ui.add_enabled(guides_on, egui::Checkbox::new(&mut guides_file, "Also save the perspective guides"))
                        .on_disabled_hover_text("Turn Guides on first")
                        .on_hover_text("Writes NAME_guides.png next to it, a see-through layer (turn Guides on first)");
                    ui.add_space(8.0);
                    if theme::primary_button(ui, "export", "Save PNG…", "Choose where to save it").clicked() {
                        todo.push("render");
                        ui.close();
                    }
                });
                theme::more_menu(ui, "More", |ui| {
                    if ui.button("Frame the picked thing   F").clicked() {
                        todo.push("frame");
                        ui.close();
                    }
                    if ui.button("Reset the camera   Home").clicked() {
                        todo.push("home");
                        ui.close();
                    }
                    if ui.button("Mirror the pose   M").clicked() {
                        todo.push("mirror");
                        ui.close();
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Fly speed (hold the right button, WASD)").small().color(theme::BONE3));
                    ui.add(theme::slider(&mut speed, 0.3..=12.0).show_value(false));
                });
            },
        );
        self.gizmo = gizmo;
        self.doc.size = size;
        self.speed = speed;
        {
            let s = self.sc_mut();
            s.style = style;
            s.guides = guides;
            s.guides_file = guides_file;
        }
        self.todo.extend(todo);
        self.todo.extend(todo_l);
        if let Some(i) = go {
            self.doc.cur = i;
            self.sel = None;
            self.joint = None;
        }
        let w = ui.available_width();
        egui::Panel::left("pose_lib").default_size((w * 0.16).clamp(190.0, 240.0)).size_range(160.0..=300.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.library(ui, cx));
                })
            },
        );
        egui::Panel::right("pose_props").default_size((w * 0.21).clamp(250.0, 320.0)).size_range(230.0..=380.0).frame(theme::card()).show(
            ui,
            |ui| {
                theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.props_panel(ui));
                })
            },
        );
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(12))).show(ui, |ui| {
            let area = ui.max_rect();
            let area = Rect::from_min_max(area.min, pos2(area.max.x, area.max.y - 18.0));
            let (sw, sh) = SIZES[self.doc.size as usize % SIZES.len()];
            let aspect = sw as f32 / sh as f32;
            let vw = area.width().min(area.height() * aspect);
            let rect = Rect::from_center_size(area.center(), vec2(vw, vw / aspect));
            let busy = self.drag.is_some() || self.flying || ctx.input(|i| i.pointer.any_down());
            let ppp = ctx.pixels_per_point();
            let pw = (((vw * ppp) as usize) / if busy { 2 } else { 1 }).clamp(64, 1400);
            let ph = ((pw as f32 / aspect) as usize).max(16);
            let key = (self.rev, pw, self.sel, self.joint);
            if self.tex.as_ref().is_none_or(|t| t.1 != key) {
                let sel_id = match (self.sel, self.joint) {
                    (Some(p), Some(j)) => ((p as u32 + 1) << 5) | (j as u32 + 1),
                    _ => 0,
                };
                let (px, ids) = render(self.sc(), &self.meshes, pw, ph, self.sel, sel_id);
                self.ids = ids;
                let img = egui::ColorImage::from_rgba_unmultiplied([pw, ph], &px);
                match &mut self.tex {
                    Some(t) => {
                        t.0.set(img, egui::TextureOptions::LINEAR);
                        t.1 = key;
                    }
                    None => self.tex = Some((ctx.load_texture("pose_view", img, egui::TextureOptions::LINEAR), key)),
                }
            }
            crate::wallpaper::exclude(rect);
            if let Some(t) = &self.tex {
                ui.painter().image(t.0.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            let cam = cam_of(&self.sc().view);
            let painter = ui.painter_at(rect);
            if self.sc().guides {
                for (a, b, c) in rooms::guides_cam(&cam, rect.width(), rect.height()) {
                    painter.line_segment(
                        [rect.min + vec2(a[0], a[1]), rect.min + vec2(b[0], b[1])],
                        egui::Stroke::new(1.0, Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])),
                    );
                }
            }
            let to_screen = |p: Vec3| -> Option<egui::Pos2> {
                let v = cam.view(p);
                (v.z > 0.05).then(|| {
                    pos2(
                        rect.left() + (v.x / v.z * cam.f / aspect * 0.5 + 0.5) * rect.width(),
                        rect.top() + (0.5 - v.y / v.z * cam.f * 0.5) * rect.height(),
                    )
                })
            };
            let mut dots: Vec<(usize, egui::Pos2)> = vec![];
            if let Some(p) = self.sel.and_then(|k| self.sc().props.get(k)).filter(|p| is_mann(p)) {
                let w = fk(p);
                for j in 0..17 {
                    let at = if j == 4 { w[4].transform_point3(Vec3::new(0.0, 0.1, 0.0)) } else { joint_pos(&w, j) };
                    if let Some(q) = to_screen(at) {
                        dots.push((j, q));
                    }
                }
                for (j, q) in &dots {
                    let on = self.joint == Some(*j);
                    painter.circle(
                        *q,
                        if on {
                            6.0
                        } else if ENDS.contains(j) {
                            5.0
                        } else {
                            4.0
                        },
                        if on {
                            theme::EMBER_HI
                        } else if ENDS.contains(j) {
                            Color32::from_rgb(120, 190, 230)
                        } else {
                            theme::BONE
                        },
                        egui::Stroke::new(1.5, theme::INK0),
                    );
                }
            }
            let gframe = |s: &Pose| -> Option<(usize, Option<usize>, Vec3, [Vec3; 3])> {
                let si = s.sel?;
                let p = s.sc().props.get(si)?;
                if s.gizmo == 2 {
                    return None;
                }
                if s.gizmo == 1 && is_mann(p) {
                    if let Some(j) = s.joint.filter(|j| *j > 0) {
                        let w = fk(p);
                        let r = w[j].to_scale_rotation_translation().1;
                        return Some((si, Some(j), joint_pos(&w, j), [r * Vec3::X, r * Vec3::Y, r * Vec3::Z]));
                    }
                }
                Some((si, None, Vec3::from(p.pos) + Vec3::Y * 0.02, [Vec3::X, Vec3::Y, Vec3::Z]))
            };
            let gf = gframe(self);
            let hover_q = ctx.input(|i| i.pointer.hover_pos());
            let mut handles: Vec<(Vec3, Vec<egui::Pos2>)> = vec![];
            if let Some((_, _, o, axes)) = gf {
                let len = (o - cam.eye).length() * 0.16;
                for a in axes {
                    let pts: Vec<egui::Pos2> = if self.gizmo == 0 {
                        [o, o + a * len].iter().filter_map(|q| to_screen(*q)).collect()
                    } else {
                        let u = nz(a.cross(if a.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }), Vec3::X);
                        let v = a.cross(u);
                        (0..=48)
                            .filter_map(|k| {
                                let t = k as f32 / 48.0 * std::f32::consts::TAU;
                                to_screen(o + (u * t.cos() + v * t.sin()) * len * 0.85)
                            })
                            .collect()
                    };
                    if pts.len() >= 2 {
                        handles.push((a, pts));
                    }
                }
            }
            let mut pads: Vec<(Pad, Vec<egui::Pos2>)> = vec![];
            if let Some((_, _, o, axes)) = gf {
                let len = (o - cam.eye).length() * 0.16;
                match self.gizmo {
                    0 => {
                        for k in 0..3 {
                            let (a, b) = (axes[(k + 1) % 3], axes[(k + 2) % 3]);
                            let q: Vec<egui::Pos2> = [(0.28, 0.28), (0.52, 0.28), (0.52, 0.52), (0.28, 0.52)]
                                .iter()
                                .filter_map(|(u, v)| to_screen(o + (a * *u + b * *v) * len))
                                .collect();
                            if q.len() == 4 {
                                pads.push((Pad::Plane(k), q));
                            }
                        }
                        if let Some(c) = to_screen(o) {
                            pads.push((Pad::Free, vec![c]));
                        }
                    }
                    1 => {
                        let face = (cam.eye - o).normalize_or_zero();
                        let u = nz(face.cross(if face.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }), Vec3::X);
                        let v = face.cross(u);
                        let q: Vec<egui::Pos2> = (0..=64)
                            .filter_map(|k| {
                                let t = k as f32 / 64.0 * std::f32::consts::TAU;
                                to_screen(o + (u * t.cos() + v * t.sin()) * len * 1.08)
                            })
                            .collect();
                        if q.len() > 2 {
                            pads.push((Pad::View, q));
                        }
                    }
                    _ => {
                        if let Some(c) = to_screen(o) {
                            pads.push((Pad::Uniform, vec![c]));
                        }
                    }
                }
            }
            let near = |q: egui::Pos2, pts: &[egui::Pos2]| {
                pts.windows(2)
                    .map(|w| {
                        let (a, b) = (w[0], w[1]);
                        let ab = b - a;
                        let t = ((q - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
                        (a + ab * t - q).length()
                    })
                    .fold(f32::MAX, f32::min)
            };
            let ghit = |q: egui::Pos2| {
                handles
                    .iter()
                    .enumerate()
                    .map(|(k, h)| (k, near(q, &h.1)))
                    .filter(|x| x.1 < 8.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|x| x.0)
            };
            let pad_hit = |q: egui::Pos2| -> Option<usize> {
                pads.iter().position(|(k, pts)| match k {
                    Pad::Plane(_) => inside_quad(q, pts),
                    Pad::Free | Pad::Uniform => pts[0].distance(q) < 9.0,
                    Pad::View => near(q, pts) < 6.0,
                })
            };
            let hot_pad = hover_q.and_then(pad_hit);
            let hot = hover_q.filter(|_| hot_pad.is_none()).and_then(ghit);
            let active = match self.drag {
                Some(Drag::GMove(_, a)) | Some(Drag::GTurn(_, _, a, _)) => Some(a),
                _ => None,
            };
            let axis_colour = [Color32::from_rgb(235, 80, 70), Color32::from_rgb(90, 200, 120), Color32::from_rgb(80, 140, 240)];
            for (n, (kind, pts)) in pads.iter().enumerate() {
                let on = hot_pad == Some(n);
                match kind {
                    Pad::Plane(k) => {
                        let c = if on { theme::EMBER_HI } else { axis_colour[*k] };
                        painter.add(egui::Shape::convex_polygon(
                            pts.clone(),
                            c.gamma_multiply(if on { 0.8 } else { 0.35 }),
                            egui::Stroke::new(1.5, c),
                        ));
                    }
                    Pad::Free => {
                        painter.circle(
                            pts[0],
                            if on { 8.0 } else { 6.5 },
                            if on { theme::EMBER_HI } else { theme::BONE },
                            egui::Stroke::new(1.5, theme::INK0),
                        );
                    }
                    Pad::View => {
                        painter.add(egui::Shape::line(
                            pts.clone(),
                            egui::Stroke::new(
                                if on { 3.0 } else { 1.5 },
                                if on { theme::EMBER_HI } else { Color32::from_white_alpha(150) },
                            ),
                        ));
                    }
                    Pad::Uniform => {
                        let r = Rect::from_center_size(pts[0], egui::Vec2::splat(if on { 14.0 } else { 11.0 }));
                        painter.rect(
                            r,
                            2.0,
                            if on { theme::EMBER_HI } else { theme::BONE },
                            egui::Stroke::new(1.5, theme::INK0),
                            egui::StrokeKind::Outside,
                        );
                    }
                }
            }
            for (k, (a, pts)) in handles.iter().enumerate() {
                let base = [Color32::from_rgb(235, 80, 70), Color32::from_rgb(90, 200, 120), Color32::from_rgb(80, 140, 240)][k.min(2)];
                let on = hot == Some(k) || active == Some(*a);
                let c = if on { theme::EMBER_HI } else { base };
                let st = egui::Stroke::new(if on { 3.5 } else { 2.5 }, c);
                painter.add(egui::Shape::line(pts.clone(), egui::Stroke::new(st.width + 2.0, Color32::from_black_alpha(110))));
                painter.add(egui::Shape::line(pts.clone(), st));
                if self.gizmo == 0 {
                    if let Some(tipq) = pts.last() {
                        painter.circle(*tipq, if on { 7.0 } else { 5.5 }, c, egui::Stroke::new(1.5, theme::INK0));
                    }
                }
                if self.gizmo == 3 {
                    if let Some(tipq) = pts.last() {
                        painter.rect(
                            Rect::from_center_size(*tipq, egui::Vec2::splat(if on { 13.0 } else { 10.0 })),
                            1.0,
                            c,
                            egui::Stroke::new(1.5, theme::INK0),
                            egui::StrokeKind::Outside,
                        );
                    }
                }
            }
            let resp = ui.interact(rect, ui.scope_id().with("pose_view"), egui::Sense::click_and_drag());
            if let Some(q) = hover_q {
                let readout = match self.drag {
                    Some(Drag::GMove(pi, _) | Drag::GPlane(pi, _)) => self.sc().props.get(pi).map(|p| {
                        let m = [0, 1, 2].map(|k| p.pos[k] - self.grabbed.pos[k]);
                        format!("moved x {:.2}  y {:.2}  z {:.2} m", m[0], m[1], m[2])
                    }),
                    Some(Drag::GTurn(..)) => Some(format!("turned {:.0}°", self.grabbed.applied.to_degrees())),
                    Some(Drag::GScale(pi, _)) => self.sc().props.get(pi).map(|p| {
                        if is_mann(p) {
                            format!("height {:.2} m", p.height)
                        } else {
                            format!("size {:.2} × {:.2} × {:.2}", p.size[0], p.size[1], p.size[2])
                        }
                    }),
                    _ => None,
                };
                if let Some(text) = readout {
                    let g = painter.layout_no_wrap(format!("{text}   (Ctrl snaps)"), egui::FontId::proportional(12.5), theme::BONE);
                    let at = pos2((q.x + 16.0).min(rect.right() - g.size().x - 8.0), (q.y + 18.0).min(rect.bottom() - g.size().y - 8.0));
                    painter.rect_filled(Rect::from_min_size(at, g.size()).expand(5.0), 4.0, Color32::from_black_alpha(190));
                    painter.galley(at, g, theme::BONE);
                }
            }
            let (sel0, ids) = (self.sel, std::mem::take(&mut self.ids));
            let pick = |q: egui::Pos2| -> Option<(usize, Option<usize>)> {
                if let Some((j, _)) =
                    dots.iter().filter(|(_, d)| d.distance(q) < 9.0).min_by(|a, b| a.1.distance(q).total_cmp(&b.1.distance(q)))
                {
                    return sel0.map(|s| (s, Some(*j)));
                }
                let (u, v) = ((q.x - rect.left()) / rect.width(), (q.y - rect.top()) / rect.height());
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    return None;
                }
                let id = *ids.get((v * ph as f32) as usize * pw + (u * pw as f32) as usize)?;
                if id == 0 {
                    return None;
                }
                Some(((id >> 5) as usize - 1, (id & 31).checked_sub(1).map(|j| j as usize)))
            };
            let ray_y = |q: egui::Pos2, y: f32| -> Option<Vec3> {
                let d = cam.ray((q.x - rect.left()) / rect.width(), (q.y - rect.top()) / rect.height(), aspect);
                ((d.y.abs() > 1e-3) && ((y - cam.eye.y) / d.y) > 0.0).then(|| cam.eye + d * ((y - cam.eye.y) / d.y))
            };
            let per_pt = |p: Vec3| cam.view(p).z.max(0.05) / (cam.f * rect.height() * 0.5);
            let (mods, dt) = ctx.input(|i| (i.modifiers, i.stable_dt.min(0.1)));
            if resp.hovered() && ctx.input(|i| i.pointer.button_pressed(PointerButton::Secondary)) {
                self.flying = true;
            }
            if self.flying {
                if !ctx.input(|i| i.pointer.secondary_down()) {
                    self.flying = false;
                } else {
                    let (d, keys, sc) = ctx.input(|i| {
                        use egui::Key;
                        (
                            i.pointer.delta(),
                            [Key::W, Key::S, Key::A, Key::D, Key::Q, Key::E].map(|k| i.key_down(k)),
                            i.smooth_scroll_delta.y,
                        )
                    });
                    if sc != 0.0 {
                        self.speed = (self.speed * (1.0 + sc * 0.003)).clamp(0.3, 12.0);
                    }
                    let sp = self.speed * if mods.shift { 3.0 } else { 1.0 } * dt;
                    let flat = Vec3::new(cam.fwd.x, 0.0, cam.fwd.z).normalize_or_zero();
                    let mv = (cam.fwd * (keys[0] as i32 - keys[1] as i32) as f32
                        + cam.right * (keys[3] as i32 - keys[2] as i32) as f32
                        + Vec3::Y * (keys[5] as i32 - keys[4] as i32) as f32)
                        * sp;
                    let _ = flat;
                    let v = &mut self.sc_mut().view;
                    v.yaw += d.x * 0.25;
                    v.pitch = (v.pitch - d.y * 0.25).clamp(-89.0, 89.0);
                    v.pos = (Vec3::from(v.pos) + mv).into();
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                    ctx.request_repaint();
                }
            }
            if let Some(q) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                if resp.drag_started_by(PointerButton::Primary) {
                    let q0 = ctx.input(|i| i.pointer.press_origin()).unwrap_or(q);
                    let pad = pad_hit(q0).and_then(|n| Some((pads.get(n)?.0, gf?)));
                    let gh = ghit(q0).filter(|_| pad.is_none()).and_then(|k| Some((k, handles.get(k)?.0, gf?)));
                    if let Some((si, _, o, _)) = gf
                        && let Some(p) = self.sc().props.get(si)
                    {
                        self.grabbed = Grabbed { pos: p.pos, size: p.size, height: p.height, turned: 0.0, applied: 0.0, centre: o };
                    }
                    let turn_from = |o: Vec3| {
                        let c = to_screen(o).unwrap_or(q0);
                        (q0.y - c.y).atan2(q0.x - c.x)
                    };
                    self.drag = if let Some((kind, (si, j, o, axes))) = pad {
                        Some(match kind {
                            Pad::Plane(k) => Drag::GPlane(si, axes[k]),
                            Pad::Free => Drag::GPlane(si, cam.fwd),
                            Pad::View => Drag::GTurn(si, j, (cam.eye - o).normalize_or_zero(), turn_from(o)),
                            Pad::Uniform => Drag::GScale(si, None),
                        })
                    } else if let Some((k, axis, (si, j, o, _))) = gh {
                        Some(match self.gizmo {
                            0 => Drag::GMove(si, axis),
                            3 => Drag::GScale(si, Some(k)),
                            _ => Drag::GTurn(si, j, axis, turn_from(o)),
                        })
                    } else if mods.alt {
                        Some(Drag::Orbit(self.focus()))
                    } else {
                        match pick(q0) {
                            Some((pi, Some(j))) if j > 0 && self.sc().props.get(pi).is_some_and(is_mann) => {
                                self.sel = Some(pi);
                                self.joint = Some(j);
                                let w = fk(&self.sc().props[pi]);
                                Some(if mods.command {
                                    Drag::Twist(pi, j)
                                } else if ENDS.contains(&j) && !mods.shift {
                                    Drag::Reach(pi, j, joint_pos(&w, j))
                                } else {
                                    Drag::Joint(pi, j)
                                })
                            }
                            Some((pi, _)) => {
                                self.sel = Some(pi);
                                self.joint = self.sc().props.get(pi).filter(|p| is_mann(p)).map(|_| 0);
                                let p = &self.sc().props[pi];
                                Some(if mods.command {
                                    Drag::Turn(pi)
                                } else if mods.shift {
                                    Drag::Lift(pi)
                                } else {
                                    let f = ray_y(q0, p.pos[1]).unwrap_or(Vec3::from(p.pos));
                                    Drag::Move(pi, Vec2::new(p.pos[0] - f.x, p.pos[2] - f.z))
                                })
                            }
                            None => Some(Drag::Orbit(self.focus())),
                        }
                    };
                }
                if resp.drag_started_by(PointerButton::Middle) {
                    self.drag = Some(Drag::Pan);
                }
                if resp.clicked() {
                    match pick(q) {
                        Some((pi, j)) => {
                            self.sel = Some(pi);
                            self.joint = if self.sc().props.get(pi).is_some_and(is_mann) { j } else { None };
                        }
                        None => {
                            self.sel = None;
                            self.joint = None;
                        }
                    }
                }
                let d = resp.drag_delta();
                if resp.dragged() && d != egui::Vec2::ZERO {
                    match self.drag {
                        Some(Drag::GMove(pi, axis)) => {
                            let o = self.grabbed.centre;
                            let len = (o - cam.eye).length() * 0.16;
                            if let (Some(a), Some(b)) = (to_screen(o), to_screen(o + axis * len)) {
                                let dir = b - a;
                                let l = dir.length();
                                if l > 2.0 {
                                    let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(q);
                                    let mut amt = (q - from).dot(dir / l) * len / l;
                                    if mods.command {
                                        amt = snap(amt, 0.1);
                                    }
                                    let start = self.grabbed.pos;
                                    let p = &mut self.sc_mut().props[pi];
                                    for k in 0..3 {
                                        p.pos[k] = start[k] + axis[k] * amt;
                                    }
                                }
                            }
                        }
                        Some(Drag::GPlane(pi, normal)) => {
                            let o = self.grabbed.centre;
                            let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(q);
                            let hit = |at: egui::Pos2| {
                                plane_hit(
                                    cam.eye,
                                    cam.ray((at.x - rect.left()) / rect.width(), (at.y - rect.top()) / rect.height(), aspect),
                                    o,
                                    normal,
                                )
                            };
                            if let (Some(a), Some(b)) = (hit(from), hit(q)) {
                                let start = self.grabbed.pos;
                                let p = &mut self.sc_mut().props[pi];
                                for k in 0..3 {
                                    let moved = (b - a)[k];
                                    p.pos[k] = start[k] + if mods.command { snap(moved, 0.1) } else { moved };
                                }
                            }
                        }
                        Some(Drag::GScale(pi, axis)) => {
                            let from = ctx.input(|i| i.pointer.press_origin()).unwrap_or(q);
                            let o = self.grabbed.centre;
                            if let Some(c) = to_screen(o) {
                                let mut k = scale_by(c, from, q);
                                if mods.command {
                                    k = snap(k, 0.1).max(0.1);
                                }
                                let g = self.grabbed;
                                let p = &mut self.sc_mut().props[pi];
                                if is_mann(p) {
                                    p.height = (g.height * k).clamp(0.5, 2.5);
                                } else {
                                    for a in 0..3 {
                                        if axis.is_none_or(|x| x == a) {
                                            p.size[a] = (g.size[a] * k).clamp(0.05, 20.0);
                                        }
                                    }
                                }
                            }
                        }
                        Some(Drag::GTurn(pi, j, axis, last)) => {
                            if let Some((_, _, o, _)) = gf {
                                if let Some(c) = to_screen(o) {
                                    let ang = (q.y - c.y).atan2(q.x - c.x);
                                    let mut da = ang - last;
                                    if da > std::f32::consts::PI {
                                        da -= std::f32::consts::TAU;
                                    }
                                    if da < -std::f32::consts::PI {
                                        da += std::f32::consts::TAU;
                                    }
                                    self.grabbed.turned += if axis.dot(cam.eye - o) > 0.0 { -da } else { da };
                                    let want =
                                        if mods.command { snap(self.grabbed.turned, 15f32.to_radians()) } else { self.grabbed.turned };
                                    let world = want - self.grabbed.applied;
                                    self.grabbed.applied = want;
                                    let dq = Quat::from_axis_angle(axis, world);
                                    let p = &mut self.sc_mut().props[pi];
                                    match j {
                                        Some(j) => {
                                            let w = fk(p);
                                            let pw = parent_rot(p, &w, j);
                                            let nq = (pw.inverse() * dq * pw) * jq(p, j);
                                            set_jq(p, j, nq);
                                        }
                                        None => {
                                            let (a, b, cc) = (dq * prop_rot(p)).to_euler(EulerRot::YXZ);
                                            p.rot = [a.to_degrees().rem_euclid(360.0), b.to_degrees(), cc.to_degrees()];
                                        }
                                    }
                                    self.drag = Some(Drag::GTurn(pi, j, axis, ang));
                                }
                            }
                        }
                        Some(Drag::Move(pi, off)) => {
                            let y = self.sc().props[pi].pos[1];
                            if let Some(f) = ray_y(q, y) {
                                let p = &mut self.sc_mut().props[pi];
                                p.pos[0] = f.x + off.x;
                                p.pos[2] = f.z + off.y;
                            }
                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                        }
                        Some(Drag::Lift(pi)) => {
                            let k = per_pt(Vec3::from(self.sc().props[pi].pos));
                            self.sc_mut().props[pi].pos[1] -= d.y * k;
                        }
                        Some(Drag::Turn(pi)) => {
                            let p = &mut self.sc_mut().props[pi];
                            p.rot[0] = (p.rot[0] + d.x * 0.5).rem_euclid(360.0);
                        }
                        Some(Drag::Joint(pi, j)) => {
                            let p = &mut self.sc_mut().props[pi];
                            let w = fk(p);
                            let o = joint_pos(&w, j);
                            let tip = tip_of(p, &w, j);
                            let k = per_pt(tip);
                            aim(p, j, tip - o, tip + (cam.right * d.x - cam.up * d.y) * k - o);
                        }
                        Some(Drag::Twist(pi, j)) => {
                            let p = &mut self.sc_mut().props[pi];
                            let q = jq(p, j) * Quat::from_rotation_y(d.x * 0.012);
                            set_jq(p, j, q);
                        }
                        Some(Drag::Reach(pi, j, t)) => {
                            let t = t + (cam.right * d.x - cam.up * d.y) * per_pt(t);
                            self.drag = Some(Drag::Reach(pi, j, t));
                            reach(&mut self.sc_mut().props[pi], j, t);
                        }
                        Some(Drag::Orbit(f)) => {
                            let v = &mut self.sc_mut().view;
                            let dist = (Vec3::from(v.pos) - f).length().max(0.2);
                            v.yaw += d.x * 0.3;
                            v.pitch = (v.pitch - d.y * 0.3).clamp(-89.0, 89.0);
                            let c = cam_of(v);
                            v.pos = (f - c.fwd * dist).into();
                        }
                        Some(Drag::Pan) => {
                            let k = per_pt(self.focus());
                            let v = &mut self.sc_mut().view;
                            v.pos = (Vec3::from(v.pos) - cam.right * d.x * k + cam.up * d.y * k).into();
                        }
                        None => {}
                    }
                }
                if resp.hovered() && !self.flying {
                    let sc = ctx.input(|i| i.smooth_scroll_delta.y);
                    if sc != 0.0 {
                        let v = &mut self.sc_mut().view;
                        v.pos = (Vec3::from(v.pos) + cam.fwd * sc * 0.006).into();
                    }
                }
                if let Some(c) = self.carry {
                    if ctx.input(|i| i.pointer.any_released()) && rect.contains(q) {
                        let at = ray_y(q, 0.0).filter(|p| (*p - cam.eye).length() < 30.0).unwrap_or_else(|| self.spot());
                        self.add(c, at);
                        self.carry = None;
                    }
                }
            }
            if resp.drag_stopped() || !ctx.input(|i| i.pointer.any_down()) {
                self.drag = None;
            }
            self.ids = ids;
            if let (Some(c), Some(q)) = (self.carry, ctx.input(|i| i.pointer.hover_pos())) {
                let n = match c {
                    Carry::Prop(k) => PROPS[k as usize].to_string(),
                    Carry::Figure(f) => FIGS[f as usize].to_string(),
                    Carry::Custom(k) => self.figures.get(k).map_or_else(String::new, |f| f.1.name.clone()),
                    Carry::Mesh(m) => self.meshes.get(m).map_or_else(String::new, |m| m.name.clone()),
                };
                ui.painter().text(
                    q + vec2(14.0, 4.0),
                    egui::Align2::LEFT_CENTER,
                    n,
                    egui::FontId::new(13.0, theme::semibold()),
                    theme::EMBER_HI,
                );
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            if ctx.input(|i| i.pointer.any_released()) {
                self.carry = None;
            }
        });
        if !self.flying && !ctx.text_edit_focused() {
            ctx.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y) {
                    self.todo.push("redo");
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    self.todo.push("undo");
                }
                if i.consume_key(Modifiers::SHIFT, Key::D) || i.consume_key(Modifiers::COMMAND, Key::D) {
                    self.todo.push("dup");
                }
                if i.key_pressed(Key::Delete) || i.key_pressed(Key::X) {
                    self.todo.push("delete");
                }
                if i.modifiers.shift && i.key_pressed(Key::R) {
                    self.todo.push("turnback");
                } else if i.key_pressed(Key::R) {
                    self.todo.push("turn");
                }
                if i.key_pressed(Key::W) {
                    self.gizmo = 0;
                }
                if i.key_pressed(Key::E) {
                    self.gizmo = 1;
                }
                if i.key_pressed(Key::S) && !i.modifiers.command {
                    self.gizmo = 3;
                }
                if i.key_pressed(Key::M) {
                    self.todo.push("mirror");
                }
                if i.key_pressed(Key::F) {
                    self.todo.push("frame");
                }
                if i.key_pressed(Key::Home) {
                    self.todo.push("home");
                }
                if i.key_pressed(Key::Escape) {
                    if self.joint.is_some_and(|j| j > 0) {
                        self.joint = None;
                    } else {
                        self.sel = None;
                        self.joint = None;
                    }
                }
            });
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if !ctx.input(|i| i.pointer.any_down()) && still(&self.doc) != still(&self.last) {
            self.undo.push(std::mem::replace(&mut self.last, self.doc.clone()));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Scenes (left) each keep a set, props and camera: Posing corner (grid floor and two white walls), Grid floor, White void, Room\nMove: hold the right button to look round and fly with WASD (Q / E down and up, Shift faster, scroll to change speed); drag empty space to orbit, middle-drag to pan, scroll to move in; F frames the picked thing, Home resets the camera\nPose the mannequin: drag a body part to swing it from its joint; drag a hand or foot to reach with the whole arm or leg (Shift swings just that part); Ctrl+drag twists; the dots pick joints, even hidden ones; exact angles on the right\nMove props: drag to slide on the floor, Shift+drag to raise, Ctrl+drag to turn; R / Shift+R turn 15°; Shift+D duplicate, Del delete, M mirror a pose\nPresets: stand, walk, run, sit (feet stay on the floor, so it sits on a chair), kneel, lie down and more\nShaded or Line art (white with black outlines), perspective Guides, Render saves the scene as PNG"
    }
    #[cfg(test)]
    fn make_example(&mut self, _cx: &mut TabCtx) {
        let mut left = mannequin(-0.55, 0.0);
        apply_preset(&mut left, 1);
        left.pos[1] -= lowest(&left);
        left.rot[0] = 35.0;
        let mut right = mannequin(0.65, -0.2);
        right.rot[0] = -30.0;
        right.color = [150, 180, 205];
        let table = Prop { kind: 1, pos: [0.1, 0.35, 0.55], size: [0.9, 0.7, 0.5], color: [176, 128, 88], ..Prop::default() };
        let s = self.sc_mut();
        s.name = "Two friends talking".into();
        s.props = vec![left, right, table];
        self.sel = None;
        self.rev += 1;
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() && self.meshes.is_empty() && self.figures.is_empty() {
            vec![]
        } else {
            let mut v = vec![("pose.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
            for (i, m) in self.meshes.iter().enumerate() {
                v.push((format!("mesh/{i}.json"), serde_json::to_vec(&**m).unwrap_or_default()));
            }
            for (i, (_, m)) in self.figures.iter().enumerate() {
                v.push((format!("figure/{i}.json"), serde_json::to_vec(&**m).unwrap_or_default()));
            }
            v
        }
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Pose { rev, ..Pose::fresh() };
        self.doc = e.get("pose.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        if self.doc.scenes.is_empty() {
            self.doc = Doc::default();
        }
        let mut i = 0;
        while let Some(m) = e.get(&format!("mesh/{i}.json")).and_then(|b| crate::project::parse::<Mesh>(b)) {
            self.meshes.push(Arc::new(m));
            i += 1;
        }
        let mut i = 0;
        while let Some(m) = e.get(&format!("figure/{i}.json")).and_then(|b| crate::project::parse::<Rig>(b)) {
            if let Some(key) = register(&m) {
                self.figures.push((key, Arc::new(m)));
            }
            i += 1;
        }
        self.seen = self.doc.clone();
        self.last = self.doc.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Pose { rev, ..Pose::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Render this scene", "render"),
            ("New posing corner", "new0"),
            ("New grid floor scene", "new1"),
            ("New white void scene", "new2"),
            ("New room scene", "new3"),
            ("Mirror the pose", "mirror"),
            ("Frame the picked thing", "frame"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["render", "new0", "new1", "new2", "new3", "mirror", "frame"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/tabs/pose/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/tabs/pose/speed_tests.rs"]
mod speed_tests;
