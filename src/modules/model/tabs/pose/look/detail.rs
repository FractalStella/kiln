use super::*;

pub const FACE: [&str; 10] =
    ["Eye size", "Eye spacing", "Eye height", "Nose size", "Nose length", "Mouth width", "Jaw width", "Chin length", "Cheeks", "Ears"];
pub const EXPRESSIONS: [&str; 9] = ["Neutral", "Smile", "Grin", "Frown", "Surprised", "Angry", "Sad", "Wink", "Eyes closed"];
pub const HANDS: [&str; 8] = ["As modelled", "Relaxed", "Flat", "Fist", "Point", "Peace", "Thumbs up", "Grip"];
pub const OUTER: [&str; 4] = ["None", "Jacket", "Long coat", "Vest"];
pub const SOCKS: [&str; 3] = ["None", "Ankle socks", "Long socks"];
pub const GLOVES: [&str; 3] = ["None", "Gloves", "Long gloves"];
pub const PATTERNS: [&str; 5] = ["Plain", "Stripes", "Hoops", "Checks", "Two tone"];
pub const TATTOOS: [&str; 5] = ["None", "Arm bands", "Sleeve", "Back piece", "Leg band"];
pub const ACCESSORIES: [&str; 10] =
    ["Glasses", "Sunglasses", "Cap", "Top hat", "Beanie", "Earrings", "Necklace", "Backpack", "Belt", "Wrist watch"];
pub const OUTFITS: [&str; 7] = ["Casual", "Sporty", "Office", "Winter", "Beach", "Adventurer", "Night out"];
pub const AGES: [&str; 5] = ["Child", "Teen", "Young adult", "Adult", "Elder"];
pub const HAND_L: usize = 7;
const EYE_GAP: f32 = 0.36;
const EYE_HIGH: f32 = -0.025;
const MOUTH_HIGH: f32 = -0.69;
pub const HAND_R: usize = 10;

pub fn outfit(l: &mut Look, i: usize) {
    l.pattern = [0, 0];
    l.outer = 0;
    l.socks = 0;
    l.gloves = 0;
    l.accessories = 0;
    let bit = |n: &str| 1u32 << ACCESSORIES.iter().position(|a| *a == n).unwrap_or(0);
    let (top, tc, bottom, bc, shoes, sc) = match i {
        0 => (1, [196, 64, 64], 2, [62, 74, 112], 1, [232, 230, 224]),
        1 => (2, [40, 160, 150], 1, [38, 40, 46], 1, [240, 120, 40]),
        2 => (3, [225, 230, 238], 2, [52, 56, 66], 1, [30, 24, 20]),
        3 => (5, [110, 60, 60], 2, [60, 60, 70], 2, [70, 48, 34]),
        4 => (4, [250, 200, 70], 1, [40, 110, 170], 0, [44, 38, 36]),
        5 => (3, [140, 128, 90], 2, [92, 74, 52], 2, [84, 56, 36]),
        _ => (2, [120, 30, 80], 3, [24, 22, 30], 2, [18, 16, 18]),
    };
    (l.top, l.top_col, l.bottom, l.bottom_col, l.shoes, l.shoes_col) = (top, tc, bottom, bc, shoes, sc);
    match i {
        1 => {
            l.socks = 1;
            l.socks_col = [240, 240, 240];
            l.accessories = bit("Wrist watch");
        }
        2 => {
            l.outer = 1;
            l.outer_col = [48, 52, 66];
            l.accessories = bit("Glasses") | bit("Belt") | bit("Wrist watch");
        }
        3 => {
            l.outer = 2;
            l.outer_col = [70, 78, 70];
            l.gloves = 1;
            l.gloves_col = [40, 34, 30];
            l.accessories = bit("Beanie");
        }
        4 => l.accessories = bit("Sunglasses") | bit("Cap"),
        5 => {
            l.outer = 3;
            l.outer_col = [110, 80, 50];
            l.gloves = 1;
            l.gloves_col = [96, 66, 42];
            l.accessories = bit("Backpack") | bit("Belt");
        }
        6 => l.accessories = bit("Earrings") | bit("Necklace"),
        _ => {}
    }
}

pub fn age(p: &mut Prop, i: usize) {
    let (height, head, legs, shoulders, hips, belly, arms) = match i {
        0 => (1.2, 1.28, 0.88, 0.82, 0.9, 1.02, 0.92),
        1 => (1.58, 1.08, 0.98, 0.92, 0.96, 0.96, 0.98),
        2 => (1.74, 1.0, 1.02, 1.0, 1.0, 0.96, 1.0),
        3 => (1.74, 1.0, 1.0, 1.02, 1.02, 1.06, 1.0),
        _ => (1.66, 1.02, 0.96, 0.94, 1.02, 1.14, 0.98),
    };
    p.height = height;
    p.body.head = head;
    p.body.legs = legs;
    p.body.shoulders = shoulders;
    p.body.hips = hips;
    p.body.belly = belly;
    p.body.arms = arms;
    if i == 4 {
        p.look.hair = [196, 194, 190];
    }
    if i == 0 {
        p.body.bust = 0.0;
        p.body.groin = 0.0;
        p.body.glutes = 1.0;
    }
}

pub struct Dice(u64);
impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 24) as u16 as f32 / u16::MAX as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

pub fn random_body(p: &mut Prop, seed: u64) {
    let mut d = Dice::new(seed);
    p.height = d.range(1.5, 1.95);
    p.build = d.range(0.85, 1.2);
    let b = &mut p.body;
    for v in [&mut b.head, &mut b.neck, &mut b.arms, &mut b.legs, &mut b.hands, &mut b.feet] {
        *v = d.range(0.94, 1.06);
    }
    for v in [&mut b.shoulders, &mut b.chest, &mut b.waist, &mut b.hips, &mut b.upper_arms, &mut b.thighs, &mut b.calves] {
        *v = d.range(0.85, 1.18);
    }
    b.belly = d.range(0.9, 1.3);
    b.glutes = d.range(0.85, 1.35);
    for (k, f) in p.look.face.iter_mut().enumerate() {
        *f = d.range(-0.5, 0.5) * if k == 9 { 0.6 } else { 1.0 };
    }
}

fn bump(u: Vec3, at: Vec3, wide: Vec3) -> f32 {
    let d = (u - at) / wide;
    (-d.length_squared()).exp()
}

