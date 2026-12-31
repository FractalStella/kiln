use super::blend_test::{composite, test_gpu};
use super::*;
use crate::gfx::rig2d::model::Blend;

const N: u32 = 64;
const BGC: [u8; 3] = [40, 160, 90];
const AC: [u8; 3] = [220, 60, 30];
const BC: [u8; 3] = [30, 80, 230];
const A_R: [f32; 4] = [4.0, 4.0, 40.0, 40.0];
const B_R: [f32; 4] = [24.0, 24.0, 60.0, 60.0];

struct Fix {
    bg: GpuTex,
    a: GpuTex,
    b: GpuTex,
    geo: LayerGeo,
    geo_a: LayerGeo,
    geo_b: LayerGeo,
}
fn fix(g: &Gpu) -> Fix {
    let solid = |c: [u8; 3], w: u32, h: u32| GpuTex::rgba8(g, w, h, &[c[0], c[1], c[2], 255].repeat((w * h) as usize));
    Fix {
        bg: solid(BGC, N, N),
        a: solid(AC, 36, 36),
        b: solid(BC, 36, 36),
        geo: LayerGeo::new(g, 1, 1),
        geo_a: LayerGeo::new(g, 1, 1),
        geo_b: LayerGeo::new(g, 1, 1),
    }
}
fn rect<'a>(f: &'a Fix, t: &'a GpuTex, r: [f32; 4], blend: Blend) -> DrawLayer<'a> {
    DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        grp: 0,
        color: t,
        geo: if std::ptr::eq(t, &f.a) {
            &f.geo_a
        } else if std::ptr::eq(t, &f.b) {
            &f.geo_b
        } else {
            &f.geo
        },
        positions: vec![[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]],
        src: [r[0], r[1], r[2] - r[0], r[3] - r[1]],
        opacity: 1.0,
        blend,
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: vec![],
        fx: None,
    }
}
fn marker<'a>(f: &'a Fix, begin: bool, opacity: f32, blend: Blend) -> DrawLayer<'a> {
    DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        grp: if begin { GRP_BEGIN } else { GRP_END },
        color: &f.a,
        geo: &f.geo,
        positions: vec![],
        src: [0.0; 4],
        opacity,
        blend,
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: vec![],
        fx: None,
    }
}
fn inside(r: [f32; 4], x: u32, y: u32) -> bool {
    (x as f32) >= r[0] && (x as f32) < r[2] && (y as f32) >= r[1] && (y as f32) < r[3]
}
fn f(c: [u8; 3]) -> [f64; 3] {
    [c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0]
}
fn check(px: &[u8], what: &str, want: &dyn Fn(bool, bool) -> [f64; 3]) {
    for y in 0..N {
        for x in 0..N {
            let (ia, ib) = (inside(A_R, x, y), inside(B_R, x, y));
            let w = want(ia, ib);
            let i = ((y * N + x) * 4) as usize;
            for k in 0..3 {
                let got = px[i + k] as f64 / 255.0;
                assert!((got - w[k]).abs() < 0.02, "{what}: px ({x},{y}) in A={ia} in B={ib} ch{k}: got {got:.3} want {:.3}", w[k]);
            }
            assert_eq!(px[i + 3], 255);
        }
    }
}
fn run(c: &mut Compositor, list: &[DrawLayer]) -> Vec<u8> {
    c.compose(list, [0.0; 3], true);
    c.read_display()
}

