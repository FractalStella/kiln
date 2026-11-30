use super::*;
fn jetl() -> Liquid {
    let mut l = Liquid::new(vec![[-250.0, 120.0], [250.0, -100.0]], 1.0);
    l.v2.mode = Mode::Jet;
    l.recenter();
    l
}
fn pourl() -> Liquid {
    let mut l = Liquid::new(vec![[-200.0, 0.0], [200.0, 0.0]], 1.0);
    l.recenter();
    l
}
fn size(l: &Liquid) -> (f32, f32) {
    let b = bounds(l);
    ((b[2] - b[0]).ceil(), (b[3] - b[1]).ceil())
}
fn lowest(l: &Liquid, t: f32) -> f32 {
    let (w, h) = size(l);
    prims(l, t, w, h).iter().map(|p| p.b[1].max(p.a[1])).fold(f32::MIN, f32::max)
}
#[test]
fn deterministic() {
    let l = jetl();
    let (w, h) = size(&l);
    assert_eq!(prims(&l, 1.3, w, h), prims(&l, 1.3, w, h));
    let p = pourl();
    let (w, h) = size(&p);
    assert_eq!(prims(&p, 3.0, w, h), prims(&p, 3.0, w, h));
}
#[test]
fn gravity_strength_changes_pour_motion() {
    let (mut lo, mut hi) = (pourl(), pourl());
    lo.gravity = 0.3;
    hi.gravity = 3.0;
    lo.sag = 40.0;
    hi.sag = 40.0;
    let reach = |l: &Liquid| (0..120).map(|k| lowest(l, k as f32 * 0.05)).fold(f32::MIN, f32::max);
    let (w, h) = size(&lo);
    let at = |l: &Liquid, t: f32| prims(l, t, w, h).iter().map(|p| p.b[1]).fold(f32::MIN, f32::max);
    let early: f32 = (0..60).map(|k| at(&hi, 1.0 + k as f32 * 0.05) - at(&lo, 1.0 + k as f32 * 0.05)).sum();
    assert!(early > 0.0, "stronger gravity must drop further early on: {early}");
    let _ = reach;
}
#[test]
fn viscosity_resists_gravity() {
    let (mut a, mut b) = (pourl(), pourl());
    a.viscosity = 0.1;
    b.viscosity = 0.95;
    assert!(gfac(&a) > gfac(&b) * 2.0);
}
#[test]
fn gravity_direction_moves_drops_sideways_or_up() {
    let mut up = pourl();
    up.v2.gravity_dir = 90.0;
    let (w, h) = size(&up);
    let ry = h / 2.0;
    let min_y = (0..200)
        .map(|k| prims(&up, k as f32 * 0.05, w, h).iter().map(|p| p.a[1].min(p.b[1])).fold(f32::MAX, f32::min))
        .fold(f32::MAX, f32::min);
    assert!(min_y < ry - 60.0, "drips rise when gravity points up: {min_y} vs {ry}");
    let mut side = pourl();
    side.v2.gravity_dir = 0.0;
    let (w, h) = size(&side);
    let max_x =
        (0..200).map(|k| prims(&side, k as f32 * 0.05, w, h).iter().map(|p| p.b[0]).fold(f32::MIN, f32::max)).fold(f32::MIN, f32::max);
    assert!(max_x > w / 2.0 + 200.0, "{max_x}");
}
#[test]
fn jet_head_travels_from_source_to_target() {
    let l = jetl();
    let (w, h) = size(&l);
    let b = bounds(&l);
    let tx = |p: V2| [p[0] - b[0], b[3] - p[1]];
    let (s, e) = (tx(l.path[0]), tx(l.path[1]));
    let head = |t: f32| {
        let pr = prims(&l, t, w, h);
        pr.iter().filter(|p| p.kind == 0.0 && p.a == p.b && p.r0 > l.radius() * 0.4).map(|p| p.a).fold(None::<V2>, |m, p| {
            Some(match m {
                Some(q) if (q[0] - s[0]) > (p[0] - s[0]) => q,
                _ => p,
            })
        })
    };
    let (a, c) = (head(0.2).unwrap(), head(0.55).unwrap());
    let d = |p: V2, q: V2| (p[0] - q[0]).hypot(p[1] - q[1]);
    assert!(d(a, s) < d(c, s), "head advances");
    assert!(d(c, e) < d(a, e));
    assert!(prims(&l, -0.5, w, h).is_empty());
    let after = prims(&l, l.start + l.v2.jet.travel + 0.4, w, h);
    assert!(after.iter().any(|p| p.kind == 1.0), "splash droplets after impact");
}
#[test]
fn splash_droplets_fall_ballistically_and_stains_persist() {
    let mut l = jetl();
    l.v2.splat.stains = 6;
    l.v2.splat.floor = 40.0;
    l.v2.jet.pulses = true;
    l.v2.jet.rate = 0.5;
    l.v2.jet.duration = 0.4;
    l.v2.splat.puddle = 0.0;
    l.v2.splat.puddle_r = 0.0;
    l.v2.splat.puddle_drips = 0;
    let (w, h) = size(&l);
    let ti = l.start + l.v2.jet.travel;
    let n = |t: f32| prims(&l, t, w, h).iter().filter(|p| p.kind == 1.0).count();
    assert!(n(ti + 0.3) > n(ti - 0.05), "{} {}", n(ti + 0.3), n(ti - 0.05));
    let late = prims(&l, ti + 6.0, w, h);
    assert!(!late.is_empty() && late.iter().all(|p| p.kind == 0.0), "only permanent stains are left");
    let mut l2 = l.clone();
    l2.v2.splat.stains = 0;
    assert!(prims(&l2, ti + 6.0, w, h).is_empty());
}
#[test]
fn bounds_contain_everything_and_budget() {
    for l in [
        {
            let mut j = jetl();
            j.v2.splat.puddle_drips = 0;
            j
        },
        pourl(),
        {
            let mut j = jetl();
            j.v2.splat.puddle_drips = 0;
            j.v2.jet.ambient = 12.0;
            j.v2.jet.pulses = true;
            j.v2.jet.rate = 3.0;
            j
        },
    ] {
        let b = bounds(&l);
        let (w, h) = ((b[2] - b[0]).ceil(), (b[3] - b[1]).ceil());
        for k in 0..300 {
            let t = k as f32 * 0.04;
            let pr = prims(&l, t, w, h);
            assert!(pr.len() <= MAX_P);
            for p in &pr {
                for q in [p.a, p.b] {
                    let r = p.r0.max(p.r1);
                    assert!(
                        q[0] + r > -2.0 && q[0] - r < w + 2.0 && q[1] + r > -2.0 && (l.v2.mode == Mode::Pour || q[1] - r < h + 2.0),
                        "{:?} outside {w}x{h} at t={t} mode {:?}",
                        q,
                        l.v2.mode
                    );
                }
            }
        }
    }
}
#[test]
fn old_json_loads_and_presets_differ() {
    let l = pourl();
    let mut v = serde_json::to_value(&l).unwrap();
    v.as_object_mut().unwrap().remove("v2");
    let old: Liquid = serde_json::from_value(v).unwrap();
    assert_eq!(old.v2, LiquidV2::default());
    let mut seen = vec![];
    for n in PRESETS {
        let mut x = pourl();
        apply_preset(&mut x, n);
        assert!(!seen.contains(&(x.color, x.v2.look.clone())), "{n}");
        seen.push((x.color, x.v2.look.clone()));
    }
    assert_eq!(serde_json::from_str::<Liquid>(&serde_json::to_string(&jetl()).unwrap()).unwrap(), jetl());
}
#[test]
fn fuzz_presets_and_extremes_never_panic_or_nan() {
    let paths: [Vec<V2>; 3] =
        [vec![[-200.0, 60.0], [200.0, -40.0]], vec![[5.0, 5.0], [5.0, 5.0]], vec![[0.0, 0.0], [0.5, 0.0], [90.0, 80.0], [-40.0, 200.0]]];
    for mode in [Mode::Pour, Mode::Jet] {
        for name in PRESETS {
            for (pi, path) in paths.iter().enumerate() {
                for variant in 0..9u32 {
                    let mut l = Liquid::new(path.clone(), 1.0);
                    l.v2.mode = mode;
                    apply_preset(&mut l, name);
                    match variant {
                        1 => {
                            l.viscosity = 0.0;
                            l.drips = 0;
                            l.amount = 0.0;
                            l.thickness = 2.0;
                            l.grow = 0.0;
                            l.sag = 0.0;
                            l.wobble = 0.0;
                        }
                        2 => {
                            l.gravity = 0.0;
                            l.v2.splat.count = 0;
                            l.v2.splat.puddle = 0.0;
                            l.v2.splat.puddle_r = 0.0;
                            l.v2.splat.size = 0.0;
                            l.v2.jet.travel = 0.0;
                            l.v2.jet.duration = 0.0;
                        }
                        3 => {
                            l.gravity = 6.0;
                            l.viscosity = 1.0;
                            l.drip_speed = 4.0;
                            l.loop_len = 0.3;
                            l.drips = 99;
                            l.v2.stretch = 3.0;
                        }
                        4 => {
                            l.gravity = 1.0e6;
                            l.viscosity = -3.0;
                            l.drip_speed = 0.0;
                            l.loop_len = 1.0e-4;
                            l.v2.stretch = 0.0;
                            l.v2.jet.rate = 0.0;
                            l.v2.jet.pulses = true;
                        }
                        5 => {
                            l.thickness = 0.0;
                            l.v2.look.edge_soft = 0.0;
                            l.v2.look.spec_pow = 0.0;
                            l.v2.look.profile = 0.0;
                            l.v2.jet.taper = 1.0;
                            l.v2.jet.breakup = 1.0;
                            l.v2.jet.ambient = 40.0;
                        }
                        6 => {
                            l.v2.splat.count = 60;
                            l.v2.splat.stains = 30;
                            l.v2.splat.life = 4.0;
                            l.v2.splat.speed = 1200.0;
                            l.v2.splat.floor = -100.0;
                            l.v2.jet.ambient = 40.0;
                            l.v2.jet.pulses = true;
                            l.v2.jet.rate = 8.0;
                            l.v2.jet.duration = 12.0;
                        }
                        7 => {
                            l.v2.gravity_dir = 90.0;
                            l.v2.jet.arc_height = -400.0;
                            l.v2.jet.gravity_arc = false;
                        }
                        8 => {
                            l.thickness = 160.0;
                            l.amount = 2.0;
                            l.sag = 240.0;
                            l.fall = 1500.0;
                            l.v2.jet.turbulence = 2.0;
                            l.v2.jet.turb_freq = 8.0;
                        }
                        _ => {}
                    }
                    l.recenter();
                    let b = bounds(&l);
                    assert!(b.iter().all(|v| v.is_finite()), "{name} {mode:?} {pi} v{variant}: bounds {b:?}");
                    let (w, h) = (((b[2] - b[0]).ceil() as u32).clamp(8, 4096) as f32, ((b[3] - b[1]).ceil() as u32).clamp(8, 4096) as f32);
                    for k in 0..60 {
                        let t = k as f32 * 0.17 - 0.3;
                        let pr = prims(&l, t, w, h);
                        assert!(pr.len() <= MAX_P);
                        for p in &pr {
                            assert!(
                                [p.a[0], p.a[1], p.b[0], p.b[1], p.r0, p.r1, p.k].iter().all(|v| v.is_finite())
                                    && p.r0 >= 0.0
                                    && p.r1 >= 0.0,
                                "{name} {mode:?} {pi} v{variant} t={t}: {p:?}"
                            );
                        }
                        let v = pack(&l, &pr, (w, h), t, l.radius() * 0.9);
                        assert!(v.iter().all(|x| x.is_finite()) && v.len() == (HEADER_VEC4 + 2 * MAX_P) * 4);
                    }
                    let (sw, sh) = l.size();
                    let _ = crate::tabs::rig2d::liquid::pick_alpha(&l, sw.min(300), sh.min(300));
                    let _ = (l.settled_t(), preview_len(&l), arc_points(&l, 24));
                }
            }
        }
    }
}
#[test]
fn cycling_presets_styles_and_modes_on_one_liquid() {
    let mut l = pourl();
    for round in 0..3 {
        for name in PRESETS {
            for mode in [Mode::Pour, Mode::Jet] {
                l.v2.mode = mode;
                apply_preset(&mut l, name);
                l.recenter();
                sanitize(&mut l);
                for st in Style::ALL {
                    set_style(&mut l, st);
                    l.recenter();
                    let (w, h) = l.size();
                    assert!(w >= 8 && w <= 4096 && h >= 8 && h <= 4096);
                    for t in [0.0f32, 0.8, 2.5, 9.0] {
                        let pr = prims(&l, t, w as f32, h as f32);
                        let v = pack(&l, &pr, (w as f32, h as f32), t, l.radius() * 0.9);
                        assert!(v.iter().all(|x| x.is_finite()), "{name} {st:?} {mode:?} round {round}");
                    }
                }
            }
        }
    }
}
#[test]
fn every_style_has_distinct_defaults_and_roundtrips() {
    let mut seen = vec![];
    for st in Style::ALL {
        let mut l = pourl();
        set_style(&mut l, st);
        assert_eq!(l.v2.look.style, st);
        assert!(!seen.contains(&l.v2.look), "{st:?}");
        seen.push(l.v2.look.clone());
        let back: Liquid = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(back, l);
        assert_eq!(st.index() as usize, Style::ALL.iter().position(|s| *s == st).unwrap());
    }
}
#[test]
fn old_look_json_without_style_or_glow_fields_loads() {
    let l = pourl();
    let mut v = serde_json::to_value(&l).unwrap();
    let look = v["v2"]["look"].as_object_mut().unwrap();
    for k in [
        "style",
        "glow_follow",
        "glow_radius",
        "glow_falloff",
        "glow_blend",
        "shadow",
        "sheen",
        "env",
        "wrap",
        "meniscus",
        "bands",
        "bulge",
        "shine",
        "grain",
    ] {
        look.remove(k);
    }
    let old: Liquid = serde_json::from_value(v).unwrap();
    assert_eq!(old.v2.look.style, Style::Gel);
    assert_eq!(old.v2.look.glow_blend, GlowBlend::Add);
    assert!(old.v2.look.glow_radius > 0.0);
}
#[test]
fn glow_colour_follows_liquid_or_custom() {
    let mut l = pourl();
    l.color = [0.1, 0.2, 0.3];
    l.v2.look.glow = 1.0;
    l.v2.look.glow_col = [0.9, 0.8, 0.7];
    let col = |l: &Liquid| {
        let v = pack(l, &[], (10.0, 10.0), 0.0, 5.0);
        [v[6 * 4], v[6 * 4 + 1], v[6 * 4 + 2], v[6 * 4 + 3]]
    };
    assert_eq!(col(&l), [0.9, 0.8, 0.7, 1.0]);
    l.v2.look.glow_follow = true;
    assert_eq!(col(&l), [0.1, 0.2, 0.3, 1.0]);
    let b0 = bounds(&l);
    l.v2.look.glow = 0.0;
    let b1 = bounds(&l);
    assert!(b0[2] - b0[0] > b1[2] - b1[0], "glow enlarges the texture bounds");
}
#[test]
fn sanitize_clamps_garbage() {
    let mut l = pourl();
    l.viscosity = f32::NAN;
    l.thickness = -5.0;
    l.gravity = f32::INFINITY;
    l.drips = 9999;
    l.v2.look.spec_pow = 0.0;
    l.v2.look.glow_radius = 1.0e9;
    l.v2.splat.count = 1000;
    l.v2.jet.rate = 0.0;
    l.loop_len = 1.0e-6;
    l.path.push([f32::NAN, 1.0]);
    sanitize(&mut l);
    assert!(
        l.viscosity.is_finite()
            && l.thickness >= 1.0
            && l.gravity <= 6.0
            && l.drips <= 24
            && l.v2.look.spec_pow >= 2.0
            && l.v2.look.glow_radius <= 400.0
            && l.v2.splat.count <= 60
            && l.v2.jet.rate >= 0.05
            && l.loop_len >= 0.2
            && l.path.len() == 2
    );
}
#[test]
fn pack_layout() {
    let l = pourl();
    let v = pack(&l, &[], (10.0, 10.0), 0.0, 5.0);
    assert_eq!(v.len(), (HEADER_VEC4 + 2 * MAX_P) * 4);
    assert_eq!(v[3 * 4 + 3], l.gloss);
}