pub fn morph_face(l: &Look, h: &Human, v: &mut [Vec3]) {
    let f = l.face.map(|x| x.clamp(-1.0, 1.0));
    if f[3..].iter().all(|x| *x == 0.0) {
        return;
    }
    let (c, r) = head_frame(h, &h.v);
    let low = jy(h, 4) - 0.01 * h.h / 1.7;
    for (i, p) in v.iter_mut().enumerate() {
        if h.w[i][0].0 != 4 || p.y <= low {
            continue;
        }
        let u = (*p - c) / r;
        let mut d = Vec3::ZERO;
        let nose = bump(u, Vec3::new(0.0, -0.38, 1.0), Vec3::new(0.2, 0.22, 0.3));
        d.z += nose * f[3] * 0.12;
        d.x += u.x * nose * f[3] * 0.5;
        d.z += bump(u, Vec3::new(0.0, -0.38, 1.0), Vec3::new(0.14, 0.14, 0.25)) * f[4] * 0.2;
        d.x += u.x * bump(u, Vec3::new(0.0, MOUTH_HIGH, 0.85), Vec3::new(0.45, 0.14, 0.4)) * f[5] * 0.28;
        let jaw = bump(Vec3::new(0.0, u.y, u.z), Vec3::new(0.0, -0.76, 0.35), Vec3::new(1.0, 0.3, 0.8));
        d.x += u.x * jaw * f[6] * 0.24;
        d.y -= bump(u, Vec3::new(0.0, -0.96, 0.7), Vec3::new(0.35, 0.25, 0.45)) * f[7] * 0.2;
        for sx in [-1.0f32, 1.0] {
            let cheek = bump(u, Vec3::new(sx * 0.58, -0.42, 0.72), Vec3::new(0.28, 0.24, 0.35));
            d += Vec3::new(sx * 0.6, 0.0, 0.8) * cheek * f[8] * 0.12;
            let ear = bump(u, Vec3::new(sx * 1.0, -0.05, -0.05), Vec3::new(0.2, 0.28, 0.28));
            d.x += sx * ear * f[9] * 0.2;
        }
        *p += d * r;
    }
}

pub struct Face<'a> {
    pub c: Vec3,
    pub r: Vec3,
    rest: &'a [Vec3],
    head: Vec<usize>,
}

