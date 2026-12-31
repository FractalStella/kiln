use super::super::layers::{BlendSpace, MODES, Stack};
use super::*;

const W: i32 = 64;
const H: i32 = 48;

fn gpu() -> Option<Gpu> {
    let g = crate::gfx::gpu::blend_test::test_gpu();
    if g.is_none() {
        eprintln!("no GPU adapter: skipped");
    }
    g
}

/// A layer's pixels: colours that change across the canvas, with clear, see-through and solid parts.
fn pattern(seed: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((W * H * 4) as usize);
    for y in 0..H as u32 {
        for x in 0..W as u32 {
            let h = (x * 7 + y * 13 + seed * 31).wrapping_mul(2654435761) >> 8;
            let a = match (x / 8 + y / 8 + seed) % 4 {
                0 => 0,
                1 => 255,
                _ => (h % 256) as u8,
            };
            px.extend_from_slice(&[(h % 251) as u8, ((h >> 8) % 241) as u8, ((x * 4 + seed * 50) % 256) as u8, a]);
        }
    }
    px
}

fn find(stack: &Stack, uid: u32) -> usize {
    stack.list.iter().position(|l| l.uid == uid).unwrap()
}

/// Several blend modes, a folder with its own mode and opacity, a clipped layer, a mask, a layer colour, an effect
/// and Dissolve, as the GPU test compares them. Only modes that change smoothly with what is under them: the CPU
/// rounds every layer to 8 bits and the GPU does not, and Colour burn, Divide or Darker colour can turn that one
/// step into a big one; `every_mode_matches_over_one_layer` checks those over an exact picture.
fn mixed_stack() -> (Stack, PixBuf) {
    mixed_stack_in(BlendSpace::Gamma)
}

fn mixed_stack_in(space: BlendSpace) -> (Stack, PixBuf) {
    let mut live = PixBuf::new(W, H, pattern(0).iter().enumerate().map(|(i, v)| if i % 4 == 3 { 255 } else { *v }).collect());
    let mut s = Stack::default();
    s.blend = space;
    let add = |s: &mut Stack, live: &mut PixBuf, seed: u32, mode: &str, opacity: f32| {
        s.add(live, Some(pattern(seed)), None);
        let k = s.active;
        s.list[k].mode = MODES.iter().position(|m| *m == mode).unwrap() as u8;
        s.list[k].opacity = opacity;
        s.list[k].uid
    };
    add(&mut s, &mut live, 1, "Multiply", 0.7);
    add(&mut s, &mut live, 2, "Screen", 1.0);
    let values: Vec<u8> = (0..W * H).map(|i| ((i % W) * 4) as u8).collect();
    s.add_mask(&mut live, Some(values));
    s.edit_mask(&mut live, false);
    // The clip base at full opacity: a base opacity below 1 is right on its own (`a_clipped_layer_takes_its_base_opacity`)
    // but its one rounding step gets doubled by the Linear burn, Hard light and Linear light above, past 2.
    let tinted = add(&mut s, &mut live, 3, "Overlay", 1.0);
    let k = find(&s, tinted);
    s.list[k].tint_on = true;
    s.list[k].tint = [200, 60, 30];
    let clipped = add(&mut s, &mut live, 4, "Normal", 0.8);
    let k = find(&s, clipped);
    s.list[k].clipped = true;
    s.add_folder(&mut live);
    let folder = s.list[s.active].uid;
    add(&mut s, &mut live, 5, "Difference", 1.0);
    add(&mut s, &mut live, 6, "Dissolve", 0.6);
    add(&mut s, &mut live, 7, "Linear burn", 1.0);
    let k = find(&s, folder);
    s.list[k].mode = MODES.iter().position(|m| *m == "Soft light").unwrap() as u8;
    s.list[k].opacity = 0.75;
    s.list[k].open = false;
    s.switch(&mut live, k);
    // Not Hue: over a nearly clear part the shadow makes a nearly grey colour, whose hue the CPU's 8-bit rounding
    // and the GPU's finer numbers pick differently (see docs/modules/Paint.md, GPU drawing).
    let shadowed = add(&mut s, &mut live, 8, "Hard light", 1.0);
    let k = find(&s, shadowed);
    s.list[k].effects.shadow.on = true;
    add(&mut s, &mut live, 9, "Linear light", 0.5);
    add(&mut s, &mut live, 10, "Lighten", 1.0);
    add(&mut s, &mut live, 11, "Hue", 0.8);
    (s, live)
}

