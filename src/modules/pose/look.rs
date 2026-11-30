use super::*;

pub mod detail;
pub mod library;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Look {
    pub hair_style: u8,
    pub hair: [u8; 3],
    pub eyes_on: bool,
    pub eyes: [u8; 3],
    pub top: u8,
    pub top_col: [u8; 3],
    pub bottom: u8,
    pub bottom_col: [u8; 3],
    pub shoes: u8,
    pub shoes_col: [u8; 3],
    pub face: [f32; 10],
    pub expression: u8,
    pub mouth_on: bool,
    pub lip: [u8; 3],
    pub lipstick: bool,
    pub blush: bool,
    pub eyeshadow: bool,
    pub freckles: bool,
    pub hands: [u8; 2],
    pub nails: bool,
    pub nail_col: [u8; 3],
    pub outer: u8,
    pub outer_col: [u8; 3],
    pub socks: u8,
    pub socks_col: [u8; 3],
    pub gloves: u8,
    pub gloves_col: [u8; 3],
    pub pattern: [u8; 2],
    pub pattern_col: [[u8; 3]; 2],
    pub accessories: u32,
    pub acc_col: [u8; 3],
    pub tattoo: u8,
    pub tattoo_col: [u8; 3],
    pub body_hair: u8,
    pub bounce: bool,
    pub seed: u64,
}
impl Default for Look {
    fn default() -> Self {
        Look {
            hair_style: 0,
            hair: [64, 42, 30],
            eyes_on: false,
            eyes: [70, 120, 180],
            top: 0,
            top_col: [196, 64, 64],
            bottom: 0,
            bottom_col: [62, 74, 112],
            shoes: 0,
            shoes_col: [44, 38, 36],
            face: [0.0; 10],
            expression: 0,
            mouth_on: false,
            lip: [176, 56, 72],
            lipstick: false,
            blush: false,
            eyeshadow: false,
            freckles: false,
            hands: [0, 0],
            nails: false,
            nail_col: [182, 52, 66],
            outer: 0,
            outer_col: [58, 66, 84],
            socks: 0,
            socks_col: [230, 228, 222],
            gloves: 0,
            gloves_col: [52, 40, 34],
            pattern: [0, 0],
            pattern_col: [[236, 232, 220], [36, 40, 56]],
            accessories: 0,
            acc_col: [40, 36, 36],
            tattoo: 0,
            tattoo_col: [38, 58, 72],
            body_hair: 0,
            bounce: true,
            seed: 1,
        }
    }
}
pub const HAIR: [&str; 12] =
    ["None", "Buzz cut", "Short", "Bob", "Long", "Ponytail", "Twin tails", "Afro", "Mohawk", "Bun", "Spiky", "Long strands"];
pub const TOPS: [&str; 6] = ["None", "T-shirt", "Tank top", "Long sleeve", "Crop top", "Hoodie"];
pub const BOTTOMS: [&str; 6] = ["None", "Shorts", "Pants", "Skirt", "Underwear", "Leggings"];
pub const SHOES: [&str; 3] = ["None", "Sneakers", "Boots"];

#[derive(Clone)]
pub struct Piece {
    pub name: &'static str,
    pub color: [f32; 3],
    pub v: Vec<Vec3>,
    pub n: Vec<Vec3>,
    pub t: Vec<[u32; 3]>,
    pub w: Vec<[(u8, f32); 3]>,
    pub src: Vec<u8>,
    pub double: bool,
    pub base: Vec<Vec3>,
}

impl Piece {
    fn empty(name: &'static str, color: [u8; 3]) -> Piece {
        Piece { name, color: rgbf(color), v: vec![], n: vec![], t: vec![], w: vec![], src: vec![], double: false, base: vec![] }
    }
    pub fn posed(&self, mats: &[Mat4; 17]) -> (Vec<Vec3>, Vec<Vec3>) {
        let n: Vec<Vec3> = self
            .n
            .iter()
            .zip(&self.w)
            .map(|(x, w)| {
                w.iter()
                    .filter(|q| q.1 > 0.0)
                    .fold(Vec3::ZERO, |a, (b, wt)| a + Mat3::from_mat4(mats[*b as usize]) * *x * *wt)
                    .normalize_or_zero()
            })
            .collect();
        let skin = |x: Vec3, w: &[(u8, f32); 3]| {
            w.iter().filter(|q| q.1 > 0.0).fold(Vec3::ZERO, |a, (b, wt)| a + mats[*b as usize].transform_point3(x) * *wt)
        };
        let v = (0..self.v.len())
            .map(|i| match self.base.get(i) {
                Some(under) => skin(*under, &self.w[i]) + n[i] * self.v[i].distance(*under),
                None => skin(self.v[i], &self.w[i]),
            })
            .collect();
        (v, n)
    }
}

