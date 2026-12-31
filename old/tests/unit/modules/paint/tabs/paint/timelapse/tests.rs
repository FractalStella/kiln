use super::*;

#[test]
fn frame_size_scales_small_up_by_whole_numbers_and_big_down() {
    assert_eq!(frame_size(32, 16), (512, 256));
    assert_eq!(frame_size(100, 100), (500, 500));
    assert_eq!(frame_size(2048, 1024), (512, 256));
    assert_eq!(frame_size(512, 512), (512, 512));
    let (w, h) = frame_size(4000, 3);
    assert_eq!(w, 512);
    assert!(h >= 1);
}

#[test]
fn fit_repeats_pixels_when_enlarging() {
    let px = [255, 0, 0, 255, 0, 0, 255, 255];
    let out = fit(2, 1, &px, 4, 2);
    assert_eq!(&out[0..4], &[255, 0, 0, 255]);
    assert_eq!(&out[4..8], &[255, 0, 0, 255]);
    assert_eq!(&out[8..12], &[0, 0, 255, 255]);
    assert_eq!(&out[16..20], &[255, 0, 0, 255]);
}

#[test]
fn fit_averages_by_alpha_when_shrinking() {
    let px = [200, 100, 0, 255, 0, 0, 0, 0];
    let out = fit(2, 1, &px, 1, 1);
    assert_eq!(&out[0..3], &[200, 100, 0]);
    assert_eq!(out[3], 127);
}

#[test]
fn fit_centres_another_shape_on_clear() {
    let px = vec![255u8; 4 * 4 * 4];
    let out = fit(4, 4, &px, 8, 4);
    assert_eq!(out[3], 0);
    let mid = (2 * 8 + 4) * 4;
    assert_eq!(out[mid + 3], 255);
}

#[test]
fn thin_keeps_first_and_last() {
    let mut v: Vec<u32> = (0..6).collect();
    thin(&mut v);
    assert_eq!(v, vec![0, 2, 4, 5]);
    let mut v: Vec<u32> = (0..5).collect();
    thin(&mut v);
    assert_eq!(v, vec![0, 2, 4]);
    let mut v = vec![1, 2];
    thin(&mut v);
    assert_eq!(v, vec![1, 2]);
}

#[test]
fn pick_spreads_evenly_with_ends() {
    assert_eq!(pick(3, 10), vec![0, 1, 2]);
    let p = pick(1000, 300);
    assert_eq!(p.len(), 300);
    assert_eq!(p[0], 0);
    assert_eq!(*p.last().unwrap(), 999);
    assert!(p.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn push_skips_repeats_and_stays_bounded() {
    let mut r = Rec::default();
    assert!(r.push(vec![1]));
    assert!(!r.push(vec![1]));
    for k in 0..(MAX_FRAMES as u32 + 10) {
        r.push(k.to_le_bytes().to_vec());
    }
    assert!(r.frames.len() <= MAX_FRAMES);
    assert_eq!(***r.frames.last().unwrap(), (MAX_FRAMES as u32 + 9).to_le_bytes());
}

#[test]
fn capture_sets_size_and_clip_holds_the_end() {
    let mut r = Rec::default();
    assert!(capture(&mut r, 8, 8, &vec![255u8; 8 * 8 * 4]));
    assert_eq!((r.w, r.h), (512, 512));
    assert!(capture(&mut r, 8, 8, &vec![0u8; 8 * 8 * 4]));
    assert!(!capture(&mut r, 8, 8, &vec![0u8; 8 * 8 * 4]));
    let c = clip(&r.frames, r.w, r.h, false).unwrap();
    assert_eq!(c.frames.len(), 2 + (HOLD_SECS * FPS) as usize);
    assert_eq!(c.frames[0].len(), 512 * 512 * 4);
    assert!(clip(&[], 4, 4, false).is_err());
}

#[test]
fn length_counts_the_hold() {
    assert_eq!(length_secs(0, false), 0.0);
    assert_eq!(length_secs(30, false), 1.0 + HOLD_SECS);
    assert_eq!(length_secs(900, true), SHORT_FRAMES as f32 / FPS + HOLD_SECS);
}

#[test]
fn after_thinning_fewer_changes_make_frames_so_the_speed_stays_even() {
    let mut r = Rec::default();
    assert!((0..3).all(|_| r.due()), "every change at first");
    for k in 0..=MAX_FRAMES as u32 {
        r.push(k.to_le_bytes().to_vec());
    }
    assert_eq!(r.every, 2, "the frames were thinned to every other change");
    assert_eq!((0..4).filter(|_| r.due()).count(), 2, "so from now on every other change makes one");
}

#[test]
fn a_frame_made_on_a_worker_is_added_once_done() {
    let mut r = Rec::default();
    r.capture_later(8, 8, std::sync::Arc::new(vec![255u8; 8 * 8 * 4]));
    for _ in 0..500 {
        if r.take_made() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(r.frames.len(), 1);
    assert_eq!((r.w, r.h), (512, 512));
}

/// Adds the picture as a frame at once (`capture_later` without the worker); the first frame sets the size.
fn capture(r: &mut Rec, cw: u32, ch: u32, rgba: &[u8]) -> bool {
    r.size_for(cw, ch);
    frame_png(cw, ch, rgba, r.w, r.h).is_some_and(|png| r.push(png))
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_canvas_settings() {
    crate::test_support::shots::window("paint_canvas_settings", |gpu, rs| {
        let (mut paint, mut shared) = (Paint::new(gpu, rs), crate::modules::Shared::default());
        let mut cx = TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 };
        let id = paint.add_tex(&mut cx, "Rooftop portrait", 256, 256, vec![200; 256 * 256 * 4]);
        let mut rec = Rec { on: true, ..Rec::default() };
        for shade in [40, 110, 180] {
            capture(&mut rec, 256, 256, &[shade, 90, 60, 255].repeat(256 * 256));
        }
        paint.lapse.timelapse.insert(id, rec);
        paint.open_canvas_settings();
        move |ui, gpu, rs| paint.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 })
    });
}
