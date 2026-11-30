use super::*;
#[test]
fn every_frame_layer_and_palette_change_can_be_undone() {
    let shot = |p: &Pixel| {
        let mut meta = p.meta.clone();
        meta.ms.resize(p.cels.len(), 100);
        (meta, p.cels.clone())
    };
    let mut p = Pixel::fresh();
    let mut after = vec![shot(&p)];
    let mut done = vec![];
    let mut dot = 0;
    for op in [
        "draw", "layer", "draw", "layer", "draw", "lower", "raise", "frame", "draw", "blank", "draw", "dellayer", "delframe", "indexed",
        "recolour", "new", "draw",
    ] {
        match op {
            "draw" => {
                dot += 1;
                p.checkpoint();
                p.plot(dot, dot, [dot as u8 * 20, 10, 200, 255]);
                p.touch();
            }
            "indexed" => {
                p.keep_whole();
                p.set_indexed(true);
            }
            "recolour" => {
                let used = retro::used(p.cels.iter().flatten())[0].0;
                let k = p.meta.palette.iter().position(|c| *c == used).unwrap();
                p.recolour(k, [1, 2, 3, 255]);
                p.recolour(k, [4, 5, 6, 255]);
            }
            other => p.run(other),
        }
        let now = shot(&p);
        assert!(Some(&now) != after.last(), "{op} changed nothing");
        after.push(now);
        done.push(op);
    }
    for k in (0..done.len()).rev() {
        p.step(true);
        assert!(shot(&p) == after[k], "undo of {} (step {k})", done[k]);
    }
    assert!(p.undo.is_empty());
    for k in 0..done.len() {
        p.step(false);
        assert!(shot(&p) == after[k + 1], "redo of {} (step {k})", done[k]);
    }
}
#[test]
fn indexed_sprites_recolour_and_machines_fit() {
    let mut p = Pixel::fresh();
    p.meta.palette = vec![[0, 0, 0, 255], [255, 0, 0, 255]];
    p.plot(0, 0, [250, 20, 0, 255]);
    p.set_indexed(true);
    assert_eq!(&p.cels[0][0][..4], &[255, 0, 0, 255]);
    assert_eq!(p.paint_colour([10, 10, 10, 255]), [0, 0, 0, 255]);
    p.recolour(1, [0, 0, 255, 255]);
    assert_eq!(&p.cels[0][0][..4], &[0, 0, 255, 255]);
    p.set_indexed(false);
    for x in 0..8 {
        p.plot(x, 1, [x as u8 * 30, 90, 40, 255]);
    }
    p.meta.machine = Some("NES".into());
    p.fit_machine();
    assert!(retro::used(p.cels.iter().flatten()).len() <= 3);
}
#[test]
fn drawing_layers_frames_and_sheet() {
    let mut p = Pixel::fresh();
    p.new_size = (8, 4);
    p.run("new");
    let red = [255, 0, 0, 255];
    p.mirror = true;
    p.checkpoint();
    p.line((0, 0), (2, 2), red);
    let px = |p: &Pixel, x: usize, y: usize| -> [u8; 4] {
        let i = (y * 8 + x) * 4;
        p.compose(p.frame)[i..i + 4].try_into().unwrap()
    };
    assert_eq!(px(&p, 1, 1), red);
    assert_eq!(px(&p, 6, 1), red);
    assert_eq!(px(&p, 3, 1), [0; 4]);
    p.mirror = false;
    p.checkpoint();
    p.fill(4, 0, [0, 0, 255, 255]);
    assert_eq!(px(&p, 4, 3), [0, 0, 255, 255]);
    assert_eq!(px(&p, 0, 3), [0, 0, 255, 255]);
    p.step(true);
    assert_eq!(px(&p, 4, 3), [0; 4]);
    p.step(false);
    assert_eq!(px(&p, 4, 3), [0, 0, 255, 255]);
    p.run("layer");
    p.plot(1, 1, [0, 255, 0, 255]);
    assert_eq!(px(&p, 1, 1), [0, 255, 0, 255]);
    p.meta.layers[1].1 = false;
    assert_eq!(px(&p, 1, 1), red);
    p.run("frame");
    p.run("blank");
    assert_eq!((p.cels.len(), p.meta.ms.len(), p.frame), (3, 3, 2));
    p.scale = 2;
    let (w, h, sheet, json) = p.sheet();
    assert_eq!((w, h, sheet.len()), (48, 8, 48 * 8 * 4));
    assert!(json.contains("\"x\": 32"));
    assert_eq!(upscale(&[1, 2, 3, 4], 1, 1, 2), vec![1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4]);
    p.run("delframe");
    p.run("dellayer");
    assert_eq!((p.cels.len(), p.cels[0].len()), (2, 1));
}