fn jy(h: &Human, j: usize) -> f32 {
    h.inv_bind[j].inverse().w_axis.y
}

fn shell(
    name: &'static str,
    color: [u8; 3],
    h: &Human,
    rest: &[Vec3],
    nrm: &[Vec3],
    thick: f32,
    keep: &dyn Fn([usize; 3]) -> bool,
) -> Piece {
    let mut map: HashMap<usize, u32> = HashMap::new();
    let mut p = Piece::empty(name, color);
    for t in &h.t {
        let t3 = t.map(|i| i as usize);
        if !keep(t3) {
            continue;
        }
        let mut idx = [0u32; 3];
        for (k, i) in t3.iter().enumerate() {
            idx[k] = *map.entry(*i).or_insert_with(|| {
                p.v.push(rest[*i] + nrm[*i] * thick);
                p.base.push(rest[*i]);
                p.n.push(nrm[*i]);
                p.w.push(h.w[*i]);
                (p.v.len() - 1) as u32
            });
        }
        p.t.push(idx);
        p.src.push(h.w[t3[0]].iter().fold((0u8, -1.0f32), |a, (b, wt)| if *wt > a.1 { (*b, *wt) } else { a }).0);
    }
    p
}

struct Mb {
    v: Vec<Vec3>,
    n: Vec<Vec3>,
    t: Vec<[u32; 3]>,
}
impl Mb {
    fn new() -> Mb {
        Mb { v: vec![], n: vec![], t: vec![] }
    }
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, na: Vec3, nb: Vec3, nc: Vec3) {
        let i = self.v.len() as u32;
        self.v.extend([a, b, c]);
        self.n.extend([na, nb, nc]);
        self.t.push([i, i + 1, i + 2]);
    }
    fn flat(&mut self, a: Vec3, b: Vec3, c: Vec3) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.tri(a, b, c, n, n, n);
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.flat(a, b, c);
        self.flat(a, c, d);
    }
    fn cuboid(&mut self, lo: Vec3, hi: Vec3) {
        let p = |x: f32, y: f32, z: f32| {
            Vec3::new(if x > 0.0 { hi.x } else { lo.x }, if y > 0.0 { hi.y } else { lo.y }, if z > 0.0 { hi.z } else { lo.z })
        };
        let (a, b, c, d, e, f, g, i) = (
            p(-1., -1., -1.),
            p(1., -1., -1.),
            p(1., 1., -1.),
            p(-1., 1., -1.),
            p(-1., -1., 1.),
            p(1., -1., 1.),
            p(1., 1., 1.),
            p(-1., 1., 1.),
        );
        self.quad(a, d, c, b);
        self.quad(e, f, g, i);
        self.quad(a, e, i, d);
        self.quad(b, c, g, f);
        self.quad(d, i, g, c);
        self.quad(a, b, f, e);
    }
    fn ellipsoid(&mut self, c: Vec3, r: Vec3, keep: &dyn Fn(Vec3) -> bool) {
        for t in unit_sphere() {
            let u = (t[0] + t[1] + t[2]) / 3.0;
            if !keep(u) {
                continue;
            }
            self.tri(c + t[0] * r, c + t[1] * r, c + t[2] * r, t[0], t[1], t[2]);
        }
    }
}

fn head_frame(h: &Human, rest: &[Vec3]) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut any = false;
    let base_y = jy(h, 4) - 0.01 * h.h / 1.7;
    for (i, v) in rest.iter().enumerate() {
        if h.w[i][0].0 == 4 && v.y > base_y {
            lo = lo.min(*v);
            hi = hi.max(*v);
            any = true;
        }
    }
    if !any {
        let y = jy(h, 4);
        return (Vec3::new(0.0, y + 0.1, 0.0), Vec3::new(0.09, 0.11, 0.1));
    }
    ((lo + hi) * 0.5, (hi - lo) * 0.5)
}

fn rigid(name: &'static str, color: [u8; 3], m: Mb, joint: u8, double: bool) -> Piece {
    let n = m.v.len();
    Piece {
        name,
        color: rgbf(color),
        v: m.v,
        n: m.n,
        t: m.t.clone(),
        w: vec![[(joint, 1.0), (0, 0.0), (0, 0.0)]; n],
        src: vec![joint; m.t.len()],
        double,
        base: vec![],
    }
}

