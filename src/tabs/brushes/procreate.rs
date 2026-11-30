use super::bplist::{V, s, write, xml};
use super::engine::{Look, render};
use super::model::Brush;
use super::settings::{Dyn, PC, PRESS, RAND, SPEED, TILT};
use std::io::Write;

fn blend_no(i: usize) -> i64 {
    [0, 19, 1, 10, 8, 4, 2, 9, 3, 11, 17, 12, 6, 15, 16, 13, 14, 18, 0][i.min(18)]
}
fn grain_blend_no(i: usize) -> i64 {
    [1, 7, 19, 11, 9, 10, 8, 20, 1, 1, 1][i.min(10)]
}

fn amount(d: Dyn, src: u8) -> f64 {
    if d.src & src != 0 { (1.0 - d.min) as f64 } else { 0.0 }
}
fn curve(d: Dyn) -> Vec<(f64, f64)> {
    if (d.curve - 1.0).abs() < 0.01 {
        vec![(0.0, 0.0), (1.0, 1.0)]
    } else {
        (0..=4)
            .map(|i| {
                let x = i as f64 / 4.0;
                (x, x.powf(d.curve as f64))
            })
            .collect()
    }
}

pub fn archive(b: &Brush) -> Vec<u8> {
    let n = |id: &str| b.num(PC, id) as f64;
    let on = |id: &str| b.on(PC, id);
    let pct = |id: &str| n(id) / 100.0;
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
        b.dynm(PC, "size_dyn"),
        b.dynm(PC, "opacity_dyn"),
        b.dynm(PC, "flow_dyn"),
        b.dynm(PC, "roundness_dyn"),
        b.dynm(PC, "grain_depth_dyn"),
        b.dynm(PC, "fgbg_dyn"),
    );
    set("version", V::Int(4));
    set("plotSpacing", r((n("spacing") / 100.0).clamp(0.0, 2.0)));
    set("plotJitter", r(3.0 * pct("pc_jitter").powf(2.2)));
    set("dynamicsFalloff", r(pct("pc_falloff")));
    set("plotSmoothing", r(pct("stabilize")));
    set("dynamicsPressureSmoothing", r(pct("pc_streamline_press")));
    set("plotMovingAverageStabilization", r(pct("pc_stabilization")));
    set("plotFFTSmoothingAmount", r(pct("pc_motion")));
    set("plotFFTSmoothingBias", r(pct("pc_motion_expr")));
    set("pencilTaperStartLength", r(pct("taper_start")));
    set("pencilTaperEndLength", r(pct("taper_end")));
    set("pencilTaperSize", r(if on("taper_size") { pct("pc_taper_size") } else { 0.0 }));
    set("pencilTaperOpacity", r(pct("pc_taper_opacity")));
    set("pencilTaperShape", r(pct("pc_taper_tip")));
    set("pencilTipAnimation", bo(on("pc_tip_anim")));
    set("taperPressure", r(pct("pc_taper_pressure")));
    set("taperVersion", V::Int(if on("pc_classic_taper") { 0 } else { 1 }));
    set("taperStartLength", r(pct("pc_touch_start")));
    set("taperEndLength", r(pct("pc_touch_end")));
    set("taperSize", r(pct("pc_taper_size")));
    set("taperOpacity", r(pct("pc_taper_opacity")));
    set("shapeRotation", r(pct("pc_rotation")));
    set("shapeScatter", r((pct("scatter")).min(1.0) * 2.0));
    set("shapeCount", r(((n("count") - 1.0) / 15.0).clamp(0.0, 1.0)));
    set("shapeCountJitter", r(pct("count_jitter")));
    set("shapeRandomise", bo(on("pc_randomized")));
    set("shapeAzimuth", bo(on("pc_azimuth")));
    set("shapeInverted", bo(on("pc_invert_shape")));
    set("shapeRoundness", r(pct("roundness")));
    let filt = b.pick(PC, "pc_shape_filter");
    set("shapeFilter", bo(filt > 0));
    set("shapeFilterMode", V::Int(if filt == 2 { 1 } else { 0 }));
    set("oriented", bo(on("pc_orient_screen")));
    set("dynamicsPressureShapeRoundness", r(1.0 - amount(ro, PRESS) * 0.0));
    set("dynamicsPressureShapeRoundnessMinimum", r(if ro.src & PRESS != 0 { ro.min as f64 } else { 1.0 }));
    set("dynamicsTiltShapeRoundnessMinimum", r(if ro.src & TILT != 0 { ro.min as f64 } else { 1.0 }));
    if on("grain_on") {
        set("textureMovement", r(if on("grain_moving") { 1.0 - pct("pc_grain_movement") } else { 1.0 }));
        set("textureScale", r((n("grain_scale") / 100.0).clamp(0.0, 16.0)));
        set("textureZoom", r(pct("pc_grain_zoom")));
        set("textureRotation", r(n("grain_rotation") / 360.0));
        set("grainDepth", r(pct("grain_depth")));
        set("grainDepthMinimum", r(if gd.src != 0 { gd.min as f64 } else { 0.0 }));
        set("grainDepthJitter", r(if gd.src & RAND != 0 { gd.jitter as f64 } else { 0.0 }));
        set("textureOffsetJitter", bo(on("pc_grain_offset")));
        set("textureInverted", bo(on("grain_invert")));
        set("textureBrightness", r(n("grain_brightness") / 150.0));
        set("textureContrast", r(n("grain_contrast") / 100.0));
        let gf = b.pick(PC, "pc_grain_filter");
        set("textureFilter", bo(gf > 0));
        set("textureFilterMode", V::Int(if gf == 2 { 1 } else { 0 }));
        set("grainBlendMode", V::Int(grain_blend_no(b.pick(PC, "grain_blend"))));
    } else {
        set("grainDepth", r(0.0));
    }
    let (rec, max, modl) =
        [(false, true, false), (false, true, true), (false, false, false), (false, false, true), (true, false, true), (true, false, false)]
            [b.pick(PC, "pc_render").min(5)];
    set("renderingRecursiveMixing", bo(rec));
    set("renderingMaxTransfer", bo(max));
    set("renderingModulatedTransfer", bo(modl));
    set("blendMode", V::Int(blend_no(b.pick(PC, "blend"))));
    set("extendedBlend", V::Int(blend_no(b.pick(PC, "blend"))));
    set("dynamicsGlazedFlow", r(pct("flow")));
    set("wetEdgesAmount", r(pct("pc_wet_edges")));
    set("burntEdgesAmount", r(pct("pc_burnt")));
    set("burntEdgesBlendMode", V::Int([1, 8, 10][b.pick(PC, "pc_burnt_mode").min(2)]));
    set("blendGammaCorrect", bo(on("pc_lum_blend")));
    set("dynamicsMix", r(pct("pc_dilution")));
    set("dynamicsLoad", r(pct("pc_charge")));
    set("dynamicsPressureMix", r(pct("pc_attack")));
    set("dynamicsWetAccumulation", r(pct("pc_pull")));
    set("dynamicsMixSoftening", r(pct("pc_grade")));
    set("dynamicsBlur", r(pct("pc_blur")));
    set("dynamicsBlurJitter", r(pct("pc_blur_jit")));
    set("dynamicsWetnessJitter", r(pct("pc_wet_jit")));
    set("dynamicsJitterHue", r(pct("hue_jit")));
    set("dynamicsJitterSaturation", r(pct("sat_jit")));
    set("dynamicsJitterLightness", r(pct("bri_jit")));
    set("dynamicsJitterDarkness", r(pct("pc_dark_jit")));
    set("jitterSecondary", r(if fg.src & RAND != 0 { fg.jitter as f64 } else { 0.0 }));
    set("dynamicsJitterStrokeHue", r(pct("pc_stroke_hue")));
    set("dynamicsJitterStrokeSaturation", r(pct("pc_stroke_sat")));
    set("dynamicsJitterStrokeLightness", r(pct("pc_stroke_bri")));
    set("dynamicsJitterStrokeDarkness", r(pct("pc_stroke_dark")));
    set("jitterStrokeSecondary", r(pct("pc_stroke_sec")));
    set("dynamicsPressureHue", r(pct("pc_press_hue")));
    set("dynamicsPressureSaturation", r(pct("pc_press_sat")));
    set("dynamicsPressureBrightness", r(pct("pc_press_bri")));
    set("dynamicsPressureSecondaryColor", r(pct("pc_press_sec").max(amount(fg, PRESS))));
    set("dynamicsTiltHue", r(pct("pc_tilt_hue")));
    set("dynamicsTiltSaturation", r(pct("pc_tilt_sat")));
    set("dynamicsTiltBrightness", r(pct("pc_tilt_bri")));
    set("dynamicsTiltSecondaryColor", r(pct("pc_tilt_sec").max(amount(fg, TILT))));
    set("dynamicsSpeedSize", r(amount(sz, SPEED)));
    set("dynamicsSpeedOpacity", r(amount(op, SPEED)));
    set("dynamicsJitterSize", r(if sz.src & RAND != 0 { sz.jitter as f64 } else { 0.0 }));
    set("dynamicsJitterOpacity", r(if op.src & RAND != 0 { op.jitter as f64 } else { 0.0 }));
    set("dynamicsPressureSize", r(amount(sz, PRESS)));
    set("dynamicsPressureOpacity", r(amount(op, PRESS)));
    set("dynamicsPressureOpacityTransfer", r(amount(fl, PRESS)));
    set("dynamicsPressureBleed", r(pct("pc_press_bleed")));
    set("dynamicsTiltSize", r(amount(sz, TILT)));
    set("dynamicsTiltOpacity", r(amount(op, TILT)));
    set("dynamicsTiltAngle", r(n("pc_tilt_angle") / 90.0));
    set("dynamicsTiltGradation", r(pct("pc_tilt_grad")));
    set("dynamicsTiltBleed", r(pct("pc_tilt_bleed")));
    set("dynamicsTiltCompression", r(if on("pc_tilt_compress") { 1.0 } else { 0.0 }));
    set("maxSize", r(pct("pc_size_max")));
    set("minSize", r(pct("pc_size_min")));
    set("maxOpacity", r(pct("pc_op_max")));
    set("minOpacity", r(pct("pc_op_min")));
    set("paintSize", r((n("size") / 1000.0).clamp(0.01, 1.0)));
    set("paintOpacity", r(pct("opacity")));
    set("smudgeOpacity", r(pct("pc_smudge")));
    set("stamp", bo(on("pc_stamp_preview")));
    set("previewSize", r(pct("pc_preview_size")));
    set("metallicAmount", r(pct("pc_metallic")));
    set("roughnessAmount", r(pct("pc_roughness")));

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
    let shape = tip.baked(b.num(PC, "angle"), b.on(PC, "flip_x"), b.on(PC, "flip_y"));
    let thumb = render(PC, b, 600, 184 * 2, &Look { main: [1.0; 3], second: [0.7; 3], bg: 3 });
    let top: Vec<u8> = thumb[..600 * 184 * 4].to_vec();
    let mut v = vec![
        ("Brush.archive".to_string(), archive(b)),
        ("Shape.png".into(), shape.png(false)),
        ("QuickLook/Thumbnail.png".into(), crate::project::png(600, 184, &top, image::ExtendedColorType::Rgba8).unwrap_or_default()),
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
