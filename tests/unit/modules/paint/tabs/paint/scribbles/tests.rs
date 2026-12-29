use super::super::layers::LayerKind;
use super::*;

/// A made-up sketch, `(w, h)` big: a figure with gaps in its lines, drawn in a few loose strokes.
fn sketch(w: i32, h: i32) -> Vec<u8> {
    let round = |cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32| -> Vec<P> {
        (0..=40).map(|i| from + (to - from) * i as f32 / 40.0).map(|a| [cx + a.cos() * rx, cy + a.sin() * ry]).collect()
    };
    let lines: Vec<Vec<P>> = vec![
        // The head, open at the neck; the fringe; two eyes.
        round(0.5, 0.27, 0.13, 0.15, 1.9, 7.5),
        vec![[0.375, 0.25], [0.44, 0.2], [0.47, 0.27], [0.52, 0.19], [0.57, 0.26], [0.625, 0.22]],
        round(0.455, 0.31, 0.012, 0.02, 0.0, 6.3),
        round(0.545, 0.31, 0.012, 0.02, 0.0, 6.3),
        // The neck, and a coat whose hem does not quite close.
        vec![[0.465, 0.415], [0.462, 0.46]],
        vec![[0.535, 0.415], [0.538, 0.46]],
        vec![[0.462, 0.46], [0.36, 0.5], [0.3, 0.72], [0.35, 0.74], [0.39, 0.6], [0.37, 0.82]],
        vec![[0.538, 0.46], [0.64, 0.5], [0.7, 0.72], [0.65, 0.74], [0.61, 0.6], [0.63, 0.82]],
        vec![[0.462, 0.46], [0.5, 0.5], [0.538, 0.46]],
        vec![[0.375, 0.82], [0.62, 0.825]],
        // Boots.
        vec![[0.42, 0.825], [0.41, 0.93], [0.38, 0.95], [0.485, 0.95], [0.49, 0.83]],
        vec![[0.51, 0.83], [0.515, 0.95], [0.62, 0.95], [0.59, 0.93], [0.58, 0.825]],
    ];
    let thick = 0.003 * w as f32;
    let mut px = vec![0u8; (w * h * 4) as usize];
    for (a, b) in lines.iter().flat_map(|l| l.windows(2)).map(|p| (p[0], p[1])) {
        let [a, b] = [a, b].map(|p| [p[0] * w as f32, p[1] * h as f32]);
        let reach = thick as i32 + 2;
        let (x0, x1) = (a[0].min(b[0]) as i32 - reach, a[0].max(b[0]) as i32 + reach);
        let (y0, y1) = (a[1].min(b[1]) as i32 - reach, a[1].max(b[1]) as i32 + reach);
        for y in y0.max(0)..y1.min(h) {
            for x in x0.max(0)..x1.min(w) {
                let near = thick + 0.5 - crate::util::geom::segment_distance([x as f32, y as f32], a, b);
                let i = ((y * w + x) * 4) as usize;
                px[i..i + 3].copy_from_slice(&[38, 32, 44]);
                px[i + 3] = px[i + 3].max((near.clamp(0.0, 1.0) * 255.0) as u8);
            }
        }
    }
    px
}

const SKIN: [u8; 3] = [236, 190, 160];
const HAIR: [u8; 3] = [120, 70, 60];
const COAT: [u8; 3] = [70, 110, 150];
const BOOTS: [u8; 3] = [110, 80, 50];

/// The colours scribbled over the sketch, by parts of its width and height.
const SCRIBBLES: [([u8; 3], &[P]); 6] = [
    (SKIN, &[[0.45, 0.36], [0.55, 0.35], [0.47, 0.38], [0.53, 0.38], [0.5, 0.44]]),
    (HAIR, &[[0.42, 0.18], [0.5, 0.15], [0.58, 0.18]]),
    (COAT, &[[0.42, 0.55], [0.58, 0.58], [0.43, 0.66], [0.57, 0.72], [0.45, 0.77]]),
    (COAT, &[[0.35, 0.6], [0.33, 0.7]]),
    (COAT, &[[0.65, 0.6], [0.67, 0.7]]),
    (BOOTS, &[[0.45, 0.87], [0.44, 0.93]]),
];