/// Hair, eyes and clothes for a figure, in the rest pose (before skinning).
pub fn pieces(p: &Prop, h: &Human, rest: &[Vec3]) -> Vec<Piece> {
    let l = &p.look;
    let mut out = vec![];
    let nrm = normals(rest, &h.t);
    let s = h.h / 1.7;
    let (y0, y1, y11, y12, y13) = (jy(h, 0), jy(h, 1), jy(h, 11), jy(h, 12), jy(h, 13));
    let d = |i: usize| h.w[i].iter().fold((0u8, -1.0f32), |a, (b, wt)| if *wt > a.1 { (*b, *wt) } else { a }).0;
    let all = |t: [usize; 3], set: &[u8]| t.iter().filter(|i| set.contains(&d(**i))).count() >= 2;
    let yy = |t: [usize; 3]| (rest[t[0]].y + rest[t[1]].y + rest[t[2]].y) / 3.0;
    let hip_low = |t: [usize; 3]| all(t, &[0]) && yy(t) < y0 + (y1 - y0) * 0.35;
    let hip_high = |t: [usize; 3]| all(t, &[0]) && yy(t) >= y0 + (y1 - y0) * 0.35;
    let thick = 0.011 * s;
    match l.top {
        1 => out.push(shell("top", l.top_col, h, rest, &nrm, thick, &|t| all(t, &[1, 2, 5, 8]) || hip_high(t))),
        2 => out.push(shell("top", l.top_col, h, rest, &nrm, thick, &|t| all(t, &[1, 2]) || hip_high(t))),
        3 => out.push(shell("top", l.top_col, h, rest, &nrm, thick, &|t| all(t, &[1, 2, 5, 6, 8, 9]) || hip_high(t))),
        4 => out.push(shell("top", l.top_col, h, rest, &nrm, thick, &|t| all(t, &[2]))),
        5 => out.push(shell("top", l.top_col, h, rest, &nrm, thick * 2.0, &|t| all(t, &[1, 2, 5, 6, 8, 9]) || hip_high(t))),
        _ => {}
    }
    match l.bottom {
        1 => out.push(shell("bottom", l.bottom_col, h, rest, &nrm, thick * 1.2, &|t| {
            hip_low(t) || (all(t, &[11, 14]) && yy(t) > y11 - (y11 - y12) * 0.5)
        })),
        2 => out.push(shell("bottom", l.bottom_col, h, rest, &nrm, thick * 1.4, &|t| hip_low(t) || all(t, &[11, 12, 14, 15]))),
        4 => out.push(shell("bottom", l.bottom_col, h, rest, &nrm, thick * 0.8, &|t| {
            hip_low(t) || (all(t, &[11, 14]) && yy(t) > y11 - (y11 - y12) * 0.2)
        })),
        5 => out.push(shell("bottom", l.bottom_col, h, rest, &nrm, thick * 0.7, &|t| hip_low(t) || all(t, &[11, 12, 14, 15]))),
        3 => {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for v in rest.iter() {
                if v.y > y0 - 0.06 * s && v.y < y0 + 0.1 * s {
                    lo = lo.min(*v);
                    hi = hi.max(*v);
                }
            }
            let (c, r) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
            let (top, bot) = (y0 + (y1 - y0) * 0.3, y12 + 0.12 * s);
            let mut m = Mb::new();
            let n = 28;
            for k in 0..n {
                let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
                let pt = |a: f32, y: f32, f: f32| Vec3::new(c.x + a.cos() * r.x * f, y, c.z + a.sin() * r.z * f * 1.05);
                let (t0, t1, b0, b1) = (pt(a0, top, 1.03), pt(a1, top, 1.03), pt(a0, bot, 1.35), pt(a1, bot, 1.35));
                m.quad(t0, b0, b1, t1);
                m.quad(t0, t1, b1, b0);
            }
            out.push(rigid("bottom", l.bottom_col, m, 0, true));
        }
        _ => {}
    }
    match l.shoes {
        1 => out.push(shell("shoes", l.shoes_col, h, rest, &nrm, thick * 2.0, &|t| all(t, &[13, 16]))),
        2 => out.push(shell("shoes", l.shoes_col, h, rest, &nrm, thick * 2.2, &|t| {
            all(t, &[13, 16]) || (all(t, &[12, 15]) && yy(t) < y13 + (y12 - y13) * 0.35)
        })),
        _ => {}
    }
    if l.hair_style > 0 {
        let (c, r) = head_frame(h, rest);
        {
            let mut m = Mb::new();
            let big = r * 1.07;
            let style = l.hair_style;
            let cap_keep = move |u: Vec3| !(u.z > 0.2 && u.y < 0.5) && if style == 1 { u.y > 0.25 } else { u.y > -0.15 };
            if style <= 6 {
                m.ellipsoid(c + Vec3::new(0.0, r.y * 0.04, -r.z * 0.04), big, &cap_keep);
            } else {
                detail::strand_hair(&detail::Face::new(h, rest), style, &mut m);
            }
            if (2..=6).contains(&style) {
                m.cuboid(
                    Vec3::new(c.x - r.x * 0.92, c.y + r.y * 0.5, c.z + r.z * 0.7),
                    Vec3::new(c.x + r.x * 0.92, c.y + r.y * 0.88, c.z + r.z * 1.08),
                );
            }
            match style {
                3 => {
                    m.cuboid(
                        Vec3::new(c.x - r.x * 1.08, c.y - r.y * 0.85, c.z - r.z * 1.1),
                        Vec3::new(c.x + r.x * 1.08, c.y + r.y * 0.2, c.z - r.z * 0.25),
                    );
                    for sx in [-1.0f32, 1.0] {
                        let (a, b) = (c.x + sx * r.x * 1.12, c.x + sx * r.x * 0.82);
                        m.cuboid(
                            Vec3::new(a.min(b), c.y - r.y * 0.85, c.z - r.z * 1.1),
                            Vec3::new(a.max(b), c.y + r.y * 0.1, c.z + r.z * 0.35),
                        );
                    }
                }
                4 => {
                    m.cuboid(
                        Vec3::new(c.x - r.x * 1.1, c.y - r.y * 3.3, c.z - r.z * 1.15),
                        Vec3::new(c.x + r.x * 1.1, c.y + r.y * 0.2, c.z - r.z * 0.3),
                    );
                    for sx in [-1.0f32, 1.0] {
                        let (a, b) = (c.x + sx * r.x * 1.14, c.x + sx * r.x * 0.84);
                        m.cuboid(
                            Vec3::new(a.min(b), c.y - r.y * 2.3, c.z - r.z * 1.0),
                            Vec3::new(a.max(b), c.y + r.y * 0.1, c.z + r.z * 0.3),
                        );
                    }
                }
                5 => {
                    for k in 0..6 {
                        let f = k as f32;
                        m.ellipsoid(
                            Vec3::new(c.x, c.y + r.y * 0.35 - f * r.y * 0.42, c.z - r.z * (1.15 + f * 0.1)),
                            Vec3::new(r.x * (0.32 - f * 0.02), r.y * 0.3, r.z * 0.3),
                            &|_| true,
                        );
                    }
                }
                6 => {
                    for sx in [-1.0f32, 1.0] {
                        for k in 0..6 {
                            let f = k as f32;
                            m.ellipsoid(
                                Vec3::new(c.x + sx * r.x * (1.15 + f * 0.04), c.y + r.y * 0.1 - f * r.y * 0.45, c.z - r.z * 0.1),
                                Vec3::new(r.x * (0.3 - f * 0.02), r.y * 0.28, r.z * 0.28),
                                &|_| true,
                            );
                        }
                    }
                }
                _ => {}
            }
            out.push(rigid("hair", l.hair, m, 4, true));
        }
    }
    let face = detail::Face::new(h, rest);
    if l.eyes_on {
        detail::eyes(l, p.color, &face, &mut out);
    }
    if l.mouth_on {
        detail::mouth(l, p.color, &face, &mut out);
    }
    detail::makeup(l, p.color, &face, &mut out);
    detail::layers(l, h, rest, &nrm, &mut out);
    detail::tattoo(l, h, rest, &nrm, &mut out);
    detail::body_hair(l, h, rest, &nrm, &mut out);
    detail::accessories(l, h, rest, &face, &mut out);
    for (slot, joint) in [detail::HAND_L, detail::HAND_R].into_iter().enumerate() {
        if l.hands[slot] > 0 {
            let glove = (l.gloves > 0).then_some(l.gloves_col);
            out.extend(detail::finger_hand(h, joint, l.hands[slot], p.color, l.nails.then_some(l.nail_col), glove));
        }
    }
    let mut done = vec![];
    for piece in out {
        match piece.name {
            "top" => done.extend(detail::patterned(piece, l.pattern[0], l.pattern_col[0], s)),
            "bottom" => done.extend(detail::patterned(piece, l.pattern[1], l.pattern_col[1], s)),
            _ => done.push(piece),
        }
    }
    done.retain(|p| !p.t.is_empty());
    done
}