/// The GPU picture (premultiplied) against the CPU's `flat` (straight), as the worst difference per channel:
/// alpha and premultiplied colour everywhere, straight colour where the pixel is mostly solid (8-bit premultiplied
/// colour cannot say a faint pixel's colour any closer).
fn worst_difference(gpu: &[u8], cpu: &[u8]) -> (i32, i32, i32) {
    let (mut alpha, mut premul, mut straight) = (0, 0, 0);
    for (g, c) in gpu.chunks_exact(4).zip(cpu.chunks_exact(4)) {
        let a = c[3] as i32;
        alpha = alpha.max((g[3] as i32 - a).abs());
        for k in 0..3 {
            premul = premul.max((g[k] as i32 - (c[k] as i32 * a + 127) / 255).abs());
            if a >= 64 && g[3] > 0 {
                let s = (g[k] as i32 * 255 + g[3] as i32 / 2) / g[3] as i32;
                straight = straight.max((s - c[k] as i32).abs());
            }
        }
    }
    (alpha, premul, straight)
}

#[test]
fn gpu_picture_matches_cpu() {
    let Some(g) = gpu() else { return };
    let (mut s, mut live) = mixed_stack();
    let plan = s.draw_plan(&live).expect("every part of this stack draws on the GPU");
    assert!(plan.iter().any(|p| matches!(p, PlanStep::Draw(d) if d.clip.is_some())), "a clipped layer");
    assert!(plan.iter().any(|p| matches!(p, PlanStep::Draw(d) if d.picture == Picture::Effects)), "an effect");
    let mut gs = GpuStack::new(&g);
    assert!(gs.sync(&mut s, &mut live));
    let cpu = s.flat(&live);
    let (alpha, premul, straight) = worst_difference(&gs.read(), &cpu);
    eprintln!("worst difference: alpha {alpha}, premultiplied colour {premul}, straight colour {straight}");
    assert!(alpha <= 2 && premul <= 2 && straight <= 2, "alpha {alpha}, premultiplied {premul}, straight {straight}");
}

/// Linear-light blending (the default for new canvases) draws on the GPU too, and matches the CPU as closely as the
/// gamma path does: the CPU keeps unrounded working values between layers, as the GPU's float stage does.
#[test]
fn linear_gpu_picture_matches_cpu_within_rounding() {
    let Some(g) = gpu() else { return };
    let (mut s, mut live) = mixed_stack_in(BlendSpace::Linear);
    let mut gs = GpuStack::new(&g);
    assert!(gs.sync(&mut s, &mut live));
    let (alpha, premul, straight) = worst_difference(&gs.read(), &s.flat(&live));
    assert!(alpha <= 2 && premul <= 2 && straight <= 2, "alpha {alpha}, premultiplied {premul}, straight {straight}");
}

/// A wiggly layer is bent on the GPU without copying a pixel, and about as the files bend it: the GPU's cells are two
/// triangles each and the files mix all four corners, so edges may differ a little.
#[test]
fn a_wiggly_layer_moves_without_copying_and_looks_like_its_file() {
    let Some(g) = gpu() else { return };
    let mut live = PixBuf::new(W, H, vec![0; (W * H * 4) as usize]);
    let mut s = Stack::default();
    let ink: Vec<u8> = (0..W * H).flat_map(|i| if (16..32).contains(&(i / W)) { [200, 30, 10, 255] } else { [0; 4] }).collect();
    s.add(&mut live, Some(ink), None);
    let k = s.active;
    s.list[k].effects.wiggle = super::super::layers::Wiggle { on: true, amount: 4, size: 24 };
    let mut gs = GpuStack::new(&g);
    assert!(gs.sync(&mut s, &mut live));
    let (copied, first) = (gs.uploaded_bytes, gs.read());
    s.picture = 1;
    assert!(gs.sync(&mut s, &mut live));
    let second = gs.read();
    assert_eq!(gs.uploaded_bytes, copied, "the next copy is only drawn");
    assert_ne!(first, second);
    let files = s.animation(&live).expect("it moves").pictures;
    for (gpu, file) in [first, second].iter().zip(&files) {
        let apart: u64 = gpu.chunks_exact(4).zip(file.chunks_exact(4)).map(|(g, f)| u64::from(g[3].abs_diff(f[3]))).sum();
        assert!(apart / ((W * H) as u64) < 4, "mean alpha difference {}", apart / ((W * H) as u64));
    }
}

