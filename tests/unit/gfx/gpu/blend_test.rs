use super::*;
use crate::gfx::rig2d::model::Blend;

pub(crate) fn test_gpu() -> Option<Gpu> {
    static G: std::sync::OnceLock<Option<Gpu>> = std::sync::OnceLock::new();
    crate::test_support::gpu::take_gpu_turn();
    G.get_or_init(new_test_gpu).clone()
}
fn new_test_gpu() -> Option<Gpu> {
    let instance = crate::test_support::gpu::instance();
    let adapter = block(instance.request_adapter(&Default::default())).ok()?;
    let (device, queue) = block(adapter.request_device(&Default::default())).ok()?;
    Some(Gpu { device, queue })
}
fn block<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VT)
    }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) };
    let mut cx = Context::from_waker(&waker);
    let mut f = Box::pin(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

fn screen(b: f64, s: f64) -> f64 {
    b + s - b * s
}
fn hard_light(b: f64, s: f64) -> f64 {
    if s <= 0.5 { b * 2.0 * s } else { screen(b, 2.0 * s - 1.0) }
}
fn soft_light(b: f64, s: f64) -> f64 {
    if s <= 0.5 {
        b - (1.0 - 2.0 * s) * b * (1.0 - b)
    } else {
        let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() };
        b + (2.0 * s - 1.0) * (d - b)
    }
}
fn dodge(b: f64, s: f64) -> f64 {
    if b == 0.0 {
        0.0
    } else if s >= 1.0 {
        1.0
    } else {
        (b / (1.0 - s)).min(1.0)
    }
}
fn burn(b: f64, s: f64) -> f64 {
    if b >= 1.0 {
        1.0
    } else if s <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - b) / s).min(1.0)
    }
}
pub fn reference(mode: Blend, b: f64, s: f64) -> f64 {
    match mode {
        Blend::Normal => s,
        Blend::Multiply => b * s,
        Blend::Screen => screen(b, s),
        Blend::Overlay => hard_light(s, b),
        Blend::SoftLight => soft_light(b, s),
        Blend::HardLight => hard_light(b, s),
        Blend::ColorDodge => dodge(b, s),
        Blend::ColorBurn => burn(b, s),
        Blend::LinearDodge => (b + s).min(1.0),
        Blend::LinearBurn => (b + s - 1.0).max(0.0),
        Blend::Darken => b.min(s),
        Blend::Lighten => b.max(s),
        Blend::Difference => (b - s).abs(),
        Blend::Exclusion => b + s - 2.0 * b * s,
        Blend::Subtract => (b - s).max(0.0),
        Blend::Divide => {
            if s <= 0.0 {
                if b <= 0.0 { 0.0 } else { 1.0 }
            } else {
                (b / s).min(1.0)
            }
        }
        Blend::VividLight => {
            if s < 0.5 {
                burn(b, 2.0 * s)
            } else {
                dodge(b, 2.0 * (s - 0.5))
            }
        }
        Blend::LinearLight => (b + 2.0 * s - 1.0).clamp(0.0, 1.0),
        Blend::PinLight => {
            if s < 0.5 {
                b.min(2.0 * s)
            } else {
                b.max(2.0 * s - 1.0)
            }
        }
        Blend::HardMix => {
            if b + s >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        Blend::Dissolve => unreachable!("random per pixel"),
        Blend::Hue | Blend::Saturation | Blend::Color | Blend::Luminosity | Blend::DarkerColor | Blend::LighterColor => {
            unreachable!("not per channel: see blend3")
        }
    }
}
fn lum(c: [f64; 3]) -> f64 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}
fn sat(c: [f64; 3]) -> f64 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}
fn clip_colour(c: [f64; 3]) -> [f64; 3] {
    let (l, n, x) = (lum(c), c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    let mut o = c;
    if n < 0.0 {
        o = o.map(|v| l + (v - l) * l / (l - n).max(1e-6));
    }
    if x > 1.0 {
        o = o.map(|v| l + (v - l) * (1.0 - l) / (x - l).max(1e-6));
    }
    o
}
fn set_lum(c: [f64; 3], l: f64) -> [f64; 3] {
    let d = l - lum(c);
    clip_colour(c.map(|v| v + d))
}
fn set_sat(c: [f64; 3], s: f64) -> [f64; 3] {
    let (mn, mx) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    if mx <= mn { [0.0; 3] } else { c.map(|v| (v - mn) * s / (mx - mn)) }
}
pub fn blend3(mode: Blend, cb: [f64; 3], cs: [f64; 3]) -> [f64; 3] {
    match mode {
        Blend::Hue => set_lum(set_sat(cs, sat(cb)), lum(cb)),
        Blend::Saturation => set_lum(set_sat(cb, sat(cs)), lum(cb)),
        Blend::Color => set_lum(cs, lum(cb)),
        Blend::Luminosity => set_lum(cb, lum(cs)),
        Blend::DarkerColor => {
            if lum(cs) < lum(cb) {
                cs
            } else {
                cb
            }
        }
        Blend::LighterColor => {
            if lum(cs) > lum(cb) {
                cs
            } else {
                cb
            }
        }
        Blend::Dissolve => cs,
        _ => [0, 1, 2].map(|k| reference(mode, cb[k], cs[k])),
    }
}
pub fn composite(mode: Blend, cb: [f64; 3], ab: f64, cs: [f64; 3], a: f64) -> [f64; 4] {
    let mut out = [0.0; 4];
    let bl3 = blend3(mode, cb, cs);
    for k in 0..3 {
        let bl = bl3[k];
        let c2 = (1.0 - ab) * cs[k] + ab * bl;
        out[k] = a * c2 + (1.0 - a) * ab * cb[k];
    }
    out[3] = a + ab * (1.0 - a);
    out
}

const N: u32 = 64;
fn q(v: f64) -> f64 {
    (v * 255.0).round() / 255.0
}
fn ramp_b(x: u32) -> [f64; 3] {
    let t = x as f64 / (N - 1) as f64;
    [q(t), q(1.0 - t), q(((t * 3.0) % 1.0).abs())]
}
fn ramp_s(y: u32) -> [f64; 3] {
    let t = y as f64 / (N - 1) as f64;
    [q(((t * 2.0) + 0.13) % 1.0), q(t), q(1.0 - t)]
}

fn run(g: &Gpu, comp: &mut Compositor, mode: Blend, ab: f64, a: f64) -> Vec<u8> {
    let (w, h) = (N, N);
    let bpx: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let c = ramp_b(i % w);
            [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (ab * 255.0).round() as u8]
        })
        .collect();
    let spx: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let c = ramp_s(i / w);
            [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (a * 255.0).round() as u8]
        })
        .collect();
    let (bt, st) = (GpuTex::rgba8(g, w, h, &bpx), GpuTex::rgba8(g, w, h, &spx));
    let geo = LayerGeo::new(g, 1, 1);
    let quad = vec![[0.0, 0.0], [w as f32, 0.0], [0.0, h as f32], [w as f32, h as f32]];
    let dl = |t: &'static GpuTex, m: Blend| DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        grp: 0,
        color: unsafe { &*(t as *const GpuTex) },
        geo: unsafe { &*(&geo as *const LayerGeo) },
        positions: quad.clone(),
        src: [0.0, 0.0, w as f32, h as f32],
        opacity: 1.0,
        blend: m,
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: vec![],
        fx: None,
    };
    let bt: &'static GpuTex = Box::leak(Box::new(bt));
    let st: &'static GpuTex = Box::leak(Box::new(st));
    comp.compose(&[dl(bt, Blend::Normal), dl(st, mode)], [0.0; 3], true);
    comp.read_display()
}

