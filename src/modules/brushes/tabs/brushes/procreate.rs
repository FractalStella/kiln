use super::bplist::{V, s, write, xml};
use super::engine::{Look, render};
use super::model::Brush;
use super::settings::{Dyn, PC, PRESS, RAND, SPEED, TILT};
use crate::gfx::brush::settings::key;
use std::io::Write;

fn blend_no(i: usize) -> i64 {
    [0, 19, 1, 10, 8, 4, 2, 9, 3, 11, 17, 12, 6, 15, 16, 13, 14, 18, 0][i.min(18)]
}
fn grain_blend_no(i: usize) -> i64 {
    [1, 7, 19, 11, 9, 10, 8, 20, 1, 1, 1][i.min(10)]
}

fn amount(d: Dyn, src: u16) -> f64 {
    if d.src & src != 0 { (1.0 - d.min) as f64 } else { 0.0 }
}
fn curve(d: Dyn) -> Vec<(f64, f64)> {
    // A reversed dynamic (QA-0267) is a falling curve.
    if (d.curve - 1.0).abs() < 0.01 && !d.reverse {
        vec![(0.0, 0.0), (1.0, 1.0)]
    } else {
        (0..=4)
            .map(|i| {
                let x = i as f64 / 4.0;
                (x, (if d.reverse { 1.0 - x } else { x }).powf(d.curve as f64))
            })
            .collect()
    }
}