#[test]
fn isolated_half_opacity_group_does_not_stack_its_children() {
    let Some(g) = test_gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut c = Compositor::new(&g);
    c.resize(N, N);
    let fx = fix(&g);
    let bgl = || rect(&fx, &fx.bg, [0.0, 0.0, N as f32, N as f32], Blend::Normal);
    let px = run(
        &mut c,
        &[
            bgl(),
            marker(&fx, true, 0.5, Blend::Normal),
            rect(&fx, &fx.a, A_R, Blend::Normal),
            rect(&fx, &fx.b, B_R, Blend::Normal),
            marker(&fx, false, 1.0, Blend::Normal),
        ],
    );
    let mix = |s: [u8; 3]| {
        let (b, s) = (f(BGC), f(s));
        [0.5 * s[0] + 0.5 * b[0], 0.5 * s[1] + 0.5 * b[1], 0.5 * s[2] + 0.5 * b[2]]
    };
    check(&px, "isolated 50%", &|ia, ib| {
        if ib {
            mix(BC)
        } else if ia {
            mix(AC)
        } else {
            f(BGC)
        }
    });
    let flat = run(
        &mut c,
        &[
            bgl(),
            {
                let mut l = rect(&fx, &fx.a, A_R, Blend::Normal);
                l.opacity = 0.5;
                l
            },
            {
                let mut l = rect(&fx, &fx.b, B_R, Blend::Normal);
                l.opacity = 0.5;
                l
            },
        ],
    );
    let i = ((30 * N + 30) * 4) as usize;
    assert!((flat[i] as i32 - px[i] as i32).abs() > 20, "flat and isolated should differ in the overlap");
    let again = run(
        &mut c,
        &[
            bgl(),
            marker(&fx, true, 0.5, Blend::Normal),
            rect(&fx, &fx.a, A_R, Blend::Normal),
            rect(&fx, &fx.b, B_R, Blend::Normal),
            marker(&fx, false, 1.0, Blend::Normal),
        ],
    );
    assert_eq!(again, px);
}

#[test]
fn group_blend_modes_apply_to_the_group_result() {
    let Some(g) = test_gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut c = Compositor::new(&g);
    c.resize(N, N);
    let fx = fix(&g);
    for mode in [Blend::HardLight, Blend::Multiply, Blend::Screen, Blend::SoftLight] {
        let bgl = rect(&fx, &fx.bg, [0.0, 0.0, N as f32, N as f32], Blend::Normal);
        let px = run(
            &mut c,
            &[
                bgl,
                marker(&fx, true, 0.7, mode),
                rect(&fx, &fx.a, A_R, Blend::Normal),
                rect(&fx, &fx.b, B_R, Blend::Normal),
                marker(&fx, false, 1.0, Blend::Normal),
            ],
        );
        let blend = |s: [u8; 3]| {
            let r = composite(mode, f(BGC), 1.0, f(s), 0.7);
            [r[0], r[1], r[2]]
        };
        check(&px, &format!("{mode:?} group"), &|ia, ib| {
            if ib {
                blend(BC)
            } else if ia {
                blend(AC)
            } else {
                f(BGC)
            }
        });
    }
}

#[test]
fn children_blend_modes_only_see_the_group_and_nested_groups_work() {
    let Some(g) = test_gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut c = Compositor::new(&g);
    c.resize(N, N);
    let fx = fix(&g);
    let bgl = || rect(&fx, &fx.bg, [0.0, 0.0, N as f32, N as f32], Blend::Normal);
    let px = run(
        &mut c,
        &[
            bgl(),
            marker(&fx, true, 1.0, Blend::Normal),
            rect(&fx, &fx.a, A_R, Blend::Normal),
            rect(&fx, &fx.b, B_R, Blend::Multiply),
            marker(&fx, false, 1.0, Blend::Normal),
        ],
    );
    check(&px, "multiply child", &|ia, ib| {
        let (a, b) = (f(AC), f(BC));
        if ia && ib {
            [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
        } else if ib {
            b
        } else if ia {
            a
        } else {
            f(BGC)
        }
    });
    let nested = run(
        &mut c,
        &[
            bgl(),
            marker(&fx, true, 0.5, Blend::Normal),
            marker(&fx, true, 1.0, Blend::Normal),
            rect(&fx, &fx.a, A_R, Blend::Normal),
            rect(&fx, &fx.b, B_R, Blend::Normal),
            marker(&fx, false, 1.0, Blend::Normal),
            marker(&fx, false, 1.0, Blend::Normal),
        ],
    );
    let flat = run(
        &mut c,
        &[
            bgl(),
            marker(&fx, true, 0.5, Blend::Normal),
            rect(&fx, &fx.a, A_R, Blend::Normal),
            rect(&fx, &fx.b, B_R, Blend::Normal),
            marker(&fx, false, 1.0, Blend::Normal),
        ],
    );
    assert_eq!(nested, flat);
    let empty = run(
        &mut c,
        &[bgl(), marker(&fx, true, 0.5, Blend::Normal), marker(&fx, false, 1.0, Blend::Normal), rect(&fx, &fx.a, A_R, Blend::Normal)],
    );
    check(&empty, "empty group", &|ia, _| if ia { f(AC) } else { f(BGC) });
}