impl<'a> Face<'a> {
    pub fn new(h: &Human, rest: &'a [Vec3]) -> Face<'a> {
        let (c, r) = head_frame(h, rest);
        let head = (0..rest.len()).filter(|i| h.w[*i][0].0 == 4).collect();
        Face { c, r, rest, head }
    }
    pub fn at(&self, x: f32, y: f32) -> Vec3 {
        let (px, py) = (self.c.x + x * self.r.x, self.c.y + y * self.r.y);
        let mut z = f32::MIN;
        for i in &self.head {
            let q = self.rest[*i];
            if (q.x - px).abs() < self.r.x * 0.17 && (q.y - py).abs() < self.r.y * 0.14 {
                z = z.max(q.z);
            }
        }
        if z == f32::MIN {
            z = self.c.z + self.r.z * (1.0 - (x * x + y * y) * 0.4).max(0.2);
        }
        Vec3::new(px, py, z)
    }
}

struct Mood {
    curve: f32,
    open: f32,
    brow_tilt: f32,
    brow_lift: f32,
    lids: [f32; 2],
}

fn mood(i: u8) -> Mood {
    let m = |curve, open, brow_tilt, brow_lift, l, r| Mood { curve, open, brow_tilt, brow_lift, lids: [l, r] };
    match i {
        1 => m(0.07, 0.0, 0.0, 0.0, 0.0, 0.0),
        2 => m(0.09, 0.08, 0.0, 0.02, 0.15, 0.15),
        3 => m(-0.07, 0.0, 0.01, -0.01, 0.0, 0.0),
        4 => m(0.0, 0.14, 0.0, 0.08, 0.0, 0.0),
        5 => m(-0.04, 0.02, -0.09, -0.04, 0.2, 0.2),
        6 => m(-0.06, 0.0, 0.08, 0.0, 0.25, 0.25),
        7 => m(0.06, 0.0, 0.0, 0.0, 1.0, 0.0),
        8 => m(0.01, 0.0, 0.0, -0.01, 1.0, 1.0),
        _ => m(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    }
}

fn head_piece(out: &mut Vec<Piece>, name: &'static str, color: [u8; 3], m: Mb, double: bool) {
    if !m.t.is_empty() {
        out.push(rigid(name, color, m, 4, double));
    }
}

fn mix_u8(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8)
}

pub fn eyes(l: &Look, skin: [u8; 3], face: &Face, out: &mut Vec<Piece>) {
    let mo = mood(l.expression);
    let (size, gap, high) = (1.0 + l.face[0] * 0.35, EYE_GAP + l.face[1] * 0.08, EYE_HIGH + l.face[2] * 0.08);
    let r = face.r;
    let spot = |sx: f32| face.at(sx * gap, high) + Vec3::new(0.0, 0.0, -r.z * 0.012);
    let rad = Vec3::new(r.x * 0.125 * size, r.y * 0.058 * size, r.z * 0.035);
    for (name, col, forward, sz) in
        [("sclera", [245u8, 245, 245], 0.0f32, 1.0f32), ("iris", l.eyes, 0.07, 0.56), ("pupil", [20, 18, 18], 0.12, 0.26)]
    {
        let mut m = Mb::new();
        for (k, sx) in [1.0f32, -1.0].into_iter().enumerate() {
            if mo.lids[k] < 1.0 {
                m.ellipsoid(
                    spot(sx) + Vec3::Z * rad.z * forward * 3.0,
                    rad * Vec3::new(sz * if sz < 1.0 { 0.62 } else { 1.0 }, sz.min(1.0) * if sz < 1.0 { 1.35 } else { 1.0 }, 1.0),
                    &|_| true,
                );
            }
        }
        head_piece(out, name, col, m, false);
    }
    let (mut glint, mut lid, mut lash) = (Mb::new(), Mb::new(), Mb::new());
    for (k, sx) in [1.0f32, -1.0].into_iter().enumerate() {
        let at = spot(sx);
        let shut = mo.lids[k];
        if shut < 1.0 {
            glint.ellipsoid(at + Vec3::new(rad.x * 0.12, rad.y * 0.2, rad.z * 1.5), rad * 0.1, &|_| true);
        }
        if shut > 0.0 {
            let edge = 1.0 - shut * 2.0;
            lid.ellipsoid(at + Vec3::Z * rad.z * 0.5, rad * 1.1, &|u| u.y >= edge.min(0.92) || shut >= 1.0);
        }
        let top = at.y + rad.y * (1.0 - shut * 1.5).max(-0.1);
        for s in 0..6 {
            let t = (s as f32 + 0.5) / 6.0 * 2.0 - 1.0;
            lash.ellipsoid(
                Vec3::new(at.x + t * rad.x, top - t * t * rad.y * 0.45, at.z + rad.z * 1.45 - t * t * rad.z * 0.8),
                Vec3::new(rad.x * 0.2, rad.y * 0.16, rad.z * 0.4),
                &|_| true,
            );
        }
    }
    head_piece(out, "eye_glint", [255, 255, 255], glint, false);
    head_piece(out, "eyelid", skin, lid, false);
    head_piece(out, "lashes", [28, 22, 20], lash, false);
    let mut brow = Mb::new();
    for sx in [1.0f32, -1.0] {
        let _at = spot(sx);
        for s in 0..7 {
            let t = (s as f32 + 0.5) / 7.0 * 2.0 - 1.0;
            let inward = -sx * t;
            let y = high + 0.13 + mo.brow_lift - inward * mo.brow_tilt - t * t * 0.025;
            let x = sx * gap + t * 0.2 * size;
            brow.ellipsoid(face.at(x, y) + Vec3::Z * r.z * 0.025, Vec3::new(r.x * 0.045, r.y * 0.022, r.z * 0.025), &|_| true);
        }
    }
    head_piece(out, "brows", mix_u8(l.hair, [20, 14, 10], 0.25), brow, false);
}

pub fn mouth(l: &Look, skin: [u8; 3], face: &Face, out: &mut Vec<Piece>) {
    let mo = mood(l.expression);
    let r = face.r;
    let half = 0.26 * (1.0 + l.face[5] * 0.28);
    let y0 = MOUTH_HIGH;
    let lip_col = if l.lipstick { l.lip } else { mix_u8(skin, [150, 60, 62], 0.45) };
    let mut lips = Mb::new();
    for lower in [false, true] {
        for s in 0..11 {
            let t = (s as f32 + 0.5) / 11.0 * 2.0 - 1.0;
            let gape = mo.open * (1.0 - t * t);
            let y = y0 + mo.curve * (t * t - 0.4) + if lower { -0.028 - gape } else { 0.014 + gape * 0.25 };
            let fat = if lower { 0.034 } else { 0.026 } * (1.0 - t * t * 0.6);
            lips.ellipsoid(face.at(t * half, y) + Vec3::Z * r.z * 0.012, Vec3::new(r.x * half * 0.12, r.y * fat, r.z * 0.035), &|_| true);
        }
    }
    head_piece(out, "lips", lip_col, lips, false);
    if mo.open > 0.0 {
        let mid = face.at(0.0, y0 - mo.open * 0.4);
        let (mut cave, mut teeth, mut tongue) = (Mb::new(), Mb::new(), Mb::new());
        cave.ellipsoid(mid + Vec3::Z * r.z * 0.004, Vec3::new(r.x * half * 0.86, r.y * (mo.open * 0.75 + 0.01), r.z * 0.02), &|_| true);
        for lower in [false, true] {
            for s in 0..8 {
                let t = (s as f32 + 0.5) / 8.0 * 2.0 - 1.0;
                let reach = mo.open * (1.0 - t * t * 0.7);
                let y = mid.y + r.y * reach * if lower { -0.48 } else { 0.48 };
                let at = Vec3::new(mid.x + t * r.x * half * 0.68, y, mid.z + r.z * (0.026 - t * t * 0.012));
                let size = Vec3::new(r.x * half * 0.075, r.y * reach * if lower { 0.13 } else { 0.2 }, r.z * 0.012);
                teeth.cuboid(at - size, at + size);
            }
        }
        tongue.ellipsoid(
            mid + Vec3::new(0.0, -r.y * mo.open * 0.34, r.z * 0.022),
            Vec3::new(r.x * half * 0.45, r.y * mo.open * 0.24, r.z * 0.016),
            &|_| true,
        );
        head_piece(out, "mouth_inside", [58, 18, 22], cave, false);
        head_piece(out, "teeth", [236, 232, 218], teeth, false);
        head_piece(out, "tongue", [186, 82, 88], tongue, false);
    }
}

pub fn makeup(l: &Look, skin: [u8; 3], face: &Face, out: &mut Vec<Piece>) {
    let r = face.r;
    if l.blush {
        let mut m = Mb::new();
        for sx in [-1.0f32, 1.0] {
            m.ellipsoid(face.at(sx * 0.52, -0.38) - Vec3::Z * r.z * 0.012, Vec3::new(r.x * 0.15, r.y * 0.075, r.z * 0.024), &|_| true);
        }
        head_piece(out, "blush", mix_u8(skin, [220, 90, 100], 0.42), m, false);
    }
    if l.eyeshadow {
        let (gap, high) = (EYE_GAP + l.face[1] * 0.08, EYE_HIGH + l.face[2] * 0.08);
        let mut m = Mb::new();
        for sx in [-1.0f32, 1.0] {
            for s in 0..5 {
                let t = (s as f32 + 0.5) / 5.0 * 2.0 - 1.0;
                m.ellipsoid(
                    face.at(sx * gap + t * 0.13, high + 0.075 - t * t * 0.03),
                    Vec3::new(r.x * 0.06, r.y * 0.035, r.z * 0.022),
                    &|_| true,
                );
            }
        }
        head_piece(out, "eyeshadow", mix_u8(skin, l.lip, 0.6), m, false);
    }
    if l.freckles {
        let mut d = Dice::new(41);
        let mut m = Mb::new();
        for k in 0..36 {
            let sx = if k % 2 == 0 { -1.0 } else { 1.0 };
            let (x, y) = (sx * d.range(0.14, 0.58), d.range(-0.38, -0.2));
            m.ellipsoid(face.at(x, y) + Vec3::Z * r.z * 0.004, Vec3::new(r.x * 0.014, r.y * 0.011, r.z * 0.012), &|_| true);
        }
        head_piece(out, "freckles", mix_u8(skin, [120, 70, 40], 0.55), m, false);
    }
}

fn curls(i: u8, side: usize) -> ([f32; 4], f32, f32) {
    let _ = side;
    match i {
        2 => ([0.0; 4], 0.0, 0.04),
        3 => ([1.0; 4], 0.8, 0.0),
        4 => ([0.0, 1.0, 1.0, 1.0], 0.7, 0.0),
        5 => ([0.0, 0.0, 1.0, 1.0], 0.75, 0.22),
        6 => ([1.0; 4], -0.15, 0.0),
        7 => ([0.55; 4], 0.5, 0.0),
        _ => ([0.22, 0.28, 0.34, 0.4], 0.2, 0.05),
    }
}

fn tube(m: &mut Mb, a: Vec3, b: Vec3, ra: f32, rb: f32) {
    let d = (b - a).normalize_or_zero();
    let x = d.any_orthonormal_vector();
    let y = d.cross(x);
    let n = 8;
    for k in 0..n {
        let (p, q) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
        let (u, v) = (x * p.cos() + y * p.sin(), x * q.cos() + y * q.sin());
        m.tri(a + u * ra, a + v * ra, b + v * rb, u, v, v);
        m.tri(a + u * ra, b + v * rb, b + u * rb, u, v, u);
    }
    m.ellipsoid(b, Vec3::splat(rb), &|_| true);
    m.ellipsoid(a, Vec3::splat(ra), &|_| true);
}

pub fn finger_hand(h: &Human, joint: usize, pose: u8, skin: [u8; 3], nail: Option<[u8; 3]>, glove: Option<[u8; 3]>) -> Vec<Piece> {
    let wrist = h.inv_bind[joint].inverse().w_axis.truncate();
    let reach = h.ends[joint] - wrist;
    let len = reach.length().max(0.04 * h.h / 1.7);
    let d = reach.normalize_or(-Vec3::Y);
    let thumb_way = (Vec3::Z - d * d.z).normalize_or(Vec3::X);
    let mut palm = d.cross(thumb_way).normalize_or(Vec3::X);
    let inward = Vec3::new(-wrist.x.signum() * d.y.abs(), -d.x.abs(), 0.0);
    if palm.dot(inward) < 0.0 {
        palm = -palm;
    }
    let (fingers, thumb, spread) = curls(pose, usize::from(joint == HAND_R));
    let w = len * 0.44;
    let rad = w * 0.13;
    let (mut flesh, mut nails) = (Mb::new(), Mb::new());
    for row in 0..4 {
        let s = (row as f32 / 3.0 - 0.5) * w * 0.74;
        tube(&mut flesh, wrist + thumb_way * s * 0.55, wrist + d * len * 0.46 + thumb_way * s, rad * 1.25, rad * 1.15);
    }
    for (f, curl) in fingers.iter().enumerate() {
        let along = 0.5 - f as f32 / 3.0;
        let full = len * [0.5, 0.56, 0.53, 0.42][f];
        let mut at = wrist + d * len * 0.47 + thumb_way * along * w * 0.74;
        let mut dir = (d + thumb_way * along * spread * 2.0).normalize_or(d);
        let axis = dir.cross(palm).normalize_or(thumb_way);
        for (bone, share) in [0.44f32, 0.32, 0.24].into_iter().enumerate() {
            let bend = curl * [1.25f32, 1.55, 1.05][bone];
            dir = glam::Quat::from_axis_angle(axis, bend) * dir;
            let next = at + dir * full * share;
            let (ra, rb) = (rad * (1.0 - bone as f32 * 0.14), rad * (0.86 - bone as f32 * 0.14));
            tube(&mut flesh, at, next, ra, rb);
            if bone == 2 && nail.is_some() {
                let back = (glam::Quat::from_axis_angle(axis, std::f32::consts::FRAC_PI_2) * dir).normalize_or(-palm);
                let back = if back.dot(palm) > 0.0 { -back } else { back };
                nails.ellipsoid(at.lerp(next, 0.75) + back * rb * 0.82, Vec3::splat(rb * 0.55), &|_| true);
            }
            at = next;
        }
    }
    let mut at = wrist + d * len * 0.14 + thumb_way * w * 0.34;
    let mut dir = (d * 0.75 + thumb_way * 0.62).normalize_or(d);
    for (bone, share) in [0.58f32, 0.42].into_iter().enumerate() {
        if thumb > 0.0 {
            let toward = (palm * 0.8 - thumb_way * 0.6).normalize_or(palm);
            dir = dir.lerp(toward, thumb * 0.5).normalize_or(dir);
        } else if thumb < 0.0 {
            dir = dir.lerp(thumb_way, -thumb * 4.0 * 0.5).normalize_or(dir);
        }
        let next = at + dir * len * 0.4 * share;
        tube(&mut flesh, at, next, rad * (1.35 - bone as f32 * 0.25), rad * (1.05 - bone as f32 * 0.2));
        at = next;
    }
    let name = if joint == HAND_L { "hand_left" } else { "hand_right" };
    let mut out = vec![rigid(name, glove.unwrap_or(skin), flesh, joint as u8, false)];
    if let (Some(c), None) = (nail, glove) {
        if !nails.t.is_empty() {
            out.push(rigid("nails", c, nails, joint as u8, false));
        }
    }
    out
}

pub fn replaces(l: &Look, h: &Human, tri: usize) -> bool {
    let d = h.dom.get(tri).copied().unwrap_or(0) as usize;
    (d == HAND_L && l.hands[0] > 0) || (d == HAND_R && l.hands[1] > 0)
}

fn refined(mut piece: Piece) -> Piece {
    let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
    let triangles = std::mem::take(&mut piece.t);
    let sources = std::mem::take(&mut piece.src);
    let mut half = |piece: &mut Piece, a: u32, b: u32| {
        *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
            let (i, j) = (a as usize, b as usize);
            piece.v.push((piece.v[i] + piece.v[j]) * 0.5);
            piece.n.push((piece.n[i] + piece.n[j]).normalize_or_zero());
            piece.w.push(piece.w[i]);
            if !piece.base.is_empty() {
                piece.base.push((piece.base[i] + piece.base[j]) * 0.5);
            }
            piece.v.len() as u32 - 1
        })
    };
    for (t, from) in triangles.iter().zip(sources) {
        let [a, b, c] = *t;
        let (ab, bc, ca) = (half(&mut piece, a, b), half(&mut piece, b, c), half(&mut piece, c, a));
        piece.t.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
        piece.src.extend([from; 4]);
    }
    piece
}