/// Draws them with the tool, as the pointer would.
fn scribble_all(paint: &mut Paint, d: &mut Doc) {
    let (w, h) = (d.buf.w as f32, d.buf.h as f32);
    paint.tool = Tool::Flats;
    for (c, path) in SCRIBBLES {
        paint.set_color(1, c);
        paint.fine = Some((path[0][0] * w, path[0][1] * h));
        paint.begin_draw(d, 0, 0, 1, false, false);
        for p in path {
            paint.scribble_follow([p[0] * w, p[1] * h]);
        }
        paint.end_draw(d);
    }
    paint.fine = None;
}

#[test]
fn settings_from_before_the_tool_open_as_they_were() {
    let o: Opts = serde_json::from_str("{}").unwrap();
    assert_eq!((o.scribble, o.show_scribbles), (Does::Colour, true));
}

#[cfg(feature = "m-engine")]
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn scribbles_become_flats_through_the_real_tab() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let id = paint.add_tex(&mut cx, "t", 400, 500, sketch(400, 500));
    let mut doc = paint.load_doc(&cx, id).unwrap();
    let d = &mut doc;
    scribble_all(&mut paint, d);
    assert_eq!(d.stack.list.len(), 2, "every scribble goes to one flats layer");
    assert_eq!(d.stack.list[d.stack.active].kind(), LayerKind::Flats);
    paint.scribbles_settle(d);
    let at = |d: &Doc, x: f32, y: f32| d.buf.get((x * 400.0) as i32, (y * 500.0) as i32);
    let solid = |c: [u8; 3]| [c[0], c[1], c[2], 255];
    assert_eq!(at(d, 0.5, 0.36), solid(SKIN));
    assert_eq!(at(d, 0.5, 0.62), solid(COAT));
    assert_eq!(at(d, 0.45, 0.9), solid(BOOTS));
    assert_eq!(at(d, 0.1, 0.5)[3], 0, "the background needs no scribble");
    // A worker does the same a moment later.
    paint.opts.scribble = Does::Rub;
    paint.fine = Some((0.45 * 400.0, 0.87 * 500.0));
    paint.begin_draw(d, 0, 0, 1, false, false);
    paint.scribble_follow([0.44 * 400.0, 0.93 * 500.0]);
    paint.end_draw(d);
    let k = d.stack.active;
    let began = Instant::now();
    while d.stack.list[k].flats_due().is_some() && began.elapsed() < Duration::from_secs(20) {
        paint.scribbles_upkeep(d);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_ne!(at(d, 0.45, 0.9), solid(BOOTS), "the boot was rubbed out");
    assert_eq!(at(d, 0.5, 0.62), solid(COAT));
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_scribble_flats() {
    for (name, does) in [("", Does::Colour), ("_rub_out", Does::Rub)] {
        crate::test_support::shots::window(&format!("paint_scribble_flats{name}"), |gpu, rs| {
            let mut paint = Paint::new(gpu, rs);
            let mut shared = Shared::default();
            let (w, h) = (1000, 1250);
            let mut cx = TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 };
            let id = paint.add_tex(&mut cx, "sketch", w, h, vec![255; (w * h * 4) as usize]);
            let mut doc = paint.load_doc(&cx, id).unwrap();
            doc.stack.add(&mut doc.buf, Some(sketch(w, h)), Some("Sketch".into()));
            scribble_all(&mut paint, &mut doc);
            paint.scribbles_settle(&mut doc);
            paint.opts.scribble = does;
            Paint::mark_changed(&doc);
            paint.canvases.docs.insert(id, doc);
            paint.canvases.cur = Some(id);
            paint.view.fit_pending = true;
            move |ui, gpu, rs| paint.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 })
        });
    }
}
