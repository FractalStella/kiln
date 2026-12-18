use super::model::Brush;
use super::settings::{DIR, Dyn, FADE, PRESS, PS, RAND, ROT, TILT, WHEEL};
use super::tips::Mask;
use crate::gfx::brush::settings::key;

enum D {
    Obj(&'static str, Vec<(&'static str, D)>),
    List(Vec<D>),
    UntF(&'static str, f64),
    Doub(f64),
    Long(i32),
    Bool(bool),
    Text(String),
    Enum(&'static str, &'static str),
}

fn key(o: &mut Vec<u8>, k: &str) {
    if k.len() == 4 {
        o.extend_from_slice(&0u32.to_be_bytes());
    } else {
        o.extend_from_slice(&(k.len() as u32).to_be_bytes());
    }
    o.extend_from_slice(k.as_bytes());
}
fn ustr(o: &mut Vec<u8>, t: &str) {
    let u: Vec<u16> = t.encode_utf16().chain(std::iter::once(0)).collect();
    o.extend_from_slice(&(u.len() as u32).to_be_bytes());
    for c in u {
        o.extend_from_slice(&c.to_be_bytes());
    }
}
fn obj_body(o: &mut Vec<u8>, class: &str, items: &[(&'static str, D)]) {
    ustr(o, "");
    key(o, class);
    o.extend_from_slice(&(items.len() as u32).to_be_bytes());
    for (k, v) in items {
        key(o, k);
        val(o, v);
    }
}
fn val(o: &mut Vec<u8>, v: &D) {
    match v {
        D::Obj(c, items) => {
            o.extend_from_slice(b"Objc");
            obj_body(o, c, items);
        }
        D::List(l) => {
            o.extend_from_slice(b"VlLs");
            o.extend_from_slice(&(l.len() as u32).to_be_bytes());
            for i in l {
                val(o, i);
            }
        }
        D::UntF(u, f) => {
            o.extend_from_slice(b"UntF");
            o.extend_from_slice(u.as_bytes());
            o.extend_from_slice(&f.to_be_bytes());
        }
        D::Doub(f) => {
            o.extend_from_slice(b"doub");
            o.extend_from_slice(&f.to_be_bytes());
        }
        D::Long(l) => {
            o.extend_from_slice(b"long");
            o.extend_from_slice(&l.to_be_bytes());
        }
        D::Bool(b) => {
            o.extend_from_slice(b"bool");
            o.push(*b as u8);
        }
        D::Text(t) => {
            o.extend_from_slice(b"TEXT");
            ustr(o, t);
        }
        D::Enum(t, e) => {
            o.extend_from_slice(b"enum");
            key(o, t);
            key(o, e);
        }
    }
}

fn pct(v: f32) -> D {
    D::UntF("#Prc", v as f64)
}
fn brvr(d: Dyn, steps: f32) -> D {
    let c = [(FADE, 1), (PRESS, 2), (TILT, 3), (WHEEL, 4), (DIR, 6), (ROT, 8)].iter().find(|(b, _)| d.src & b != 0).map_or(0, |x| x.1);
    D::Obj(
        "brVr",
        vec![
            ("bVTy", D::Long(c)),
            ("fStp", D::Long(steps.max(1.0) as i32)),
            ("jitter", pct(if d.src & RAND != 0 { d.jitter * 100.0 } else { 0.0 })),
            ("Mnm ", pct(d.min * 100.0)),
        ],
    )
}
const BLEND: [&str; 19] = [
    "Nrml",
    "Drkn",
    "Mltp",
    "CBrn",
    "linearBurn",
    "Lghn",
    "Scrn",
    "CDdg",
    "linearDodge",
    "Ovrl",
    "SftL",
    "HrdL",
    "Dfrn",
    "H   ",
    "Strt",
    "Clr ",
    "Lmns",
    "Bhnd",
    "Clar",
];
const TEX_BLEND: [&str; 11] = ["Mltp", "Sbtr", "Drkn", "Ovrl", "CDdg", "CBrn", "linearBurn", "hardMix", "linearHeight", "Hght", "Mltp"];
const DUAL_BLEND: [&str; 8] = ["Mltp", "Drkn", "Ovrl", "CDdg", "CBrn", "linearBurn", "hardMix", "linearHeight"];

fn tip(diameter: f32, b: &Brush, uuid: &str, name: &str, dual: bool) -> D {
    let (ang, rnd, sp) = if dual {
        (0.0, 100.0, b.num(PS, key::DUAL_SPACING))
    } else {
        (b.num(PS, key::ANGLE), b.num(PS, key::ROUNDNESS), b.num(PS, key::SPACING))
    };
    if !dual && b.pick(PS, key::TIP_KIND) == 1 {
        return D::Obj(
            "computedBrush",
            vec![
                ("Dmtr", D::UntF("#Pxl", diameter as f64)),
                ("Hrdn", pct(b.num(PS, key::HARDNESS))),
                ("Angl", D::UntF("#Ang", ang as f64)),
                ("Rndn", pct(rnd)),
                ("Spcn", pct(sp)),
                ("Intr", D::Bool(true)),
                ("flipX", D::Bool(b.on(PS, key::FLIP_X))),
                ("flipY", D::Bool(b.on(PS, key::FLIP_Y))),
            ],
        );
    }
    D::Obj(
        "sampledBrush",
        vec![
            ("Dmtr", D::UntF("#Pxl", diameter as f64)),
            ("Angl", D::UntF("#Ang", ang as f64)),
            ("Rndn", pct(rnd)),
            ("Nm  ", D::Text(name.into())),
            ("Spcn", pct(sp)),
            ("Intr", D::Bool(true)),
            ("flipX", D::Bool(!dual && b.on(PS, key::FLIP_X))),
            ("flipY", D::Bool(!dual && b.on(PS, key::FLIP_Y))),
            ("sampledData", D::Text(uuid.into())),
        ],
    )
}

fn preset(b: &Brush, tip_id: &str, dual_id: &str, pat_id: &str) -> D {
    let n = |id: crate::gfx::brush::settings::Key| b.num(PS, id);
    let on = |id: crate::gfx::brush::settings::Key| b.on(PS, id);
    let dy = |id: crate::gfx::brush::settings::Key| b.dynm(PS, id);
    let steps = n(key::FADE_STEPS);
    let mut v: Vec<(&'static str, D)> = vec![("Nm  ", D::Text(b.name.clone())), ("Brsh", tip(n(key::SIZE), b, tip_id, &b.name, false))];
    let (sz, an, ro) = (dy(key::SIZE_DYN), dy(key::ANGLE_DYN), dy(key::ROUNDNESS_DYN));
    let tipdyn = sz.src != 0 || an.src != 0 || ro.src != 0 || on(key::FLIP_X_JIT) || on(key::FLIP_Y_JIT);
    v.push(("useTipDynamics", D::Bool(tipdyn)));
    if tipdyn {
        v.extend([
            ("flipX", D::Bool(on(key::FLIP_X_JIT))),
            ("flipY", D::Bool(on(key::FLIP_Y_JIT))),
            ("brushProjection", D::Bool(on(key::PROJECTION))),
            ("minimumDiameter", pct(sz.min * 100.0)),
            ("minimumRoundness", pct(ro.min * 100.0)),
            ("tiltScale", pct(if n(key::TILT_SCALE) > 0.0 { n(key::TILT_SCALE) } else { 200.0 })),
            ("szVr", brvr(Dyn { min: 0.0, ..sz }, steps)),
            ("angleDynamics", brvr(an, steps)),
            ("roundnessDynamics", brvr(Dyn { min: 0.0, ..ro }, steps)),
        ]);
    }
    let (sc, cnt) = (dy(key::SCATTER_DYN), n(key::COUNT));
    let scat = n(key::SCATTER) > 0.0 || cnt > 1.0 || n(key::COUNT_JITTER) > 0.0;
    v.push(("useScatter", D::Bool(scat)));
    if scat {
        v.extend([
            ("Spcn", pct(100.0)),
            ("Cnt ", D::Doub(cnt as f64)),
            ("bothAxes", D::Bool(on(key::SCATTER_BOTH))),
            (
                "countDynamics",
                brvr(
                    Dyn { src: if n(key::COUNT_JITTER) > 0.0 { RAND } else { 0 }, jitter: n(key::COUNT_JITTER) / 100.0, ..Dyn::default() },
                    steps,
                ),
            ),
            ("scatterDynamics", brvr(Dyn { jitter: n(key::SCATTER) / 100.0, src: sc.src | RAND, ..sc }, steps)),
        ]);
    }
    let mut dual = vec![("useDualBrush", D::Bool(on(key::DUAL_ON)))];
    if on(key::DUAL_ON) {
        dual.extend([
            ("Flip", D::Bool(on(key::DUAL_FLIP))),
            ("Brsh", tip(n(key::DUAL_SIZE), b, dual_id, "Dual", true)),
            ("BlnM", D::Enum("BlnM", DUAL_BLEND[b.pick(PS, key::DUAL_BLEND).min(7)])),
            ("useScatter", D::Bool(n(key::DUAL_SCATTER) > 0.0)),
            ("Spcn", pct(100.0)),
            ("Cnt ", D::Doub(n(key::DUAL_COUNT) as f64)),
            ("bothAxes", D::Bool(on(key::DUAL_BOTH))),
            ("countDynamics", brvr(Dyn::default(), steps)),
            ("scatterDynamics", brvr(Dyn { src: RAND, jitter: n(key::DUAL_SCATTER) / 100.0, ..Dyn::default() }, steps)),
        ]);
    }
    v.push(("dualBrush", D::Obj("dualBrush", dual)));
    v.push(("brushGroup", D::Obj("brushGroup", vec![("useBrushGroup", D::Bool(false))])));
    v.push(("useTexture", D::Bool(on(key::GRAIN_ON))));
    if on(key::GRAIN_ON) {
        let gd = dy(key::GRAIN_DEPTH_DYN);
        v.extend([
            ("TxtC", D::Bool(on(key::GRAIN_MOVING))),
            ("interpretation", D::Bool(true)),
            ("textureBlendMode", D::Enum("BlnM", TEX_BLEND[b.pick(PS, key::GRAIN_BLEND).min(10)])),
            ("textureDepth", pct(n(key::GRAIN_DEPTH))),
            ("minimumDepth", pct(gd.min * 100.0)),
            ("textureDepthDynamics", brvr(Dyn { min: 0.0, ..gd }, steps)),
            ("Txtr", D::Obj("Ptrn", vec![("Nm  ", D::Text(format!("{} grain", b.name))), ("Idnt", D::Text(pat_id.into()))])),
            ("textureScale", pct(n(key::GRAIN_SCALE))),
            ("InvT", D::Bool(on(key::GRAIN_INVERT))),
            ("protectTexture", D::Bool(on(key::PROTECT_TEX))),
            ("textureBrightness", D::Long(n(key::GRAIN_BRIGHTNESS) as i32)),
            ("textureContrast", D::Long(n(key::GRAIN_CONTRAST) as i32)),
        ]);
    }
    let (op, fl, wt, mx) = (dy(key::OPACITY_DYN), dy(key::FLOW_DYN), dy(key::PS_WET_DYN), dy(key::PS_MIX_DYN));
    let transfer = op.src != 0 || fl.src != 0 || wt.src != 0 || mx.src != 0;
    v.push(("usePaintDynamics", D::Bool(transfer)));
    if transfer {
        v.extend([("prVr", brvr(fl, steps)), ("opVr", brvr(op, steps)), ("wtVr", brvr(wt, steps)), ("mxVr", brvr(mx, steps))]);
    }
    let fg = dy(key::FGBG_DYN);
    let color = fg.src != 0 || n(key::HUE_JIT) > 0.0 || n(key::SAT_JIT) > 0.0 || n(key::BRI_JIT) > 0.0 || n(key::PURITY) != 0.0;
    v.push(("useColorDynamics", D::Bool(color)));
    if color {
        v.extend([
            ("clVr", brvr(fg, steps)),
            ("H   ", pct(n(key::HUE_JIT))),
            ("Strt", pct(n(key::SAT_JIT))),
            ("Brgh", pct(n(key::BRI_JIT))),
            ("purity", pct(n(key::PURITY))),
            ("colorDynamicsPerTip", D::Bool(on(key::COLOR_PER_TIP))),
        ]);
    }
    v.extend([
        ("Wtdg", D::Bool(on(key::PS_WET_EDGES))),
        ("Nose", D::Bool(on(key::NOISE))),
        ("Rpt ", D::Bool(on(key::BUILD_UP))),
        ("useBrushSize", D::Bool(true)),
    ]);
    let pose = on(key::POSE_TILT_ON) || on(key::POSE_ROT_ON) || on(key::POSE_PRESS_ON);
    v.push(("useBrushPose", D::Bool(pose)));
    if pose {
        v.extend([
            ("overridePoseAngle", D::Bool(on(key::POSE_ROT_ON))),
            ("overridePoseTiltX", D::Bool(on(key::POSE_TILT_ON))),
            ("overridePoseTiltY", D::Bool(on(key::POSE_TILT_ON))),
            ("overridePosePressure", D::Bool(on(key::POSE_PRESS_ON))),
            ("brushPosePressure", pct(n(key::POSE_PRESS))),
            ("brushPoseTiltX", D::Long(n(key::POSE_TILT_X) as i32)),
            ("brushPoseTiltY", D::Long(n(key::POSE_TILT_Y) as i32)),
            ("brushPoseAngle", D::Long(n(key::POSE_ROT) as i32)),
        ]);
    }
    let smooth = n(key::STABILIZE);
    v.push((
        "toolOptions",
        D::Obj(
            if on(key::MIX_ON) { "MixB" } else { "PbTl" },
            vec![
                ("brushPreset", D::Bool(true)),
                ("flow", D::Long(n(key::FLOW) as i32)),
                ("Smoo", D::Long(smooth as i32)),
                ("Md  ", D::Enum("BlnM", BLEND[b.pick(PS, key::BLEND).min(18)])),
                ("Opct", D::Long(n(key::OPACITY) as i32)),
                ("smoothing", D::Bool(smooth > 0.0)),
                ("smoothingValue", D::Doub(smooth as f64 / 100.0)),
                ("smoothingRadiusMode", D::Bool(on(key::PS_PULLED))),
                ("smoothingCatchup", D::Bool(on(key::PS_CATCHUP))),
                ("smoothingCatchupAtEnd", D::Bool(on(key::PS_CATCHUP_END))),
                ("smoothingZoomCompensation", D::Bool(on(key::PS_ADJ_ZOOM))),
                ("pressureSmoothing", D::Bool(false)),
                ("usePressureOverridesSize", D::Bool(false)),
                ("usePressureOverridesOpacity", D::Bool(false)),
                ("useLegacy", D::Bool(false)),
            ],
        ),
    ));
    D::Obj("brushPreset", v)
}

fn pad4(o: &mut Vec<u8>) {
    while o.len() % 4 != 0 {
        o.push(0);
    }
}
fn packbits(row: &[u8]) -> Vec<u8> {
    let mut o = vec![];
    let mut i = 0;
    while i < row.len() {
        let mut run = 1;
        while i + run < row.len() && run < 128 && row[i + run] == row[i] {
            run += 1;
        }
        if run >= 2 {
            o.push((1i32 - run as i32) as i8 as u8);
            o.push(row[i]);
            i += run;
            continue;
        }
        let st = i;
        while i < row.len() && i - st < 128 && !(i + 1 < row.len() && row[i + 1] == row[i]) {
            i += 1;
        }
        if i == st {
            i += 1;
        }
        o.push((i - st - 1) as u8);
        o.extend_from_slice(&row[st..i]);
    }
    o
}
fn channel(m: &Mask) -> Vec<u8> {
    let rows: Vec<Vec<u8>> = (0..m.h).map(|y| packbits(&m.a[y * m.w..(y + 1) * m.w])).collect();
    let mut data = vec![];
    for r in &rows {
        data.extend_from_slice(&(r.len() as u16).to_be_bytes());
    }
    for r in &rows {
        data.extend_from_slice(r);
    }
    let mut c = vec![];
    c.extend_from_slice(&1u32.to_be_bytes());
    c.extend_from_slice(&((4 + 16 + 2 + 1 + data.len()) as u32).to_be_bytes());
    c.extend_from_slice(&8u32.to_be_bytes());
    for v in [0i32, 0, m.h as i32, m.w as i32] {
        c.extend_from_slice(&v.to_be_bytes());
    }
    c.extend_from_slice(&8u16.to_be_bytes());
    c.push(1);
    c.extend_from_slice(&data);
    c
}
fn vmal(m: &Mask, slots: u32, last: bool) -> Vec<u8> {
    let mut v = vec![];
    for x in [0i32, 0, m.h as i32, m.w as i32] {
        v.extend_from_slice(&x.to_be_bytes());
    }
    v.extend_from_slice(&slots.to_be_bytes());
    if last {
        for _ in 1..slots {
            v.extend_from_slice(&0u32.to_be_bytes());
        }
        v.extend_from_slice(&channel(m));
    } else {
        v.extend_from_slice(&channel(m));
        for _ in 1..slots {
            v.extend_from_slice(&0u32.to_be_bytes());
        }
    }
    v.extend_from_slice(&[0; 8]);
    let mut o = vec![];
    o.extend_from_slice(&3u32.to_be_bytes());
    o.extend_from_slice(&(v.len() as u32).to_be_bytes());
    o.extend_from_slice(&v);
    o
}
fn sample(id: &str, m: &Mask) -> Vec<u8> {
    let mut body = vec![36u8];
    body.extend_from_slice(id.as_bytes());
    body.extend_from_slice(&[0, 1, 0, 0]);
    body.extend_from_slice(&vmal(m, 56, true));
    let mut o = (body.len() as u32).to_be_bytes().to_vec();
    o.extend_from_slice(&body);
    pad4(&mut o);
    o
}
fn pattern(id: &str, name: &str, m: &Mask) -> Vec<u8> {
    let mut body = vec![];
    body.extend_from_slice(&1u32.to_be_bytes());
    body.extend_from_slice(&1u32.to_be_bytes());
    body.extend_from_slice(&(m.h as i16).to_be_bytes());
    body.extend_from_slice(&(m.w as i16).to_be_bytes());
    ustr(&mut body, name);
    body.push(36);
    body.extend_from_slice(id.as_bytes());
    let img = Mask { w: m.w, h: m.h, a: m.a.iter().map(|v| 255 - v).collect() };
    body.extend_from_slice(&vmal(&img, 24, false));
    let mut o = (body.len() as u32).to_be_bytes().to_vec();
    o.extend_from_slice(&body);
    pad4(&mut o);
    o
}
fn section(o: &mut Vec<u8>, tag: &[u8; 4], body: &[u8]) {
    o.extend_from_slice(b"8BIM");
    o.extend_from_slice(tag);
    o.extend_from_slice(&(body.len() as u32).to_be_bytes());
    o.extend_from_slice(body);
    pad4(o);
}

pub fn write(bs: &[Brush]) -> Vec<u8> {
    let (mut samp, mut patt, mut presets) = (vec![], vec![], vec![]);
    for b in bs {
        let (tid, did, pid) = (super::model::new_uuid(), super::model::new_uuid(), super::model::new_uuid());
        if b.pick(PS, key::TIP_KIND) != 1 {
            samp.extend_from_slice(&sample(&tid, &b.tip_picture()));
        }
        if b.on(PS, key::DUAL_ON) {
            samp.extend_from_slice(&sample(&did, &b.mask(2)));
        }
        if b.on(PS, key::GRAIN_ON) {
            patt.extend_from_slice(&pattern(&pid, &format!("{} grain", b.name), &b.mask(1)));
        }
        presets.push(preset(b, &tid, &did, &pid));
    }
    let mut o = vec![0, 6, 0, 2];
    section(&mut o, b"samp", &samp);
    section(&mut o, b"patt", &patt);
    let mut desc = 16u32.to_be_bytes().to_vec();
    obj_body(&mut desc, "null", &[("Brsh", D::List(presets))]);
    section(&mut o, b"desc", &desc);
    let mut phry = 16u32.to_be_bytes().to_vec();
    obj_body(&mut phry, "null", &[("hierarchy", D::List(vec![]))]);
    section(&mut o, b"phry", &phry);
    o
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/brushes/tabs/brushes/abr/tests.rs"]
mod tests;