pub fn randomize(l: &mut Look, seed: u64) {
    let mut s = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut r = |n: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s % n) as u8
    };
    let hairs = [[40, 28, 22], [92, 60, 38], [190, 150, 90], [24, 22, 26], [170, 60, 50], [210, 200, 210], [60, 80, 150]];
    let tint = |r: &mut dyn FnMut(u64) -> u8| [60 + r(170), 60 + r(170), 60 + r(170)];
    l.hair_style = 1 + r(11);
    l.hair = hairs[r(7) as usize];
    l.eyes_on = true;
    l.eyes = [40 + r(100), 80 + r(110), 90 + r(150)];
    l.top = 1 + r(5);
    l.top_col = tint(&mut r);
    l.bottom = 1 + r(5);
    l.bottom_col = tint(&mut r);
    l.shoes = 1 + r(2);
    l.shoes_col = [30 + r(60), 30 + r(50), 30 + r(50)];
    l.mouth_on = true;
    l.expression = r(2);
    l.pattern = [if r(4) == 0 { 1 + r(4) } else { 0 }, 0];
    l.outer = if r(4) == 0 { 1 + r(3) } else { 0 };
    l.accessories = if r(2) == 0 { 1 << r(10) } else { 0 };
    l.freckles = r(6) == 0;
}

