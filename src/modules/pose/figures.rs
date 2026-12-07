use super::*;
use anyhow::Context as _;

pub(super) const FIGS: [&str; 5] = ["Wooden mannequin", "Woman", "Man", "Stylised woman (rigged)", "Stylised man (rigged)"];

pub(super) const SKIN: [u8; 3] = [226, 190, 165];

pub(super) const KHM: [&[u8]; 2] =
    [include_bytes!("../../../assets/humans/female_realistic.khm"), include_bytes!("../../../assets/humans/male_realistic.khm")];

pub(super) const RIGS: [&[u8]; 2] =
    [include_bytes!("../../../assets/humans/stylized_female.rig"), include_bytes!("../../../assets/humans/stylized_male.rig")];

pub(super) fn load_rig(z: &[u8]) -> Option<Human> {
    use std::io::Read;
    let mut b = vec![];
    flate2::read::ZlibDecoder::new(z).read_to_end(&mut b).ok()?;
    build_human(&serde_json::from_slice::<Rig>(&b).ok()?)
}

pub(super) struct Human {
    pub(super) shapes: Vec<Shape>,
    pub(super) cols: Option<Vec<[u8; 3]>>,
    pub(super) v: Vec<Vec3>,
    pub(super) n: Vec<Vec3>,
    pub(super) t: Vec<[u32; 3]>,
    pub(super) w: Vec<[(u8, f32); 3]>,
    pub(super) dom: Vec<u8>,
    pub(super) h: f32,
    pub(super) off: [Vec3; 17],
    pub(super) inv_bind: [Mat4; 17],
    pub(super) ends: [Vec3; 17],
    pub(super) bulges: Vec<(u8, Vec3, f32)>,
}

pub(super) fn human(f: u8) -> Option<&'static Human> {
    static H: [OnceLock<Option<Human>>; 4] = [const { OnceLock::new() }; 4];
    let i = (f as usize).checked_sub(1).filter(|i| *i < 4)?;
    H[i].get_or_init(|| if i < 2 { load_human(KHM[i]) } else { load_rig(RIGS[i - 2]) }).as_ref()
}

static RIG_SOURCES: std::sync::Mutex<Option<HashMap<u64, Rig>>> = std::sync::Mutex::new(None);
static REFIT: std::sync::Mutex<Option<(u64, Rig)>> = std::sync::Mutex::new(None);

pub(super) fn take_refit() -> Option<(u64, Rig)> {
    REFIT.lock().ok()?.take()
}

pub(super) fn marker_ui(ui: &mut egui::Ui, key: u64) {
    let Some(source) = RIG_SOURCES.lock().ok().and_then(|g| g.as_ref()?.get(&key).cloned()) else { return };
    if source.p.len() != 17 {
        return;
    }
    egui::CollapsingHeader::new("Joint markers").id_salt("pose_markers").show(ui, |ui| {
        let slot = egui::Id::unique(("pose_marker_edit", key));
        let mut at = ui.data_mut(|d| d.get_temp::<Vec<[f32; 3]>>(slot)).unwrap_or_else(|| source.p.clone());
        let when = slot.with("changed");
        let mut edited = false;
        for (name, joints) in MARKERS {
            let first = joints[0];
            ui.horizontal(|ui| {
                ui.add_sized([70.0, 20.0], egui::Label::new(egui::RichText::new(name).color(theme::BONE2)));
                let mut moved = at[first];
                let mut changed = false;
                for (axis, prefix) in ["out ", "up ", "front "].into_iter().enumerate() {
                    if axis == 0 && joints.len() == 1 {
                        continue;
                    }
                    changed |= ui.add(theme::drag_value(&mut moved[axis]).speed(0.005).prefix(prefix)).changed();
                }
                if changed {
                    edited = true;
                    at[first] = moved;
                    if let Some(mirror) = joints.get(1) {
                        at[*mirror] = [-moved[0], moved[1], moved[2]];
                    }
                }
            });
        }
        let now = ui.input(|i| i.time);
        if edited {
            ui.data_mut(|d| d.insert_temp(when, now));
        }
        let pending = ui.data(|d| d.get_temp::<f64>(when));
        if pending.is_some() {
            ui.label(egui::RichText::new("The skeleton follows the markers…").small().color(theme::BONE3));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        if pending.is_some_and(|t| now - t >= 0.4 && !ui.ctx().dragged_id().is_some()) {
            ui.data_mut(|d| d.remove::<f64>(when));
            let wanted = Rig { p: at.clone(), ..source.clone() };
            if let Some(made) = refit(&wanted)
                && let Ok(mut held) = REFIT.lock()
            {
                *held = Some((key, made));
            }
        }
        ui.data_mut(|d| d.insert_temp(slot, at));
    });
}

pub(super) static CUSTOM: std::sync::Mutex<Option<HashMap<u64, &'static Human>>> = std::sync::Mutex::new(None);

pub(super) fn body_of(p: &Prop) -> Option<&'static Human> {
    if p.figure == 9 { CUSTOM.lock().ok()?.as_ref()?.get(&p.custom).copied() } else { human(p.figure) }
}