pub fn archive(b: &Brush) -> Vec<u8> {
    let n = |id: crate::gfx::brush::settings::Key| b.num(PC, id) as f64;
    let on = |id: crate::gfx::brush::settings::Key| b.on(PC, id);
    let pct = |id: crate::gfx::brush::settings::Key| n(id) / 100.0;
    let mut kv: Vec<(String, V)> = super::pc_defaults::DEFAULTS
        .iter()
        .map(|(k, t, v)| {
            (
                k.to_string(),
                match t {
                    b'b' => V::Bool(*v != 0.0),
                    b'i' => V::Int(*v as i64),
                    _ => V::Real(*v),
                },
            )
        })
        .collect();
    let mut set = |k: &str, v: V| {
        if let Some(e) = kv.iter_mut().find(|e| e.0 == k) {
            e.1 = v;
        } else {
            kv.push((k.to_string(), v));
        }
    };
    let r = V::Real;
    let bo = V::Bool;
    let (sz, op, fl, ro, gd, fg) = (
        b.dynm(PC, key::SIZE_DYN),
        b.dynm(PC, key::OPACITY_DYN),
        b.dynm(PC, key::FLOW_DYN),
        b.dynm(PC, key::ROUNDNESS_DYN),
        b.dynm(PC, key::GRAIN_DEPTH_DYN),
        b.dynm(PC, key::FGBG_DYN),
    );
    set("version", V::Int(4));
    set("plotSpacing", r((n(key::SPACING) / 100.0).clamp(0.0, 2.0)));
    set("plotJitter", r(3.0 * pct(key::PC_JITTER).powf(2.2)));
    set("dynamicsFalloff", r(pct(key::PC_FALLOFF)));
    set("plotSmoothing", r(pct(key::STABILIZE)));
    set("dynamicsPressureSmoothing", r(pct(key::PC_STREAMLINE_PRESS)));
    set("plotMovingAverageStabilization", r(pct(key::PC_STABILIZATION)));
    set("plotFFTSmoothingAmount", r(pct(key::PC_MOTION)));
    set("plotFFTSmoothingBias", r(pct(key::PC_MOTION_EXPR)));
    set("pencilTaperStartLength", r(pct(key::TAPER_START)));
    set("pencilTaperEndLength", r(pct(key::TAPER_END)));
    set("pencilTaperSize", r(if on(key::TAPER_SIZE) { pct(key::PC_TAPER_SIZE) } else { 0.0 }));
    set("pencilTaperOpacity", r(pct(key::PC_TAPER_OPACITY)));
    set("pencilTaperShape", r(pct(key::PC_TAPER_TIP)));
    set("pencilTipAnimation", bo(on(key::PC_TIP_ANIM)));
    set("taperPressure", r(pct(key::PC_TAPER_PRESSURE)));
    set("taperVersion", V::Int(if on(key::PC_CLASSIC_TAPER) { 0 } else { 1 }));
    set("taperStartLength", r(pct(key::PC_TOUCH_START)));
    set("taperEndLength", r(pct(key::PC_TOUCH_END)));
    set("taperSize", r(pct(key::PC_TAPER_SIZE)));
    set("taperOpacity", r(pct(key::PC_TAPER_OPACITY)));
    set("shapeRotation", r(pct(key::PC_ROTATION)));
    set("shapeScatter", r((pct(key::SCATTER)).min(1.0) * 2.0));
    set("shapeCount", r(((n(key::COUNT) - 1.0) / 15.0).clamp(0.0, 1.0)));
    set("shapeCountJitter", r(pct(key::COUNT_JITTER)));
    set("shapeRandomise", bo(on(key::PC_RANDOMIZED)));
    set("shapeAzimuth", bo(on(key::PC_AZIMUTH)));
    set("shapeInverted", bo(on(key::PC_INVERT_SHAPE)));
    set("shapeRoundness", r(pct(key::ROUNDNESS)));
    let filt = b.pick(PC, key::PC_SHAPE_FILTER);
    set("shapeFilter", bo(filt > 0));
    set("shapeFilterMode", V::Int(if filt == 2 { 1 } else { 0 }));
    set("oriented", bo(on(key::PC_ORIENT_SCREEN)));
    set("dynamicsPressureShapeRoundness", r(1.0 - amount(ro, PRESS) * 0.0));
    set("dynamicsPressureShapeRoundnessMinimum", r(if ro.src & PRESS != 0 { ro.min as f64 } else { 1.0 }));
    set("dynamicsTiltShapeRoundnessMinimum", r(if ro.src & TILT != 0 { ro.min as f64 } else { 1.0 }));
    if on(key::GRAIN_ON) {
        set("textureMovement", r(if on(key::GRAIN_MOVING) { 1.0 - pct(key::PC_GRAIN_MOVEMENT) } else { 1.0 }));
        set("textureScale", r((n(key::GRAIN_SCALE) / 100.0).clamp(0.0, 16.0)));
        set("textureZoom", r(pct(key::PC_GRAIN_ZOOM)));
        set("textureRotation", r(n(key::GRAIN_ROTATION) / 360.0));
        set("grainDepth", r(pct(key::GRAIN_DEPTH)));
        set("grainDepthMinimum", r(if gd.src != 0 { gd.min as f64 } else { 0.0 }));
        set("grainDepthJitter", r(if gd.src & RAND != 0 { gd.jitter as f64 } else { 0.0 }));
        set("textureOffsetJitter", bo(on(key::PC_GRAIN_OFFSET)));
        set("textureInverted", bo(on(key::GRAIN_INVERT)));
        set("textureBrightness", r(n(key::GRAIN_BRIGHTNESS) / 150.0));
        set("textureContrast", r(n(key::GRAIN_CONTRAST) / 100.0));
        let gf = b.pick(PC, key::PC_GRAIN_FILTER);
        set("textureFilter", bo(gf > 0));
        set("textureFilterMode", V::Int(if gf == 2 { 1 } else { 0 }));
        set("grainBlendMode", V::Int(grain_blend_no(b.pick(PC, key::GRAIN_BLEND))));
    } else {
        set("grainDepth", r(0.0));
    }
    let (rec, max, modl) =
        [(false, true, false), (false, true, true), (false, false, false), (false, false, true), (true, false, true), (true, false, false)]
            [b.pick(PC, key::PC_RENDER).min(5)];
    set("renderingRecursiveMixing", bo(rec));
    set("renderingMaxTransfer", bo(max));
    set("renderingModulatedTransfer", bo(modl));
    set("blendMode", V::Int(blend_no(b.pick(PC, key::BLEND))));
    set("extendedBlend", V::Int(blend_no(b.pick(PC, key::BLEND))));
    set("dynamicsGlazedFlow", r(pct(key::FLOW)));
    set("wetEdgesAmount", r(pct(key::PC_WET_EDGES)));
    set("burntEdgesAmount", r(pct(key::PC_BURNT)));
    set("burntEdgesBlendMode", V::Int([1, 8, 10][b.pick(PC, key::PC_BURNT_MODE).min(2)]));
    set("blendGammaCorrect", bo(on(key::PC_LUM_BLEND)));
    set("dynamicsMix", r(pct(key::PC_DILUTION)));
    set("dynamicsLoad", r(pct(key::PC_CHARGE)));
    set("dynamicsPressureMix", r(pct(key::PC_ATTACK)));
    set("dynamicsWetAccumulation", r(pct(key::PC_PULL)));
    set("dynamicsMixSoftening", r(pct(key::PC_GRADE)));
    set("dynamicsBlur", r(pct(key::PC_BLUR)));
    set("dynamicsBlurJitter", r(pct(key::PC_BLUR_JIT)));
    set("dynamicsWetnessJitter", r(pct(key::PC_WET_JIT)));
    set("dynamicsJitterHue", r(pct(key::HUE_JIT)));
    set("dynamicsJitterSaturation", r(pct(key::SAT_JIT)));
    set("dynamicsJitterLightness", r(pct(key::BRI_JIT)));
    set("dynamicsJitterDarkness", r(pct(key::PC_DARK_JIT)));
    set("jitterSecondary", r(if fg.src & RAND != 0 { fg.jitter as f64 } else { 0.0 }));
    set("dynamicsJitterStrokeHue", r(pct(key::PC_STROKE_HUE)));
    set("dynamicsJitterStrokeSaturation", r(pct(key::PC_STROKE_SAT)));
    set("dynamicsJitterStrokeLightness", r(pct(key::PC_STROKE_BRI)));
    set("dynamicsJitterStrokeDarkness", r(pct(key::PC_STROKE_DARK)));
    set("jitterStrokeSecondary", r(pct(key::PC_STROKE_SEC)));
    set("dynamicsPressureHue", r(pct(key::PC_PRESS_HUE)));
    set("dynamicsPressureSaturation", r(pct(key::PC_PRESS_SAT)));
    set("dynamicsPressureBrightness", r(pct(key::PC_PRESS_BRI)));
    set("dynamicsPressureSecondaryColor", r(pct(key::PC_PRESS_SEC).max(amount(fg, PRESS))));
    set("dynamicsTiltHue", r(pct(key::PC_TILT_HUE)));
    set("dynamicsTiltSaturation", r(pct(key::PC_TILT_SAT)));
    set("dynamicsTiltBrightness", r(pct(key::PC_TILT_BRI)));
    set("dynamicsTiltSecondaryColor", r(pct(key::PC_TILT_SEC).max(amount(fg, TILT))));
    set("dynamicsSpeedSize", r(amount(sz, SPEED)));
    set("dynamicsSpeedOpacity", r(amount(op, SPEED)));
    set("dynamicsJitterSize", r(if sz.src & RAND != 0 { sz.jitter as f64 } else { 0.0 }));
    set("dynamicsJitterOpacity", r(if op.src & RAND != 0 { op.jitter as f64 } else { 0.0 }));
    set("dynamicsPressureSize", r(amount(sz, PRESS)));
    set("dynamicsPressureOpacity", r(amount(op, PRESS)));
    set("dynamicsPressureOpacityTransfer", r(amount(fl, PRESS)));
    set("dynamicsPressureBleed", r(pct(key::PC_PRESS_BLEED)));
    set("dynamicsTiltSize", r(amount(sz, TILT)));
    set("dynamicsTiltOpacity", r(amount(op, TILT)));
    set("dynamicsTiltAngle", r(n(key::PC_TILT_ANGLE) / 90.0));
    set("dynamicsTiltGradation", r(pct(key::PC_TILT_GRAD)));
    set("dynamicsTiltBleed", r(pct(key::PC_TILT_BLEED)));
    set("dynamicsTiltCompression", r(if on(key::PC_TILT_COMPRESS) { 1.0 } else { 0.0 }));
    set("maxSize", r(pct(key::PC_SIZE_MAX)));
    set("minSize", r(pct(key::PC_SIZE_MIN)));
    set("maxOpacity", r(pct(key::PC_OP_MAX)));
    set("minOpacity", r(pct(key::PC_OP_MIN)));
    set("paintSize", r((n(key::SIZE) / 1000.0).clamp(0.01, 1.0)));
    set("paintOpacity", r(pct(key::OPACITY)));
    set("smudgeOpacity", r(pct(key::PC_SMUDGE)));
    set("stamp", bo(on(key::PC_STAMP_PREVIEW)));
    set("previewSize", r(pct(key::PC_PREVIEW_SIZE)));
    set("metallicAmount", r(pct(key::PC_METALLIC)));
    set("roughnessAmount", r(pct(key::PC_ROUGHNESS)));

    let mut objs: Vec<V> = vec![s("$null"), V::Dict(vec![])];
    let add = |v: V, objs: &mut Vec<V>| -> u32 {
        objs.push(v);
        (objs.len() - 1) as u32
    };
    let name = add(s(&b.name), &mut objs);
    let author = add(s(if b.author.is_empty() { "Kiln" } else { &b.author }), &mut objs);
    let date_cls =
        add(V::Dict(vec![("$classname".into(), s("NSDate")), ("$classes".into(), V::Arr(vec![s("NSDate"), s("NSObject")]))]), &mut objs);
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) - 978_307_200.0;
    let date = add(V::Dict(vec![("$class".into(), V::Uid(date_cls)), ("NS.time".into(), V::Real(secs))]), &mut objs);
    let arr_cls =
        add(V::Dict(vec![("$classname".into(), s("NSArray")), ("$classes".into(), V::Arr(vec![s("NSArray"), s("NSObject")]))]), &mut objs);
    let empty = add(V::Dict(vec![("$class".into(), V::Uid(arr_cls)), ("NS.objects".into(), V::Arr(vec![]))]), &mut objs);
    let color = add(V::Data([0f32, 0.0, 0.0, 1.0].iter().flat_map(|f| f.to_le_bytes()).collect()), &mut objs);
    let marr_cls = add(
        V::Dict(vec![
            ("$classname".into(), s("NSMutableArray")),
            ("$classes".into(), V::Arr(vec![s("NSMutableArray"), s("NSArray"), s("NSObject")])),
        ]),
        &mut objs,
    );
    let curve_cls = add(
        V::Dict(vec![
            ("$classname".into(), s("ValkyrieMagnitudinalCurve")),
            ("$classes".into(), V::Arr(vec![s("ValkyrieMagnitudinalCurve"), s("NSObject")])),
        ]),
        &mut objs,
    );
    let curve_obj = |pts: Vec<(f64, f64)>, objs: &mut Vec<V>| -> u32 {
        let ids: Vec<V> = pts.iter().map(|(x, y)| V::Uid(add(s(&format!("{{{x:.6}, {y:.6}}}")), objs))).collect();
        let arr = add(V::Dict(vec![("$class".into(), V::Uid(marr_cls)), ("NS.objects".into(), V::Arr(ids))]), objs);
        add(V::Dict(vec![("$class".into(), V::Uid(curve_cls)), ("points".into(), V::Uid(arr))]), objs)
    };
    let line = curve_obj(vec![(0.0, 0.0), (1.0, 1.0)], &mut objs);
    let size_c = curve_obj(curve(sz), &mut objs);
    let op_c = curve_obj(curve(op), &mut objs);
    let fl_c = curve_obj(curve(fl), &mut objs);
    let brush_cls = add(
        V::Dict(vec![
            ("$classname".into(), s("SilicaBrush")),
            ("$classes".into(), V::Arr(vec![s("SilicaBrush"), s("ValkyrieBrush"), s("NSObject")])),
        ]),
        &mut objs,
    );
    kv.push(("$class".into(), V::Uid(brush_cls)));
    kv.push(("name".into(), V::Uid(name)));
    kv.push(("authorName".into(), V::Uid(author)));
    kv.push(("creationDate".into(), V::Uid(date)));
    kv.push(("color".into(), V::Uid(color)));
    for k in ["bundledShapePath", "bundledGrainPath", "bundledMetallicPath", "bundledRoughnessPath", "bundledHeightPath"] {
        kv.push((k.into(), V::Uid(0)));
    }
    for k in
        ["savedPaintSizes", "savedPaintOpacities", "savedSmudgeSizes", "savedSmudgeOpacities", "savedEraseSizes", "savedEraseOpacities"]
    {
        kv.push((k.into(), V::Uid(empty)));
    }
    for k in [
        "dynamicsPressureBleedCurve",
        "dynamicsPressureBrightnessCurve",
        "dynamicsPressureHueCurve",
        "dynamicsPressureSaturationCurve",
        "dynamicsPressureSecondaryColorCurve",
        "dynamicsPressureShapeRoundnessCurve",
        "dynamicsPressureOverall",
    ] {
        kv.push((k.into(), V::Uid(line)));
    }
    kv.push(("dynamicsPressureSizeCurve".into(), V::Uid(size_c)));
    kv.push(("dynamicsPressureOpacityCurve".into(), V::Uid(op_c)));
    kv.push(("dynamicsPressureTransferModulationCurve".into(), V::Uid(fl_c)));
    objs[1] = V::Dict(kv);
    write(&V::Dict(vec![
        ("$version".into(), V::Int(100_000)),
        ("$archiver".into(), s("NSKeyedArchiver")),
        ("$top".into(), V::Dict(vec![("root".into(), V::Uid(1))])),
        ("$objects".into(), V::Arr(objs)),
    ]))
}