pub fn patterned(piece: Piece, pattern: u8, color: [u8; 3], unit: f32) -> Vec<Piece> {
    if pattern == 0 || piece.t.is_empty() {
        return vec![piece];
    }
    let piece = refined(refined(piece));
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for v in &piece.v {
        lo = lo.min(v.y);
        hi = hi.max(v.y);
    }
    let mut first = Piece { t: vec![], src: vec![], ..piece.clone() };
    let mut second = Piece { t: vec![], src: vec![], color: rgbf(color), ..piece.clone() };
    second.name = match piece.name {
        "top" => "top_pattern",
        _ => "bottom_pattern",
    };
    let odd = |x: f32, step: f32| (x / (step * unit)).floor().rem_euclid(2.0) >= 1.0;
    for (k, t) in piece.t.iter().enumerate() {
        let c = (piece.v[t[0] as usize] + piece.v[t[1] as usize] + piece.v[t[2] as usize]) / 3.0;
        let accent = match pattern {
            1 => odd(c.x, 0.032),
            2 => odd(c.y, 0.045),
            3 => odd(c.x, 0.05) != odd(c.y, 0.05),
            _ => c.y < (lo + hi) * 0.5,
        };
        let into = if accent { &mut second } else { &mut first };
        into.t.push(*t);
        into.src.push(piece.src[k]);
    }
    [first, second].into_iter().filter(|p| !p.t.is_empty()).collect()
}