pub(super) fn rig_key(r: &Rig) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    r.v.len().hash(&mut s);
    r.t.len().hash(&mut s);
    for q in r.v.iter().step_by((r.v.len() / 512).max(1)) {
        for f in q {
            f.to_bits().hash(&mut s);
        }
    }
    for (name, moves) in &r.shapes {
        name.hash(&mut s);
        moves.len().hash(&mut s);
    }
    s.finish().max(1)
}

pub(super) fn register(r: &Rig) -> Option<u64> {
    let key = rig_key(r);
    if CUSTOM.lock().ok()?.as_ref().is_some_and(|c| c.contains_key(&key)) {
        return Some(key);
    }
    let hm = build_human(r)?;
    let leaked: &'static Human = Box::leak(Box::new(hm));
    CUSTOM.lock().ok()?.get_or_insert_with(HashMap::new).insert(key, leaked);
    RIG_SOURCES.lock().ok()?.get_or_insert_with(HashMap::new).insert(key, r.clone());
    Some(key)
}

pub(super) fn weld(m: &Mesh) -> (Vec<Vec3>, Vec<[u32; 3]>, Vec<[u8; 3]>) {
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

pub(super) fn bone_words(name: &str) -> Vec<String> {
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

pub(super) static VRM_ROLES: std::sync::LazyLock<std::sync::Mutex<HashMap<String, (u8, i8)>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

pub(super) fn bone_role(name: &str) -> Option<(u8, i8)> {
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

pub(super) fn rig_from_scene(sc: &crate::tabs::build::model::BuildScene, shared: &crate::tabs::Shared, name: &str) -> Option<Rig> {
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
        shapes: vec![],
    })
}

pub(super) fn normals(v: &[Vec3], t: &[[u32; 3]]) -> Vec<Vec3> {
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

pub(super) fn load_human(z: &[u8]) -> Option<Human> {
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

pub(super) fn nz(v: Vec3, fb: Vec3) -> Vec3 {
    let n = v.normalize_or_zero();
    if n == Vec3::ZERO { fb } else { n }
}

pub(super) type Shape = (String, Vec<(u32, [f32; 3])>);

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Rig {
    pub name: String,
    pub(super) v: Vec<[f32; 3]>,
    pub(super) t: Vec<[u32; 3]>,
    pub(super) cols: Vec<[u8; 3]>,
    pub(super) w: Vec<[(u8, f32); 3]>,
    pub(super) p: Vec<[f32; 3]>,
    pub(super) ends: Vec<[f32; 3]>,
    pub(super) rigged: bool,
    pub(super) shapes: Vec<Shape>,
}

pub(super) fn normalize(v: &mut [Vec3], pts: &mut [Vec3]) -> Option<f32> {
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

pub(super) fn weigh(v: &[Vec3], t: &[[u32; 3]], p: &[Vec3; 17], ends: &[Vec3; 17], h: f32) -> Vec<[(u8, f32); 3]> {
    let sh = p[5];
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
        for f in t {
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
    w
}

pub(super) const MARKERS: [(&str, &[usize]); 8] = [
    ("Hips", &[0]),
    ("Chest", &[2]),
    ("Neck", &[3]),
    ("Shoulders", &[5, 8]),
    ("Elbows", &[6, 9]),
    ("Wrists", &[7, 10]),
    ("Knees", &[12, 15]),
    ("Ankles", &[13, 16]),
];

pub(super) fn refit(rig: &Rig) -> Option<Rig> {
    if rig.p.len() != 17 || rig.ends.len() != 17 {
        return None;
    }
    let v: Vec<Vec3> = rig.v.iter().map(|q| Vec3::from(*q)).collect();
    let h = v.iter().fold(0.0f32, |m, q| m.max(q.y));
    let mut p: [Vec3; 17] = std::array::from_fn(|j| Vec3::from(rig.p[j]));
    let mut ends: [Vec3; 17] = std::array::from_fn(|j| Vec3::from(rig.ends[j]));
    p[1] = p[0].lerp(p[2], 0.35);
    p[4] = p[3] + Vec3::Y * (h - p[3].y) * 0.28;
    for (upper, lower) in [(0, 1), (1, 2), (2, 3), (3, 4), (5, 6), (6, 7), (8, 9), (9, 10), (11, 12), (12, 13), (14, 15), (15, 16)] {
        if upper == 0 {
            continue;
        }
        ends[upper] = p[lower];
    }
    for (hand, fore) in [(7, 6), (10, 9)] {
        ends[hand] = p[hand] + (p[hand] - p[fore]) * 0.45;
    }
    let w = weigh(&v, &rig.t, &p, &ends, h);
    Some(Rig {
        p: p.iter().map(|q| q.to_array()).collect(),
        ends: ends.iter().map(|q| q.to_array()).collect(),
        w,
        rigged: false,
        ..rig.clone()
    })
}

pub(super) fn fit_rig(mut v: Vec<Vec3>, t: Vec<[u32; 3]>, cols: Vec<[u8; 3]>, name: String) -> Option<Rig> {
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
    let w = weigh(&v, &t, &p, &ends, h);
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
        shapes: vec![],
    })
}

pub(super) fn build_human(r: &Rig) -> Option<Human> {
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
    let shapes = r.shapes.iter().filter(|s| s.1.iter().all(|(i, _)| (*i as usize) < v.len())).cloned().collect();
    Some(Human { v, n, t, w, dom, h, off, inv_bind, ends, bulges, cols, shapes })
}

pub(super) fn fk_h(off: &[Vec3; 17], base: Mat4, q: impl Fn(usize) -> Quat, s: &[Vec3; 17]) -> [Mat4; 17] {
    let mut w = [Mat4::IDENTITY; 17];
    for j in 0..17 {
        let (par, ps) = if J[j].0 < 0 { (base, Vec3::ONE) } else { (w[J[j].0 as usize], s[J[j].0 as usize]) };
        w[j] = par * Mat4::from_translation(off[j] * ps) * Mat4::from_quat(q(j));
    }
    w
}

pub(super) fn human_mats(p: &Prop, h: &Human) -> ([Mat4; 17], [Mat4; 17]) {
    let s: [Vec3; 17] = std::array::from_fn(|j| kfac(p, j));
    let wp = fk_h(&h.off, base_mat(p), |j| jq(p, j), &s);
    (wp, std::array::from_fn(|j| wp[j] * Mat4::from_scale(s[j]) * h.inv_bind[j]))
}

pub(super) fn bulged(p: &Prop, h: &Human) -> Vec<Vec3> {
    let y = &p.body;
    let amt =
        [y.bust.clamp(0.0, 3.0) * 0.045, (y.glutes.clamp(0.0, 3.0) - 1.0) * 0.045, y.groin.clamp(0.0, 3.0) * 0.02].map(|a| a * h.h / 1.7);
    let mut out =
        h.v.iter()
            .enumerate()
            .map(|(i, x)| {
                let mut x = *x;
                for (k, c, r) in &h.bulges {
                    let a = amt[*k as usize];
                    let d = x - *c;
                    if *k == 0 && p.look.bounce && p.sway != [0.0; 3] && y.bust > 0.0 {
                        x += Vec3::from_array(p.sway) * (-d.length_squared() / (r * r)).exp() * 0.2 * y.bust.min(2.0);
                    }
                    if a == 0.0 {
                        continue;
                    }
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
            .collect::<Vec<Vec3>>();
    for (name, moves) in &h.shapes {
        let weight = p.morphs.iter().find(|m| m.0 == *name).map_or(0.0, |m| m.1);
        if weight != 0.0 {
            for (i, d) in moves {
                out[*i as usize] += Vec3::from_array(*d) * weight;
            }
        }
    }
    look::detail::morph_face(&p.look, h, &mut out);
    out
}

pub(super) fn skin(p: &Prop, h: &Human) -> (Vec<Vec3>, Vec<Vec3>) {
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

pub(super) fn figure_needs_blender(p: &std::path::Path) -> bool {
    match p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("blend") => true,
        Some(ext @ ("fbx" | "dae")) => !crate::import::convert::engine_reads(ext),
        _ => false,
    }
}

pub(super) fn import_figure(p: &std::path::Path) -> anyhow::Result<(Rig, u64)> {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut tmp = None;
    let name = p.file_stem().map_or_else(|| "Figure".into(), |s| s.to_string_lossy().to_string());
    let src = if crate::import::convert::engine_reads(&ext) {
        let out = crate::import::convert::to_glb(p)?;
        tmp = Some(out.clone());
        out
    } else if matches!(ext.as_str(), "fbx" | "blend" | "dae") {
        let out = std::env::temp_dir().join(format!("kiln_figure_{}.glb", std::process::id()));
        let program = crate::platform::blender::find().ok_or(crate::platform::blender::MISSING).map_err(anyhow::Error::msg)?;
        let script = crate::platform::blender::script("kiln_figure.py").context("Kiln's Blender script is missing. Install Kiln again")?;
        let mut cmd = crate::quiet_command::quiet_command(program);
        cmd.args(["-b", "--factory-startup", "--disable-autoexec", "--python-exit-code", "1", "--python"]);
        cmd.arg(script).arg("--").arg(p).arg(&out);
        let ran = cmd.output().map_err(|e| anyhow::anyhow!("Blender did not start: {e}"))?;
        if !out.exists() {
            return Err(anyhow::anyhow!("Blender couldn't convert {}: {}", p.display(), crate::platform::blender::why(&ran)));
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
        let r = crate::tabs::build::import::import_file(&mut sc, &mut sh, &src);
        if let Some(t) = &tmp {
            let _ = std::fs::remove_file(t);
        }
        r?;
        match rig_from_scene(&sc, &sh, &name) {
            Some(r) => r,
            None => {
                let m = rooms::mesh_from_scene(&sc, &sh, None, &name);
                let (v, t, c) = weld(&m);
                fit_rig(v, t, c, name.clone()).ok_or(NO_FIT).map_err(anyhow::Error::msg)?
            }
        }
    } else {
        let m = rooms::mesh_from_file(&src)?;
        let (v, t, c) = weld(&m);
        fit_rig(v, t, c, name.clone()).ok_or(NO_FIT).map_err(anyhow::Error::msg)?
    };
    let mut rig = rig;
    if matches!(ext.as_str(), "vrm" | "glb")
        && let Ok(bytes) = std::fs::read(p)
    {
        let points: Vec<[f32; 3]> = rig.v.clone();
        rig.shapes = crate::import::vrm::fit_shapes(&crate::import::vrm::shapes(&bytes), &points);
    }
    let key = register(&rig).ok_or(NO_FIT).map_err(anyhow::Error::msg)?;
    Ok((rig, key))
}

pub(super) const NO_FIT: &str =
    "Couldn't find the arms and legs: a model without a skeleton should stand upright in a T- or A-pose, arms away from the body";