#[test]
fn opacity_change_and_layer_switch_upload_nothing() {
    let Some(g) = gpu() else { return };
    let (mut s, mut live) = mixed_stack();
    let mut gs = GpuStack::new(&g);
    assert!(gs.sync(&mut s, &mut live));
    let first = gs.read();
    let before = gs.uploaded_bytes;
    // What the Layers dock does for an opacity change (`touch_all`).
    s.list[1].opacity = 0.2;
    live.dirty = Some(live.full());
    live.version += 1;
    assert!(gs.sync(&mut s, &mut live));
    assert_eq!(gs.uploaded_bytes, before, "an opacity change copies no pixels");
    let changed = gs.read();
    assert_ne!(changed, first, "the picture shows the new opacity");
    let (alpha, premul, _) = worst_difference(&changed, &s.flat(&live));
    eprintln!("after the opacity change: alpha {alpha}, premultiplied colour {premul}");
    // One more than `gpu_picture_matches_cpu`: eleven layers of the CPU's 8-bit rounding add up a step further here.
    assert!(alpha <= 3 && premul <= 3, "alpha {alpha}, premultiplied {premul}");
    s.switch(&mut live, 1);
    assert!(gs.sync(&mut s, &mut live));
    assert_eq!(gs.uploaded_bytes, before, "a layer switch copies no pixels");
}

#[test]
fn a_stroke_uploads_only_its_rectangle() {
    let Some(g) = gpu() else { return };
    let (mut s, mut live) = mixed_stack();
    let mut gs = GpuStack::new(&g);
    assert!(gs.sync(&mut s, &mut live));
    s.switch(&mut live, 1);
    assert!(gs.sync(&mut s, &mut live));
    let before = gs.uploaded_bytes;
    for y in 10..14 {
        for x in 20..25 {
            live.put(x, y, [255, 0, 0, 255]);
        }
    }
    assert!(gs.sync(&mut s, &mut live));
    assert_eq!(gs.uploaded_bytes - before, 5 * 4 * 4);
    let (alpha, premul, _) = worst_difference(&gs.read(), &s.flat(&live));
    assert!(alpha <= 2 && premul <= 2);
}

#[test]
fn cpu_takes_what_the_gpu_cannot_say() {
    let (mut s, mut live) = mixed_stack();
    let folder = s.list.iter().position(|l| l.folder).unwrap();
    s.list[folder].tint_on = true;
    assert!(s.draw_plan(&live).is_none(), "a folder's colour");
    s.list[folder].tint_on = false;
    let masked = s.list.iter().position(|l| l.masked()).unwrap();
    s.switch(&mut live, masked);
    s.edit_mask(&mut live, true);
    assert!(s.draw_plan(&live).is_some(), "painting on a mask still draws on the GPU");
    s.mask_view = true;
    assert!(s.draw_plan(&live).is_none(), "the mask shown in grey");
}

#[test]
fn blend_table_follows_paint_modes() {
    for (k, name) in MODES.iter().enumerate() {
        let theirs = BLENDS[k].label().to_lowercase().replace("color", "colour");
        let ours = if *name == "Add" { "linear dodge (add)".to_string() } else { name.to_lowercase() };
        assert_eq!(theirs, ours, "mode {k}");
    }
}