pub fn body_hair(l: &Look, h: &Human, rest: &[Vec3], nrm: &[Vec3], out: &mut Vec<Piece>) {
    if l.body_hair == 0 {
        return;
    }
    let s = h.h / 1.7;
    let mut d = Dice::new(97);
    let mut p = Piece::empty("body_hair", mix_u8(l.hair, [20, 14, 10], 0.15));
    p.double = true;
    let share = l.body_hair.min(3) as f32 * 0.09;
    for (k, t) in h.t.iter().enumerate() {
        let j = h.dom.get(k).copied().unwrap_or(0);
        if !matches!(j, 2 | 6 | 9 | 12 | 15) || d.unit() > share {
            continue;
        }
        let i = t[0] as usize;
        if j == 2 && nrm[i].z < 0.5 {
            continue;
        }
        let side = nrm[i].any_orthonormal_vector() * 0.0009 * s;
        let tip = rest[i] + (nrm[i] * 0.007 - Vec3::Y * 0.006) * s;
        let n = p.v.len() as u32;
        p.v.extend([rest[i] - side, rest[i] + side, tip]);
        p.n.extend([nrm[i]; 3]);
        p.w.extend([h.w[i]; 3]);
        p.t.push([n, n + 1, n + 2]);
        p.src.push(j);
    }
    if !p.t.is_empty() {
        out.push(p);
    }
}

pub fn tattoo(l: &Look, h: &Human, rest: &[Vec3], nrm: &[Vec3], out: &mut Vec<Piece>) {
    if l.tattoo == 0 {
        return;
    }
    let s = h.h / 1.7;
    let band = |t: [usize; 3], joint: usize, from: f32, to: f32| {
        let a = h.inv_bind[joint].inverse().w_axis.truncate();
        let ab = h.ends[joint] - a;
        let c = (rest[t[0]] + rest[t[1]] + rest[t[2]]) / 3.0;
        let along = (c - a).dot(ab) / ab.length_squared().max(1e-9);
        h.w[t[0]][0].0 as usize == joint && along >= from && along <= to
    };
    let keep = |t: [usize; 3]| match l.tattoo {
        1 => [5usize, 8].iter().any(|j| band(t, *j, 0.45, 0.65)),
        2 => {
            let c = (rest[t[0]] + rest[t[1]] + rest[t[2]]) / 3.0;
            (band(t, 5, 0.1, 1.0) || band(t, 6, 0.0, 0.8)) && ((c.y * 70.0 / s).sin() + (c.z * 90.0 / s).sin()) > 0.1
        }
        3 => {
            let c = (rest[t[0]] + rest[t[1]] + rest[t[2]]) / 3.0;
            band(t, 2, -0.2, 1.1) && nrm[t[0]].z < -0.6 && (c.x.abs() * 80.0 / s + c.y * 45.0 / s).sin() > 0.0
        }
        _ => band(t, 11, 0.55, 0.68),
    };
    let piece = shell("tattoo", l.tattoo_col, h, rest, nrm, 0.0012 * s, &keep);
    if !piece.t.is_empty() {
        out.push(piece);
    }
}

pub fn layers(l: &Look, h: &Human, rest: &[Vec3], nrm: &[Vec3], out: &mut Vec<Piece>) {
    let s = h.h / 1.7;
    let d = |i: usize| h.w[i][0].0;
    let all = |t: [usize; 3], set: &[u8]| t.iter().filter(|i| set.contains(&d(**i))).count() >= 2;
    let yy = |t: [usize; 3]| (rest[t[0]].y + rest[t[1]].y + rest[t[2]].y) / 3.0;
    let (y0, y1, y11, y12, y13) = (jy(h, 0), jy(h, 1), jy(h, 11), jy(h, 12), jy(h, 13));
    let open_front = |t: [usize; 3]| {
        let c = (rest[t[0]] + rest[t[1]] + rest[t[2]]) / 3.0;
        nrm[t[0]].z > 0.4 && c.x.abs() < 0.035 * s
    };
    let hip_high = |t: [usize; 3]| all(t, &[0]) && yy(t) >= y0 + (y1 - y0) * 0.2;
    let thick = 0.024 * s;
    let outer: Option<Box<dyn Fn([usize; 3]) -> bool>> = match l.outer {
        1 => Some(Box::new(move |t| !open_front(t) && (all(t, &[1, 2, 5, 6, 8, 9]) || hip_high(t)))),
        2 => Some(Box::new(move |t| {
            !open_front(t) && (all(t, &[0, 1, 2, 5, 6, 8, 9]) || (all(t, &[11, 14]) && yy(t) > y12 + (y11 - y12) * 0.12))
        })),
        3 => Some(Box::new(move |t| !open_front(t) && (all(t, &[1, 2]) || hip_high(t)))),
        _ => None,
    };
    if let Some(keep) = outer {
        out.push(shell("outer", l.outer_col, h, rest, nrm, thick, &*keep));
    }
    if l.socks > 0 {
        let up = if l.socks == 1 { 0.18 } else { 0.9 };
        out.push(shell("socks", l.socks_col, h, rest, nrm, 0.006 * s, &|t| {
            all(t, &[13, 16]) || (all(t, &[12, 15]) && yy(t) < y13 + (y12 - y13) * up)
        }));
    }
    if l.gloves > 0 {
        let long = l.gloves == 2;
        out.push(shell("gloves", l.gloves_col, h, rest, nrm, 0.007 * s, &|t| {
            (all(t, &[7]) && l.hands[0] == 0) || (all(t, &[10]) && l.hands[1] == 0) || (long && all(t, &[6, 9]))
        }));
    }
}

fn ring(m: &mut Mb, centre: Vec3, rx: f32, rz: f32, thick: f32, tilt: f32) {
    let n = 24;
    let at = |k: usize| {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        centre + Vec3::new(a.cos() * rx, -a.sin() * tilt, a.sin() * rz)
    };
    for k in 0..n {
        tube(m, at(k), at(k + 1), thick, thick);
    }
}