pub fn ui(ui: &mut egui::Ui, p: &mut Prop, todo: &mut Vec<&'static str>) {
    fn pick(ui: &mut egui::Ui, id: &str, label: &str, names: &[&str], v: &mut u8, col: Option<&mut [u8; 3]>) {
        ui.horizontal(|ui| {
            ui.add_sized([62.0, 20.0], egui::Label::new(egui::RichText::new(label).color(theme::BONE2)));
            egui::ComboBox::from_id_salt(id).width(110.0).selected_text(names[*v as usize % names.len()]).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(v, i as u8, *n);
                }
            });
            if let Some(c) = col {
                ui.color_edit_button_srgb(c);
            }
        });
    }
    theme::section(ui, "Skin");
    ui.horizontal(|ui| {
        ui.add_sized([62.0, 20.0], egui::Label::new(egui::RichText::new("Skin tone").color(theme::BONE2)));
        ui.color_edit_button_srgb(&mut p.color);
        for (n, c) in [("Fair", [240u8, 212, 190]), ("Tan", [214, 168, 130]), ("Brown", [160, 110, 80]), ("Deep", [98, 64, 48])] {
            if crate::theme::small(ui, n).clicked() {
                p.color = c;
            }
        }
    });
    theme::section(ui, "Hair and eyes");
    let l = &mut p.look;
    let mut hc = l.hair;
    pick(ui, "look_hair", "Hair", &HAIR, &mut l.hair_style, Some(&mut hc));
    l.hair = hc;
    ui.horizontal(|ui| {
        ui.add_sized([62.0, 20.0], egui::Label::new(egui::RichText::new("Eyes").color(theme::BONE2)));
        crate::forge_ui::toggle(ui, &mut l.eyes_on, "draw eyes", "Adds eyeballs: leave off if the body already has eyes");
        ui.color_edit_button_srgb(&mut l.eyes);
    });
    theme::section(ui, "Clothes");
    let (mut a, mut b, mut c) = (l.top_col, l.bottom_col, l.shoes_col);
    pick(ui, "look_top", "Top", &TOPS, &mut l.top, Some(&mut a));
    pick(ui, "look_bot", "Bottom", &BOTTOMS, &mut l.bottom, Some(&mut b));
    pick(ui, "look_shoes", "Shoes", &SHOES, &mut l.shoes, Some(&mut c));
    l.top_col = a;
    l.bottom_col = b;
    l.shoes_col = c;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Random look").clicked() {
            todo.push("look_random");
        }
        if ui.button("Clear look").clicked() {
            p.look = Look::default();
        }
    });
    detail::controls(ui, p);
    theme::section(ui, "Character");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Save character…").on_hover_text("The figure, body and look as a .kchar file").clicked() {
            todo.push("char_save");
        }
        if ui.button("Load character…").clicked() {
            todo.push("char_load");
        }
    });
    ui.horizontal_wrapped(|ui| {
        if theme::primary_button(
            ui,
            "",
            "Export GLB…",
            "A skinned glTF with the skeleton, body, clothes and hair: use it in Model, Animate or an engine",
        )
        .clicked()
        {
            todo.push("char_glb");
        }
        if ui.button("Export VRM…").on_hover_text("VRM 1.0 humanoid (T-pose)").clicked() {
            todo.push("char_vrm");
        }
    });
    ui.label(egui::RichText::new("Exports use a T-pose.").small().color(theme::BONE3));
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/pose/look/tests.rs"]
mod tests;
