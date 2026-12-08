use super::model::Brush;
use super::settings::{DIR, Dyn, FADE, PRESS, PS, RAND, ROT, TILT, WHEEL};
use super::tips::Mask;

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
    let (ang, rnd, sp) =
        if dual { (0.0, 100.0, b.num(PS, "dual_spacing")) } else { (b.num(PS, "angle"), b.num(PS, "roundness"), b.num(PS, "spacing")) };
    if !dual && b.pick(PS, "tip_kind") == 1 {
        return D::Obj(
            "computedBrush",
            vec![
                ("Dmtr", D::UntF("#Pxl", diameter as f64)),
                ("Hrdn", pct(b.num(PS, "hardness"))),
                ("Angl", D::UntF("#Ang", ang as f64)),
                ("Rndn", pct(rnd)),
                ("Spcn", pct(sp)),
                ("Intr", D::Bool(true)),
                ("flipX", D::Bool(b.on(PS, "flip_x"))),
                ("flipY", D::Bool(b.on(PS, "flip_y"))),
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
            ("flipX", D::Bool(!dual && b.on(PS, "flip_x"))),
            ("flipY", D::Bool(!dual && b.on(PS, "flip_y"))),
            ("sampledData", D::Text(uuid.into())),
        ],
    )
}

fn preset(b: &Brush, tip_id: &str, dual_id: &str, pat_id: &str) -> D {
    let n = |id: &str| b.num(PS, id);
    let on = |id: &str| b.on(PS, id);
    let dy = |id: &str| b.dynm(PS, id);
    let steps = n("fade_steps");
    let mut v: Vec<(&'static str, D)> = vec![("Nm  ", D::Text(b.name.clone())), ("Brsh", tip(n("size"), b, tip_id, &b.name, false))];
    let (sz, an, ro) = (dy("size_dyn"), dy("angle_dyn"), dy("roundness_dyn"));
    let tipdyn = sz.src != 0 || an.src != 0 || ro.src != 0 || on("flip_x_jit") || on("flip_y_jit");
    v.push(("useTipDynamics", D::Bool(tipdyn)));
    if tipdyn {
        v.extend([
            ("flipX", D::Bool(on("flip_x_jit"))),
            ("flipY", D::Bool(on("flip_y_jit"))),
            ("brushProjection", D::Bool(on("projection"))),
            ("minimumDiameter", pct(sz.min * 100.0)),
            ("minimumRoundness", pct(ro.min * 100.0)),
            ("tiltScale", pct(if n("tilt_scale") > 0.0 { n("tilt_scale") } else { 200.0 })),
            ("szVr", brvr(Dyn { min: 0.0, ..sz }, steps)),
            ("angleDynamics", brvr(an, steps)),
            ("roundnessDynamics", brvr(Dyn { min: 0.0, ..ro }, steps)),
        ]);
    }
    let (sc, cnt) = (dy("scatter_dyn"), n("count"));
    let scat = n("scatter") > 0.0 || cnt > 1.0 || n("count_jitter") > 0.0;
    v.push(("useScatter", D::Bool(scat)));
    if scat {
        v.extend([
            ("Spcn", pct(100.0)),
            ("Cnt ", D::Doub(cnt as f64)),
            ("bothAxes", D::Bool(on("scatter_both"))),
            (
                "countDynamics",
                brvr(
                    Dyn { src: if n("count_jitter") > 0.0 { RAND } else { 0 }, jitter: n("count_jitter") / 100.0, ..Dyn::default() },
                    steps,
                ),
            ),
            ("scatterDynamics", brvr(Dyn { jitter: n("scatter") / 100.0, src: sc.src | RAND, ..sc }, steps)),
        ]);
    }
    let mut dual = vec![("useDualBrush", D::Bool(on("dual_on")))];
    if on("dual_on") {
        dual.extend([
            ("Flip", D::Bool(on("dual_flip"))),
            ("Brsh", tip(n("dual_size"), b, dual_id, "Dual", true)),
            ("BlnM", D::Enum("BlnM", DUAL_BLEND[b.pick(PS, "dual_blend").min(7)])),
            ("useScatter", D::Bool(n("dual_scatter") > 0.0)),
            ("Spcn", pct(100.0)),
            ("Cnt ", D::Doub(n("dual_count") as f64)),
            ("bothAxes", D::Bool(on("dual_both"))),
            ("countDynamics", brvr(Dyn::default(), steps)),
            ("scatterDynamics", brvr(Dyn { src: RAND, jitter: n("dual_scatter") / 100.0, ..Dyn::default() }, steps)),
        ]);
    }
    v.push(("dualBrush", D::Obj("dualBrush", dual)));
    v.push(("brushGroup", D::Obj("brushGroup", vec![("useBrushGroup", D::Bool(false))])));
    v.push(("useTexture", D::Bool(on("grain_on"))));
    if on("grain_on") {
        let gd = dy("grain_depth_dyn");
        v.extend([
            ("TxtC", D::Bool(on("grain_moving"))),
            ("interpretation", D::Bool(true)),
            ("textureBlendMode", D::Enum("BlnM", TEX_BLEND[b.pick(PS, "grain_blend").min(10)])),
            ("textureDepth", pct(n("grain_depth"))),
            ("minimumDepth", pct(gd.min * 100.0)),
            ("textureDepthDynamics", brvr(Dyn { min: 0.0, ..gd }, steps)),
            ("Txtr", D::Obj("Ptrn", vec![("Nm  ", D::Text(format!("{} grain", b.name))), ("Idnt", D::Text(pat_id.into()))])),
            ("textureScale", pct(n("grain_scale"))),
            ("InvT", D::Bool(on("grain_invert"))),
            ("protectTexture", D::Bool(on("protect_tex"))),
            ("textureBrightness", D::Long(n("grain_brightness") as i32)),
            ("textureContrast", D::Long(n("grain_contrast") as i32)),
        ]);
    }
    let (op, fl, wt, mx) = (dy("opacity_dyn"), dy("flow_dyn"), dy("ps_wet_dyn"), dy("ps_mix_dyn"));
    let transfer = op.src != 0 || fl.src != 0 || wt.src != 0 || mx.src != 0;
    v.push(("usePaintDynamics", D::Bool(transfer)));
    if transfer {
        v.extend([("prVr", brvr(fl, steps)), ("opVr", brvr(op, steps)), ("wtVr", brvr(wt, steps)), ("mxVr", brvr(mx, steps))]);
    }
    let fg = dy("fgbg_dyn");
    let color = fg.src != 0 || n("hue_jit") > 0.0 || n("sat_jit") > 0.0 || n("bri_jit") > 0.0 || n("purity") != 0.0;
    v.push(("useColorDynamics", D::Bool(color)));
    if color {
        v.extend([
            ("clVr", brvr(fg, steps)),
            ("H   ", pct(n("hue_jit"))),
            ("Strt", pct(n("sat_jit"))),
            ("Brgh", pct(n("bri_jit"))),
            ("purity", pct(n("purity"))),
            ("colorDynamicsPerTip", D::Bool(on("color_per_tip"))),
        ]);
    }
    v.extend([
        ("Wtdg", D::Bool(on("ps_wet_edges"))),
        ("Nose", D::Bool(on("noise"))),
        ("Rpt ", D::Bool(on("build_up"))),
        ("useBrushSize", D::Bool(true)),
    ]);
    let pose = on("pose_tilt_on") || on("pose_rot_on") || on("pose_press_on");
    v.push(("useBrushPose", D::Bool(pose)));
    if pose {
        v.extend([
            ("overridePoseAngle", D::Bool(on("pose_rot_on"))),
            ("overridePoseTiltX", D::Bool(on("pose_tilt_on"))),
            ("overridePoseTiltY", D::Bool(on("pose_tilt_on"))),
            ("overridePosePressure", D::Bool(on("pose_press_on"))),
            ("brushPosePressure", pct(n("pose_press"))),
            ("brushPoseTiltX", D::Long(n("pose_tilt_x") as i32)),
            ("brushPoseTiltY", D::Long(n("pose_tilt_y") as i32)),
            ("brushPoseAngle", D::Long(n("pose_rot") as i32)),
        ]);
    }
    let smooth = n("stabilize");
    v.push((
        "toolOptions",
        D::Obj(
            if on("mix_on") { "MixB" } else { "PbTl" },
            vec![
                ("brushPreset", D::Bool(true)),
                ("flow", D::Long(n("flow") as i32)),
                ("Smoo", D::Long(smooth as i32)),
                ("Md  ", D::Enum("BlnM", BLEND[b.pick(PS, "blend").min(18)])),
                ("Opct", D::Long(n("opacity") as i32)),
                ("smoothing", D::Bool(smooth > 0.0)),
                ("smoothingValue", D::Doub(smooth as f64 / 100.0)),
                ("smoothingRadiusMode", D::Bool(on("ps_pulled"))),
                ("smoothingCatchup", D::Bool(on("ps_catchup"))),
                ("smoothingCatchupAtEnd", D::Bool(on("ps_catchup_end"))),
                ("smoothingZoomCompensation", D::Bool(on("ps_adj_zoom"))),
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
        if b.pick(PS, "tip_kind") != 1 {
            samp.extend_from_slice(&sample(&tid, &b.tip_picture()));
        }
        if b.on(PS, "dual_on") {
            samp.extend_from_slice(&sample(&did, &b.mask(2)));
        }
        if b.on(PS, "grain_on") {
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