fn around(h: &Human, rest: &[Vec3], joints: &[u8], y: f32, half: f32) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (i, v) in rest.iter().enumerate() {
        if joints.contains(&h.w[i][0].0) && (v.y - y).abs() < half {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
    }
    if lo.x > hi.x {
        return (Vec3::new(0.0, y, 0.0), Vec3::new(0.12, half, 0.09) * h.h / 1.7);
    }
    ((lo + hi) * 0.5, (hi - lo) * 0.5)
}

pub fn accessories(l: &Look, h: &Human, rest: &[Vec3], face: &Face, out: &mut Vec<Piece>) {
    let s = h.h / 1.7;
    let (c, r) = (face.c, face.r);
    let has = |n: &str| ACCESSORIES.iter().position(|a| *a == n).is_some_and(|i| l.accessories & (1 << i) != 0);
    let col = l.acc_col;
    let (gap, high) = (EYE_GAP + l.face[1] * 0.08, EYE_HIGH + l.face[2] * 0.08);
    if has("Glasses") || has("Sunglasses") {
        let (mut frame, mut lens) = (Mb::new(), Mb::new());
        let z = face.at(gap, high).z.max(face.at(0.0, high - 0.1).z) + r.z * 0.05;
        for sx in [-1.0f32, 1.0] {
            let mid = Vec3::new(c.x + sx * r.x * gap, c.y + r.y * high, z);
            let n = 18;
            let at = |k: usize| {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                mid + Vec3::new(a.cos() * r.x * 0.25, a.sin() * r.y * 0.17, 0.0)
            };
            for k in 0..n {
                tube(&mut frame, at(k), at(k + 1), r.x * 0.018, r.x * 0.018);
                if has("Sunglasses") {
                    lens.flat(mid, at(k), at(k + 1));
                }
            }
            let hinge = mid + Vec3::X * sx * r.x * 0.25;
            let temple = Vec3::new(c.x + sx * r.x * 1.1, hinge.y, c.z + r.z * 0.55);
            tube(&mut frame, hinge, temple, r.x * 0.016, r.x * 0.016);
            tube(&mut frame, temple, Vec3::new(temple.x, c.y, c.z - r.z * 0.1), r.x * 0.016, r.x * 0.016);
        }
        tube(
            &mut frame,
            Vec3::new(c.x - r.x * (gap - 0.25), c.y + r.y * high, z),
            Vec3::new(c.x + r.x * (gap - 0.25), c.y + r.y * high, z),
            r.x * 0.016,
            r.x * 0.016,
        );
        head_piece(out, "glasses", col, frame, true);
        head_piece(out, "lenses", [26, 30, 38], lens, true);
    }
    if has("Cap") || has("Beanie") || has("Top hat") {
        let mut m = Mb::new();
        if has("Top hat") {
            let base = c.y + r.y * 0.72;
            ring(&mut m, Vec3::new(c.x, base, c.z), r.x * 1.35, r.z * 1.3, r.y * 0.07, 0.0);
            tube(&mut m, Vec3::new(c.x, base, c.z), Vec3::new(c.x, base + r.y * 1.25, c.z), r.x * 0.85, r.x * 0.88);
        } else {
            let low = if has("Beanie") { 0.28 } else { 0.42 };
            m.ellipsoid(c + Vec3::Y * r.y * 0.08, r * 1.15, &|u| u.y > low);
            if has("Beanie") {
                ring(&mut m, c + Vec3::Y * r.y * 0.4, r.x * 1.07, r.z * 1.09, r.y * 0.075, 0.0);
            } else {
                m.ellipsoid(c + Vec3::new(0.0, r.y * 0.58, r.z * 1.15), Vec3::new(r.x * 0.72, r.y * 0.07, r.z * 0.55), &|u| u.z > -0.2);
            }
        }
        head_piece(out, "hat", col, m, true);
    }
    if has("Earrings") {
        let mut m = Mb::new();
        for sx in [-1.0f32, 1.0] {
            ring(&mut m, c + Vec3::new(sx * r.x * 1.04, -r.y * 0.38, -r.z * 0.05), r.x * 0.11, r.z * 0.03, r.x * 0.022, r.y * 0.0);
            m.ellipsoid(c + Vec3::new(sx * r.x * 1.04, -r.y * 0.5, -r.z * 0.05), r * 0.07, &|_| true);
        }
        head_piece(out, "earrings", [228, 190, 90], m, false);
    }
    if has("Necklace") {
        let (mid, half) = around(h, rest, &[2, 3], jy(h, 3), 0.025 * s);
        let mut m = Mb::new();
        ring(&mut m, mid, half.x.min(0.1 * s) * 1.08, half.z * 1.12, 0.0045 * s, 0.045 * s);
        out.push(rigid("necklace", [228, 190, 90], m, 2, false));
    }
    if has("Belt") {
        let y = jy(h, 0) + (jy(h, 1) - jy(h, 0)) * 0.45;
        let (mid, half) = around(h, rest, &[0, 1], y, 0.03 * s);
        let mut m = Mb::new();
        ring(&mut m, Vec3::new(mid.x, y, mid.z), half.x * 1.07, half.z * 1.12, 0.018 * s, 0.0);
        let buckle = Vec3::new(mid.x, y, mid.z + half.z * 1.2);
        m.cuboid(buckle - Vec3::new(0.025, 0.022, 0.008) * s, buckle + Vec3::new(0.025, 0.022, 0.008) * s);
        out.push(rigid("belt", col, m, 0, false));
    }
    if has("Backpack") {
        let (mid, half) = around(h, rest, &[2], (jy(h, 2) + jy(h, 3)) * 0.5, (jy(h, 3) - jy(h, 2)) * 0.5);
        let back = mid.z - half.z;
        let mut m = Mb::new();
        m.ellipsoid(Vec3::new(mid.x, mid.y - 0.03 * s, back - 0.075 * s), Vec3::new(0.14, 0.19, 0.095) * s, &|_| true);
        for sx in [-1.0f32, 1.0] {
            let x = mid.x + sx * half.x * 0.55;
            let over = Vec3::new(x, mid.y + half.y * 0.95, mid.z);
            tube(&mut m, Vec3::new(x, mid.y + 0.06 * s, back - 0.03 * s), over, 0.011 * s, 0.011 * s);
            tube(&mut m, over, Vec3::new(x, mid.y - half.y * 0.6, mid.z + half.z * 1.12), 0.011 * s, 0.011 * s);
        }
        out.push(rigid("backpack", col, m, 2, false));
    }
    if has("Wrist watch") {
        let wrist = h.inv_bind[HAND_L].inverse().w_axis.truncate();
        let along = (h.ends[6] - h.inv_bind[6].inverse().w_axis.truncate()).normalize_or(-Vec3::Y);
        let at = wrist - along * 0.025 * s;
        let x = along.any_orthonormal_vector();
        let y = along.cross(x);
        let around: Vec<f32> = rest
            .iter()
            .enumerate()
            .filter(|(i, v)| h.w[*i][0].0 == 6 && (**v - at).dot(along).abs() < 0.02 * s)
            .map(|(_, v)| ((*v - at) - along * (*v - at).dot(along)).length())
            .collect();
        let wide = if around.is_empty() { 0.026 * s } else { around.iter().sum::<f32>() / around.len() as f32 }.clamp(0.018 * s, 0.036 * s);
        let mut m = Mb::new();
        let n = 18;
        let pt = |k: usize| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            at + (x * a.cos() + y * a.sin()) * wide * 1.06
        };
        for k in 0..n {
            tube(&mut m, pt(k), pt(k + 1), 0.006 * s, 0.006 * s);
        }
        m.ellipsoid(at + Vec3::Z * wide * 1.1, Vec3::splat(0.017 * s), &|_| true);
        out.push(rigid("watch", col, m, 6, false));
    }
}