#[test]
fn painting_a_layer_with_effects_copies_only_the_changed_part() {
    let Some(g) = gpu() else { return };
    let (mut s, mut live) = mixed_stack();
    let shadowed = s.list.iter().position(|l| l.effects.any()).unwrap();
    s.switch(&mut live, shadowed);
    let mut gs = GpuStack::new(&g);
    assert!(gs.sync(&mut s, &mut live));
    let before = gs.uploaded_bytes;
    for y in 20..23 {
        for x in 30..34 {
            live.put(x, y, [0, 200, 255, 255]);
        }
    }
    let grown = s.fx_area(Rect::new(30, 20, 4, 3)).clip(W, H);
    assert!(gs.sync(&mut s, &mut live));
    assert_eq!(gs.uploaded_bytes - before, (4 * 3 * 4 + grown.w * grown.h * 4) as u64, "the stroke and its shadow's patch");
    let (alpha, premul, straight) = worst_difference(&gs.read(), &s.flat(&live));
    assert!(alpha <= 2 && premul <= 2 && straight <= 2, "alpha {alpha}, premultiplied {premul}, straight {straight}");
}

#[test]
fn every_mode_matches_over_one_layer() {
    let Some(g) = gpu() else { return };
    for (mode, name) in MODES.iter().enumerate() {
        let mut live = PixBuf::new(W, H, pattern(20).iter().enumerate().map(|(i, v)| if i % 4 == 3 { 255 } else { *v }).collect());
        let mut s = Stack::default();
        s.add(&mut live, Some(pattern(21)), None);
        let k = s.active;
        s.list[k].mode = mode as u8;
        s.list[k].opacity = 0.8;
        let mut gs = GpuStack::new(&g);
        assert!(gs.sync(&mut s, &mut live));
        let (alpha, premul, straight) = worst_difference(&gs.read(), &s.flat(&live));
        assert!(alpha <= 2 && premul <= 2 && straight <= 2, "{name}: alpha {alpha}, premultiplied {premul}, straight {straight}");
    }
}

/// A CPU frame (a fallback) patches the current layer's effects picture without changing its serial; when the GPU
/// next draws, another layer is current, and it must still copy the patched part.
#[test]
fn effects_patched_on_a_cpu_frame_reach_the_gpu() {
    let Some(g) = gpu() else { return };
    let (mut s, mut live) = mixed_stack();
    let shadowed = s.list.iter().position(|l| l.effects.any()).unwrap();
    s.switch(&mut live, shadowed);
    let mut gs = GpuStack::new(&g);
    assert!(gs.sync(&mut s, &mut live));
    for y in 20..23 {
        for x in 30..34 {
            live.put(x, y, [0, 200, 255, 255]);
        }
    }
    // What `Doc::refresh_view` does on a CPU frame.
    let area = s.fx_area(Rect::new(30, 20, 4, 3));
    let mut view = vec![0; live.px.len()];
    s.compose_into(&live, &mut view, area);
    let other = s.list.iter().position(|l| !l.folder && !l.effects.any()).unwrap();
    s.switch(&mut live, other);
    assert!(gs.sync(&mut s, &mut live));
    let (alpha, premul, straight) = worst_difference(&gs.read(), &s.flat(&live));
    assert!(alpha <= 2 && premul <= 2 && straight <= 2, "alpha {alpha}, premultiplied {premul}, straight {straight}");
}

#[test]
fn deep_folders_on_a_big_canvas_go_over_the_target_budget() {
    let begin = || PlanStep::Begin { opacity: 1.0, mode: 0 };
    let plan = vec![begin(), begin(), PlanStep::End, PlanStep::End, begin(), PlanStep::End];
    assert_eq!(plan_depth(&plan), 2);
    assert_eq!(plan_depth(&[]), 0);
    assert!(targets_bytes(8192, 8192, 1) <= TARGET_BUDGET, "a folder level fits on an 8192 px canvas");
    assert!(targets_bytes(8192, 8192, 2) > TARGET_BUDGET, "a second goes to the CPU");
    assert!(targets_bytes(4096, 4096, 4) <= TARGET_BUDGET);
}