pub fn files(b: &Brush) -> Vec<(String, Vec<u8>)> {
    let tip = b.tip_picture();
    let shape = tip.baked(b.num(PC, key::ANGLE), b.on(PC, key::FLIP_X), b.on(PC, key::FLIP_Y));
    let thumb = render(PC, b, 600, 184 * 2, &Look { main: [1.0; 3], second: [0.7; 3], bg: 3 });
    let top: Vec<u8> = thumb[..600 * 184 * 4].to_vec();
    let mut v = vec![
        ("Brush.archive".to_string(), archive(b)),
        ("Shape.png".into(), shape.png(false)),
        ("QuickLook/Thumbnail.png".into(), crate::imgfmt::png(600, 184, &top, image::ExtendedColorType::Rgba8).unwrap_or_default()),
    ];
    v.push(("Grain.png".into(), b.mask(1).png(false)));
    v
}

fn zip(entries: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (p, d) in entries {
        let _ = z.start_file(p, o);
        let _ = z.write_all(&d);
    }
    z.finish().map(|c| c.into_inner()).unwrap_or_default()
}
pub fn brush(b: &Brush) -> Vec<u8> {
    zip(files(b))
}
pub fn brushset(name: &str, bs: &[Brush]) -> Vec<u8> {
    let mut e = vec![];
    let mut ids = vec![];
    for b in bs {
        let id = super::model::new_uuid().to_uppercase();
        for (p, d) in files(b) {
            e.push((format!("{id}/{p}"), d));
        }
        ids.push(s(&id));
    }
    e.insert(0, ("brushset.plist".into(), xml(&V::Dict(vec![("name".into(), s(name)), ("brushes".into(), V::Arr(ids))])).into_bytes()));
    zip(e)
}