pub(super) fn curtain(m: &mut Mb, c: Vec3, r: Vec3, drop: f32, flare: f32) {
    let (around, down) = (30, 9);
    let point = |k: usize, row: usize| {
        let a = 0.5 + (std::f32::consts::TAU - 1.0) * k as f32 / around as f32;
        let t = row as f32 / down as f32;
        let wide = 1.06 + (flare - 1.06) * t;
        let sweep = if t > 0.75 { 1.0 - (t - 0.75) * 0.35 } else { 1.0 };
        Vec3::new(
            c.x + a.sin() * r.x * wide * sweep,
            c.y + r.y * 0.25 - r.y * drop * t,
            c.z + a.cos() * r.z * wide * 0.98 * sweep - r.z * 0.05,
        )
    };
    for row in 0..down {
        for k in 0..around {
            m.quad(point(k, row), point(k, row + 1), point(k + 1, row + 1), point(k + 1, row));
        }
    }
}

pub(super) fn strand_hair(face: &Face, style: u8, m: &mut Mb) {
    let (c, r) = (face.c, face.r);
    let mut d = Dice::new(1000 + style as u64);
    match style {
        7 => {
            for _ in 0..170 {
                let (a, b) = (d.range(0.0, std::f32::consts::TAU), d.range(0.0, 1.0f32).acos());
                let u = Vec3::new(a.cos() * b.sin(), b.cos(), a.sin() * b.sin());
                if u.z > 0.35 && u.y < 0.55 {
                    continue;
                }
                m.ellipsoid(c + Vec3::Y * r.y * 0.3 + u * r * 1.25, r * d.range(0.2, 0.32), &|_| true);
            }
        }
        8 => {
            m.ellipsoid(c + Vec3::Y * r.y * 0.03, r * 1.03, &|u| u.y > 0.3);
            for k in 0..12 {
                let t = k as f32 / 11.0;
                let a = -0.9 + t * 2.7;
                let base = c + Vec3::new(0.0, a.cos() * r.y, a.sin() * -r.z);
                let tip = c + Vec3::new(0.0, a.cos() * r.y * 1.65, a.sin() * -r.z * 1.55);
                tube(m, base, tip, r.x * 0.17, r.x * 0.02);
            }
        }
        9 => {
            m.ellipsoid(c + Vec3::new(0.0, r.y * 0.04, -r.z * 0.04), r * 1.07, &|u| !(u.z > 0.2 && u.y < 0.5) && u.y > -0.1);
            m.ellipsoid(c + Vec3::new(0.0, r.y * 0.95, -r.z * 0.75), r * 0.42, &|_| true);
        }
        10 => {
            m.ellipsoid(c + Vec3::Y * r.y * 0.04, r * 1.05, &|u| !(u.z > 0.2 && u.y < 0.5) && u.y > 0.1);
            for _ in 0..90 {
                let (a, y) = (d.range(0.0, std::f32::consts::TAU), d.range(0.25, 0.95));
                let side = (1.0f32 - y * y).sqrt();
                let u = Vec3::new(a.cos() * side, y, a.sin() * side);
                if u.z > 0.3 && u.y < 0.6 {
                    continue;
                }
                let base = c + u * r * 1.02;
                tube(m, base, base + (u + Vec3::Y * 0.5).normalize() * r.x * d.range(0.35, 0.65), r.x * 0.1, r.x * 0.008);
            }
        }
        _ => {
            m.ellipsoid(c + Vec3::new(0.0, r.y * 0.04, -r.z * 0.04), r * 1.05, &|u| !(u.z > 0.2 && u.y < 0.5) && u.y > 0.0);
            let strands = 320;
            for k in 0..strands {
                let a = 2.2 + (k as f32 / strands as f32) * 5.0;
                let (y, wave) = (d.range(0.15, 0.85), d.range(0.0, std::f32::consts::TAU));
                let side = (1.0f32 - y * y).sqrt();
                let u = Vec3::new(a.cos() * side, y, a.sin() * side);
                if u.z > 0.35 {
                    continue;
                }
                let mut at = c + u * r * 1.06;
                let drop = r.y * d.range(1.7, 2.6) / 7.0;
                let flat = Vec3::new(-u.z, 0.0, u.x).normalize_or(Vec3::X) * r.x * 0.1;
                for seg in 0..7 {
                    let out = if seg < 2 { Vec3::new(u.x, 0.0, u.z) * r.x * 0.14 } else { Vec3::ZERO };
                    let swing = Vec3::new(u.x, 0.0, u.z) * (wave + seg as f32).sin() * r.x * 0.035;
                    let next = at - Vec3::Y * drop + out + swing;
                    let (w0, w1) = (flat * (1.0 - seg as f32 / 8.0), flat * (1.0 - (seg + 1) as f32 / 8.0));
                    m.quad(at - w0, at + w0, next + w1, next - w1);
                    at = next;
                }
            }
        }
    }
}

pub fn sway(p: &Prop, h: &Human, piece: &Piece, mats: &[Mat4; 17], v: &mut [Vec3]) {
    if !p.look.bounce || p.sway == [0.0; 3] || !matches!(piece.name, "hair" | "earrings") {
        return;
    }
    let pull = Vec3::from_array(p.sway);
    let top = mats[4].transform_point3(h.inv_bind[4].inverse().w_axis.truncate()).y + 0.12 * h.h / 1.7;
    let reach = 0.45 * h.h / 1.7;
    for q in v.iter_mut() {
        let loose = ((top - q.y) / reach).clamp(0.0, 1.0);
        *q += pull * loose * 0.85;
    }
}

