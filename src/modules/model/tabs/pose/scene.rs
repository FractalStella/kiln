use super::*;

pub(super) const SIZES: [(u32, u32); 5] = [(1280, 720), (1920, 1080), (2560, 1440), (1200, 1600), (1080, 1920)];
pub(super) const SHAPES: [&str; 5] = ["wide", "wide", "wide", "portrait", "phone"];

pub(super) const SETS: [&str; 4] = ["Posing corner", "Grid floor", "White void", "Room"];

pub(super) const PROPS: [&str; 12] =
    ["Mannequin", "Box", "Cylinder", "Ball", "Ramp", "Stairs", "Wall", "Chair", "Stool", "Table", "Bed", "Sofa"];

pub(super) const JN: [&str; 17] = [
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

pub(super) const J: [(i8, [f32; 3], [f32; 3], [f32; 3], f32); 17] = [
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

pub(super) const ENDS: [usize; 4] = [7, 10, 13, 16];

pub(super) const PRESETS: [&str; 12] =
    ["Stand", "Relaxed", "T-pose", "A-pose", "Walk", "Run", "Sit", "Kneel", "Lie down", "Reach up", "Hands on hips", "Think"];

pub(super) fn preset(i: usize) -> Vec<(usize, [f32; 3])> {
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
pub(super) struct Body {
    pub(super) head: f32,
    pub(super) neck: f32,
    pub(super) shoulders: f32,
    pub(super) chest: f32,
    pub(super) bust: f32,
    pub(super) waist: f32,
    pub(super) belly: f32,
    pub(super) hips: f32,
    pub(super) glutes: f32,
    pub(super) groin: f32,
    pub(super) arms: f32,
    pub(super) upper_arms: f32,
    pub(super) legs: f32,
    pub(super) thighs: f32,
    pub(super) calves: f32,
    pub(super) hands: f32,
    pub(super) feet: f32,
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

pub(super) const BODIES: [&str; 5] = ["Average", "Feminine", "Curvy", "Masculine", "Heroic"];

pub(super) fn body_preset(i: usize) -> Body {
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
pub(crate) struct Prop {
    pub(super) kind: u8,
    pub(super) mesh: Option<usize>,
    pub(super) pos: [f32; 3],
    pub(super) rot: [f32; 3],
    pub(super) size: [f32; 3],
    pub(super) color: [u8; 3],
    pub(super) height: f32,
    pub(super) build: f32,
    pub(super) body: Body,
    pub(super) pose: Vec<[f32; 3]>,
    pub(super) figure: u8,
    pub(super) custom: u64,
    pub(super) look: Look,
    pub(super) pins: Vec<(u8, [f32; 3])>,
    pub(super) morphs: Vec<(String, f32)>,
    #[serde(skip)]
    pub(super) sway: [f32; 3],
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
            sway: [0.0; 3],
            pins: vec![],
            morphs: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct View {
    pub(super) pos: [f32; 3],
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    pub(super) fov: f32,
}

impl Default for View {
    fn default() -> Self {
        look(Vec3::new(2.4, 1.45, 3.3), Vec3::new(0.0, 0.9, 0.0))
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Scene {
    pub(super) name: String,
    pub(super) set: u8,
    pub(super) props: Vec<Prop>,
    pub(super) view: View,
    pub(super) floor: [u8; 3],
    pub(super) walls: [u8; 3],
    pub(super) grid: bool,
    pub(super) sun: [f32; 2],
    pub(super) shadows: bool,
    pub(super) style: u8,
    pub(super) guides: bool,
    pub(super) guides_file: bool,
}

impl Default for Scene {
    fn default() -> Self {
        Scene::new(0)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Doc {
    pub(super) scenes: Vec<Scene>,
    pub(super) cur: usize,
    pub(super) size: u8,
}

impl Default for Doc {
    fn default() -> Self {
        Doc { scenes: vec![Scene::new(0)], cur: 0, size: 3 }
    }
}

pub(super) fn look(eye: Vec3, at: Vec3) -> View {
    let d = (at - eye).normalize();
    View { pos: eye.into(), yaw: d.x.atan2(-d.z).to_degrees(), pitch: d.y.asin().to_degrees(), fov: 50.0 }
}

impl Scene {
    pub(super) fn new(set: u8) -> Scene {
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

pub(super) fn figure_prop(f: u8, x: f32, z: f32) -> Prop {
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

pub(super) fn mannequin(x: f32, z: f32) -> Prop {
    let mut p = Prop { kind: 0, pos: [x, 0.0, z], color: [214, 184, 146], pose: vec![[0.0; 3]; 17], ..Prop::default() };
    apply_preset(&mut p, 0);
    let lo = lowest(&p);
    p.pos[1] -= lo;
    p
}

pub(super) fn is_mann(p: &Prop) -> bool {
    p.kind == 0 && p.mesh.is_none()
}

pub(super) fn prop_rot(p: &Prop) -> Quat {
    Quat::from_euler(EulerRot::YXZ, p.rot[0].to_radians(), p.rot[1].to_radians(), p.rot[2].to_radians())
}

pub(super) fn natural(p: &Prop) -> f32 {
    body_of(p).map_or(1.75, |h| h.h)
}

pub(super) fn base_mat(p: &Prop) -> Mat4 {
    let k = if is_mann(p) { Vec3::splat(p.height.clamp(0.5, 2.5) / natural(p)) } else { Vec3::from(p.size).max(Vec3::splat(0.01)) };
    Mat4::from_scale_rotation_translation(k, prop_rot(p), Vec3::from(p.pos))
}

pub(super) fn jq(p: &Prop, j: usize) -> Quat {
    let e = p.pose.get(j).copied().unwrap_or([0.0; 3]);
    Quat::from_euler(EulerRot::YXZ, e[1].to_radians(), e[0].to_radians(), e[2].to_radians())
}

pub(super) fn set_jq(p: &mut Prop, j: usize, q: Quat) {
    if p.pose.len() < 17 {
        p.pose.resize(17, [0.0; 3]);
    }
    let (y, x, z) = q.normalize().to_euler(EulerRot::YXZ);
    p.pose[j] = [x.to_degrees(), y.to_degrees(), z.to_degrees()];
}

pub(super) fn fk(p: &Prop) -> [Mat4; 17] {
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

pub(super) fn offset(p: &Prop, j: usize) -> Vec3 {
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

pub(super) fn parent_rot(p: &Prop, w: &[Mat4; 17], j: usize) -> Quat {
    if J[j].0 < 0 { prop_rot(p) } else { w[J[j].0 as usize].to_scale_rotation_translation().1 }
}

pub(super) fn kfac(p: &Prop, j: usize) -> Vec3 {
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

pub(super) fn shape(p: &Prop, j: usize) -> (Vec3, Vec3) {
    let k = kfac(p, j);
    let (r, c) = (Vec3::from(J[j].3), Vec3::from(J[j].2));
    (c * Vec3::new(1.0, k.y, if j == 13 || j == 16 { k.z } else { 1.0 }), r * k)
}

pub(super) fn extras(p: &Prop, j: usize) -> Vec<(Vec3, Vec3)> {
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

pub(super) fn joint_pos(w: &[Mat4; 17], j: usize) -> Vec3 {
    w[j].w_axis.truncate()
}

pub(super) fn aim(p: &mut Prop, j: usize, from: Vec3, to: Vec3) {
    let (a, b) = (from.normalize_or_zero(), to.normalize_or_zero());
    if a == Vec3::ZERO || b == Vec3::ZERO {
        return;
    }
    let w = fk(p);
    let pw = parent_rot(p, &w, j);
    let q = (pw.inverse() * Quat::from_rotation_arc(a, b) * pw) * jq(p, j);
    set_jq(p, j, q);
}

pub(super) fn reach(p: &mut Prop, end: usize, target: Vec3) {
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

pub(super) fn pin(p: &mut Prop, joint: usize) {
    let at = joint_pos(&fk(p), joint);
    p.pins.retain(|q| q.0 as usize != joint);
    p.pins.push((joint as u8, at.to_array()));
}

pub(super) fn hold_pins(p: &mut Prop) -> bool {
    let mut moved = false;
    for (joint, target) in p.pins.clone() {
        let (joint, target) = (joint as usize, Vec3::from_array(target));
        if !ENDS.contains(&joint) || joint_pos(&fk(p), joint).distance(target) < 0.002 {
            continue;
        }
        let before = p.pose.clone();
        reach(p, joint, target);
        moved |= p.pose != before;
    }
    moved
}

pub(super) fn lowest(p: &Prop) -> f32 {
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

pub(super) fn apply_preset(p: &mut Prop, i: usize) {
    let before = lowest(p);
    p.pose = vec![[0.0; 3]; 17];
    for (j, e) in preset(i) {
        p.pose[j] = e;
    }
    let after = lowest(p);
    p.pos[1] += before - after;
}

pub(super) fn mirror(p: &mut Prop) {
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