#[test]
fn a_clipped_layer_takes_its_base_opacity() {
    let Some(g) = gpu() else { return };
    for (base_opacity, clip_opacity, mode) in [(0.9, 0.8, "Overlay"), (0.5, 1.0, "Normal")] {
        let mut live = PixBuf::new(W, H, pattern(0).iter().enumerate().map(|(i, v)| if i % 4 == 3 { 255 } else { *v }).collect());
        let mut s = Stack::default();
        s.blend = BlendSpace::Gamma;
        s.add(&mut live, Some(pattern(3)), None);
        let k = s.active;
        s.list[k].mode = MODES.iter().position(|m| *m == mode).unwrap() as u8;
        s.list[k].opacity = base_opacity;
        s.add(&mut live, Some(pattern(4)), None);
        let k = s.active;
        (s.list[k].opacity, s.list[k].clipped) = (clip_opacity, true);
        let plan = s.draw_plan(&live).expect("a clip over a plain layer draws on the GPU");
        assert!(
            plan.iter()
                .any(|p| matches!(p, PlanStep::Draw(d) if d.clip.is_some() && (d.opacity - base_opacity * clip_opacity).abs() < 1e-6))
        );
        let mut gs = GpuStack::new(&g);
        assert!(gs.sync(&mut s, &mut live));
        let (alpha, premul, straight) = worst_difference(&gs.read(), &s.flat(&live));
        assert!(
            alpha <= 2 && premul <= 2 && straight <= 2,
            "{mode} base {base_opacity}: alpha {alpha}, premultiplied {premul}, straight {straight}"
        );
    }
}

/// Each kind of correction over the same picture, with a mask, an opacity and a blend mode, in both blending spaces.
/// The GPU corrects a premultiplied 8-bit colour, which is coarse where the picture is faint: there only what shows
/// (the premultiplied colour) is compared, and the straight colour on a solid picture.
#[test]
fn corrections_match_the_cpu() {
    use super::super::adjust::{CORRECTIONS, Kind, Params};
    use super::super::layers::Correction;
    let Some(g) = gpu() else { return };
    let mut p = Params {
        hsbc: [70.0, 30.0, -8.0, 20.0],
        balance: [[40.0, -20.0, 0.0], [0.0, 60.0, -30.0], [-50.0, 0.0, 20.0]],
        hues: [[30.0, 20.0, 10.0], [0.0, -50.0, 0.0], [-60.0, 0.0, 20.0], [0.0; 3], [10.0, 40.0, -30.0], [0.0, 0.0, 15.0]],
        ..Params::default()
    };
    p.levels[0] = [20.0, 1.4, 230.0, 10.0, 250.0];
    p.curves[2].insert(1, [90.0, 140.0]);
    let colorize = Params { colorize: true, ..p.clone() };
    for space in [BlendSpace::Gamma, BlendSpace::Linear] {
        let kinds = CORRECTIONS.into_iter().map(|k| (k, &p)).chain([(Kind::HueSat, &colorize)]);
        for ((kind, params), solid) in kinds.flat_map(|k| [(k, true), (k, false)]) {
            // These turn one step of rounding under them into a jump, which linear light or a faint pixel can bring.
            if matches!(kind, Kind::Threshold | Kind::Posterize) && (space == BlendSpace::Linear || !solid) {
                continue;
            }
            let mut px = pattern(3);
            if solid {
                px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            }
            let mut live = PixBuf::new(W, H, px);
            let mut s = Stack::default();
            s.blend = space;
            s.add_correction(&mut live, Correction::new(kind, params).unwrap());
            let values: Vec<u8> = (0..W * H).map(|i| ((i % W) * 4) as u8).collect();
            s.add_mask(&mut live, Some(values));
            s.edit_mask(&mut live, false);
            for (mode, opacity) in [(0, 1.0), (1, 0.6)] {
                let k = s.active;
                (s.list[k].mode, s.list[k].opacity) = (mode, opacity);
                let mut gs = GpuStack::new(&g);
                assert!(gs.sync(&mut s, &mut live), "{kind:?} needs no CPU");
                let (alpha, premul, straight) = worst_difference(&gs.read(), &s.flat(&live));
                let what =
                    format!("{kind:?} {space:?} mode {mode} solid {solid}: alpha {alpha}, premultiplied {premul}, straight {straight}");
                assert!(alpha <= 2 && premul <= 2 && (straight <= 2 || !solid), "{what}");
            }
        }
    }
}