pub fn lag(p: &Prop, h: &Human, before: &[[f32; 3]]) -> [f32; 3] {
    let mut earlier = p.clone();
    earlier.pose = before.to_vec();
    let head = |q: &Prop| {
        let (world, _) = human_mats(q, h);
        world[4].transform_point3(Vec3::new(0.0, 0.1 * h.h / 1.7, 0.0))
    };
    (head(&earlier) - head(p)).clamp_length_max(0.12 * h.h / 1.7).to_array()
}

pub fn controls(ui: &mut egui::Ui, p: &mut Prop, todo: &mut Vec<&'static str>) {
    fn pick(ui: &mut egui::Ui, id: &str, label: &str, names: &[&str], v: &mut u8) {
        ui.horizontal(|ui| {
            ui.add_sized([76.0, 20.0], egui::Label::new(egui::RichText::new(label).color(theme::TEXT_SECONDARY)));
            crate::theme::kit::ComboBox::from_id_salt(id).width(120.0).selected_text(names[*v as usize % names.len()]).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    crate::theme::kit::selectable_value(ui, v, i as u8, *n);
                }
            });
        });
    }
    fn part(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
        egui::CollapsingHeader::new(title).id_salt(("character_part", title)).show(ui, body);
    }
    part(ui, "Presets", |ui| {
        ui.label(egui::RichText::new("Outfit").color(theme::TEXT_SECONDARY));
        ui.horizontal_wrapped(|ui| {
            for (i, n) in OUTFITS.iter().enumerate() {
                if crate::theme::small(ui, *n).clicked() {
                    outfit(&mut p.look, i);
                }
            }
        });
        ui.label(egui::RichText::new("Age").color(theme::TEXT_SECONDARY));
        ui.horizontal_wrapped(|ui| {
            for (i, n) in AGES.iter().enumerate() {
                if crate::theme::small(ui, *n).clicked() {
                    age(p, i);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(crate::theme::drag_value(&mut p.look.seed).prefix("Seed "));
            if crate::theme::btn(ui, "Random body").clicked() {
                let seed = p.look.seed;
                random_body(p, seed);
                p.look.seed = seed.wrapping_add(1);
            }
        });
    });
    part(ui, "Face", |ui| {
        for (i, n) in FACE.iter().enumerate() {
            ui.add(theme::slider(&mut p.look.face[i], -1.0..=1.0).text(*n));
        }
        if crate::theme::small(ui, "Reset face").clicked() {
            p.look.face = [0.0; 10];
        }
        pick(ui, "look_expression", "Expression", &EXPRESSIONS, &mut p.look.expression);
        crate::forge_ui::toggle(ui, &mut p.look.mouth_on, "draw mouth", "Lips, teeth and tongue");
    });
    part(ui, "Makeup and skin", |ui| {
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Skin picture…")
                .on_hover_text("A picture wrapped round the body: see-through parts keep the skin tone")
                .clicked()
            {
                super::skin::forget(&p.look.skin_image);
                todo.push("skin_image");
            }
            if crate::theme::btn(ui, "Save template…").on_hover_text("The body's outline to paint over").clicked() {
                todo.push("skin_template");
            }
            if !p.look.skin_image.is_empty() && crate::theme::small(ui, crate::theme::danger("Remove")).clicked() {
                p.look.skin_image.clear();
            }
        });
        let l = &mut p.look;
        ui.horizontal(|ui| {
            crate::theme::kit::checkbox(ui, &mut l.lipstick, "Lipstick");
            crate::theme::kit::color_edit_button_srgb(ui, &mut l.lip);
        });
        crate::theme::kit::checkbox(ui, &mut l.blush, "Blush");
        crate::theme::kit::checkbox(ui, &mut l.eyeshadow, "Eyeshadow");
        crate::theme::kit::checkbox(ui, &mut l.freckles, "Freckles");
        pick(ui, "look_tattoo", "Tattoo", &TATTOOS, &mut l.tattoo);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Ink").color(theme::TEXT_SECONDARY));
            crate::theme::kit::color_edit_button_srgb(ui, &mut l.tattoo_col);
        });
        ui.add(theme::slider(&mut l.body_hair, 0..=3).text("Body hair"));
    });
    part(ui, "Hands", |ui| {
        let l = &mut p.look;
        pick(ui, "look_hand_l", "Left hand", &HANDS, &mut l.hands[0]);
        pick(ui, "look_hand_r", "Right hand", &HANDS, &mut l.hands[1]);
        ui.horizontal(|ui| {
            crate::theme::kit::checkbox(ui, &mut l.nails, "Painted nails");
            crate::theme::kit::color_edit_button_srgb(ui, &mut l.nail_col);
        });
    });
    part(ui, "Layers and patterns", |ui| {
        let l = &mut p.look;
        for (id, label, names, value, colour) in [
            ("look_outer", "Over layer", &OUTER[..], &mut l.outer, &mut l.outer_col),
            ("look_socks", "Socks", &SOCKS[..], &mut l.socks, &mut l.socks_col),
            ("look_gloves", "Gloves", &GLOVES[..], &mut l.gloves, &mut l.gloves_col),
        ] {
            pick(ui, id, label, names, value);
            crate::theme::kit::color_edit_button_srgb(ui, colour);
        }
        for (i, (id, label)) in [("look_pat_top", "Top pattern"), ("look_pat_bottom", "Bottom pattern")].into_iter().enumerate() {
            pick(ui, id, label, &PATTERNS, &mut l.pattern[i]);
            crate::theme::kit::color_edit_button_srgb(ui, &mut l.pattern_col[i]);
        }
    });
    part(ui, "Accessories", |ui| {
        let l = &mut p.look;
        ui.horizontal_wrapped(|ui| {
            for (i, n) in ACCESSORIES.iter().enumerate() {
                let mut on = l.accessories & (1 << i) != 0;
                if crate::theme::kit::checkbox(ui, &mut on, *n).changed() {
                    l.accessories ^= 1 << i;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Colour").color(theme::TEXT_SECONDARY));
            crate::theme::kit::color_edit_button_srgb(ui, &mut l.acc_col);
        });
        crate::forge_ui::toggle(ui, &mut l.bounce, "loose parts swing", "Hair, earrings and bust lag behind while a clip plays");
    });
    part(ui, "Character library", |ui| super::library::ui(ui, p));
}