#[test]
fn every_blend_mode_matches_the_reference() {
    let Some(g) = test_gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut comp = Compositor::new(&g);
    comp.resize(N, N);
    let mut worst: Vec<(Blend, f64)> = vec![];
    for mode in Blend::ALL.into_iter().filter(|m| *m != Blend::Dissolve) {
        let mut mode_worst = 0.0f64;
        for (ab, a) in [(1.0, 1.0), (1.0, 0.6), (0.5, 1.0), (0.5, 0.6), (0.2, 0.35), (0.0, 0.8), (0.0, 1.0)] {
            let px = run(&g, &mut comp, mode, ab, a);
            let (abq, aq) = (q(ab), q(a));
            let e = 0.0007 / abq.max(0.05);
            for y in 0..N {
                for x in 0..N {
                    let (cb, cs) = (ramp_b(x), ramp_s(y));
                    let i = ((y * N + x) * 4) as usize;
                    let want = composite(mode, cb, abq, cs, aq);
                    let (mut lo, mut hi) = (want, want);
                    for d in [-e, e] {
                        let w2 = composite(mode, [cb[0] + d, cb[1] + d, cb[2] + d], abq, cs, aq);
                        for k in 0..4 {
                            lo[k] = lo[k].min(w2[k]);
                            hi[k] = hi[k].max(w2[k]);
                        }
                    }
                    for k in 0..4 {
                        let got = px[i + k] as f64 / 255.0;
                        let err = (got - want[k]).abs();
                        let out = (lo[k] - got).max(got - hi[k]).max(0.0);
                        mode_worst = mode_worst.max(out);
                        let step_ok = matches!(mode, Blend::HardMix) && near_step(cb, cs);
                        assert!(
                            out < 0.012 || step_ok,
                            "{mode:?} ab={ab} a={a} px=({x},{y}) ch{k}: got {got:.4} want {:.4} (interval {:.4}..{:.4}, err {err:.4}) cb={cb:?} cs={cs:?}",
                            want[k],
                            lo[k],
                            hi[k]
                        );
                    }
                }
            }
        }
        worst.push((mode, mode_worst));
    }
    eprintln!("worst per-channel error per mode: {worst:?}");
}
fn near_step(b: [f64; 3], s: [f64; 3]) -> bool {
    (0..3).any(|k| (b[k] + s[k] - 1.0).abs() < 0.01)
}

#[test]
fn reference_matches_known_values() {
    assert!((reference(Blend::HardLight, 0.4, 0.25) - 0.2).abs() < 1e-12);
    assert!((reference(Blend::HardLight, 0.4, 0.75) - 0.7).abs() < 1e-12);
    assert!((reference(Blend::Overlay, 0.25, 0.4) - 0.2).abs() < 1e-12);
    assert_eq!(reference(Blend::ColorDodge, 0.0, 1.0), 0.0);
    assert_eq!(reference(Blend::ColorBurn, 1.0, 0.0), 1.0);
    assert_eq!(reference(Blend::HardMix, 0.6, 0.4), 1.0);
    assert_eq!(reference(Blend::HardMix, 0.3, 0.4), 0.0);
    let c = composite(Blend::HardLight, [0.4; 3], 1.0, [0.75; 3], 0.5);
    assert!((c[0] - 0.55).abs() < 1e-12 && c[3] == 1.0);
}
