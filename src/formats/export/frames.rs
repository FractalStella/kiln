use super::*;

pub(super) fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let off = out.len() as u32;
        let crc = crc32(data);
        let nb = name.as_bytes();
        out.extend_from_slice(&[0x50, 0x4b, 3, 4, 20, 0, 0, 8, 0, 0, 0, 0, 0, 0]);
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(nb);
        out.extend_from_slice(data);
        central.extend_from_slice(&[0x50, 0x4b, 1, 2, 20, 0, 20, 0, 0, 8, 0, 0, 0, 0, 0, 0]);
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(nb);
    }
    let cd = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4b, 5, 6, 0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

pub fn filter_note(doc: &Doc, glb: bool) -> Option<String> {
    let f = doc.ext.filter_layer.filter(|id| *id < doc.nodes.len() && doc.is_live(*id) && doc.fx.is_effect(*id));
    let any = doc.fx.any_effect_active(doc);
    if glb {
        return None;
    }
    if export_camera(doc).is_some() || !any {
        return None;
    }
    Some(if f.is_some() { "the whole-picture filter is on, so frames cover the full canvas instead of the animation's bounds (remove the filter or add a camera for tight frames)" } else { "effect layers are on, so frames cover the full canvas instead of the animation's bounds" }.to_string())
}

pub fn export_camera(doc: &Doc) -> Option<Id> {
    if doc.ext.scene.cam_export { doc.active_camera() } else { None }
}

pub fn anim_bounds(doc: &Doc, a: &Anim) -> Option<(f32, f32, f32, f32)> {
    if let Some(c) = export_camera(doc) {
        if let Some(cam) = doc.ext.scene.cameras.get(&c) {
            return Some((0.0, 0.0, cam.w as f32, cam.h as f32));
        }
    }
    if doc.fx.any_effect_active(doc) {
        let (w, h) = (doc.width as f32, doc.height as f32);
        return Some((-w / 2.0, -h / 2.0, w / 2.0, h / 2.0));
    }
    let nf = a.frames();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let _rs = doc.rest_scope();
    for f in 0..nf {
        let t = f as f32 / a.fps;
        let pose = doc.eval_pose(Some(a), t);
        for (id, n) in doc.nodes.iter().enumerate() {
            if matches!(n.kind, Kind::Layer(_)) && !pose.nodes[id].hidden {
                for p in doc.deform(id, Some(a), t, &pose, true).world {
                    x0 = x0.min(p[0]);
                    x1 = x1.max(p[0]);
                    y0 = y0.min(p[1]);
                    y1 = y1.max(p[1]);
                }
            }
        }
    }
    if x0 > x1 {
        return None;
    }
    let pad = 8.0;
    Some(((x0 - pad).floor(), (y0 - pad).floor(), (x1 + pad).ceil(), (y1 + pad).ceil()))
}

pub fn fit_scale(doc: &Doc, a: &Anim, want: f32, frames: usize, max_sheet: f32) -> f32 {
    let Some((x0, y0, x1, y1)) = anim_bounds(doc, a) else { return want };
    let cols = (frames as f32).sqrt().ceil().max(1.0);
    let rows = (frames as f32 / cols).ceil().max(1.0);
    want.min(max_sheet / (cols * (x1 - x0)).max(1.0)).min(max_sheet / (rows * (y1 - y0)).max(1.0))
}

#[derive(Default)]
pub struct Progress {
    pub done: std::sync::atomic::AtomicUsize,
    pub total: std::sync::atomic::AtomicUsize,
    pub cancel: std::sync::atomic::AtomicBool,
    pub encoding: std::sync::atomic::AtomicBool,
}

pub fn render_frames_at(
    c: &mut Compositor,
    doc: &Doc,
    a: &Anim,
    scale: f32,
    frames: usize,
    fps: f32,
    prog: Option<&Progress>,
    sink: impl FnMut(usize, Vec<u8>) -> Result<()>,
) -> Result<(u32, u32)> {
    let Some(b) = anim_bounds(doc, a) else { bail!("nothing to render") };
    render_frames_in(c, doc, a, scale, frames, fps, prog, b, sink)
}

#[allow(clippy::too_many_arguments)]
pub fn render_frames_in(
    c: &mut Compositor,
    doc: &Doc,
    a: &Anim,
    scale: f32,
    frames: usize,
    fps: f32,
    prog: Option<&Progress>,
    bounds: (f32, f32, f32, f32),
    mut sink: impl FnMut(usize, Vec<u8>) -> Result<()>,
) -> Result<(u32, u32)> {
    use std::sync::atomic::Ordering::Relaxed;
    let (x0, y0, x1, y1) = bounds;
    let (fw, fh) = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32);
    let cam = export_camera(doc);
    c.resize(fw, fh);
    if let Some(p) = prog {
        p.total.store(frames, Relaxed);
        p.done.store(0, Relaxed);
    }
    for f in 0..frames {
        if prog.is_some_and(|p| p.cancel.load(Relaxed)) {
            c.size = (0, 0);
            bail!("cancelled");
        }
        let t = f as f32 / fps.max(0.1);
        let cv = cam.and_then(|c| doc.camera_view(c, Some(a), t));
        let ow = fw as f32;
        let (list, _) = doc.draw_list(Some(a), t, true, &|p| match &cv {
            Some(v) => v.to_px(p, ow),
            None => [(p[0] - x0) * scale, (y1 - p[1]) * scale],
        });
        c.compose(&list, [0.0; 3], true);
        let mut px = c.read_display();
        px.par_chunks_mut(4).for_each(|p| {
            let al = p[3] as f32 / 255.0;
            if al > 0.0 {
                for k in 0..3 {
                    p[k] = ((p[k] as f32 / al).min(255.0)) as u8;
                }
            }
        });
        sink(f, px)?;
        if let Some(p) = prog {
            p.done.store(f + 1, Relaxed);
        }
    }
    c.size = (0, 0);
    Ok((fw, fh))
}

#[derive(Clone, Copy, Default)]
pub struct AnimOpts {
    pub fps: Option<f32>,
    pub gif: crate::texgen::animenc::GifOpts,
    pub vid: crate::texgen::animenc::VideoOpts,
}

pub const GIF_MAX_FPS: f32 = 50.0;

pub fn anim_rate(a: &Anim, fmt: crate::texgen::animenc::Format, o: &AnimOpts) -> (f32, usize) {
    let mut fps = o.fps.unwrap_or(a.fps).clamp(1.0, a.fps.max(1.0));
    if fmt == crate::texgen::animenc::Format::Gif {
        fps = fps.min(GIF_MAX_FPS);
    }
    let nf = ((a.length * fps).round() as usize + 1).max(1);
    (fps, if a.looping && nf > 1 { nf - 1 } else { nf })
}

pub fn anim_image(
    c: &mut Compositor,
    doc: &Doc,
    anim: Option<&Anim>,
    scale: f32,
    fmt: crate::texgen::animenc::Format,
) -> Result<(String, Vec<u8>, String)> {
    anim_image_with(c, doc, anim, scale, fmt, &AnimOpts::default(), None)
}

pub fn anim_image_with(
    c: &mut Compositor,
    doc: &Doc,
    anim: Option<&Anim>,
    scale: f32,
    fmt: crate::texgen::animenc::Format,
    o: &AnimOpts,
    prog: Option<&Progress>,
) -> Result<(String, Vec<u8>, String)> {
    let Some(a) = anim else { bail!("create an animation first") };
    let (fps, nf) = anim_rate(a, fmt, o);
    let mut frames = Vec::with_capacity(nf);
    let (fw, fh) = render_frames_at(c, doc, a, scale, nf, fps, prog, |_, px| {
        frames.push(px);
        Ok(())
    })?;
    if fmt == crate::texgen::animenc::Format::Gif && (fw > 65535 || fh > 65535) {
        bail!("frame too large for GIF");
    }
    if let Some(p) = prog {
        p.encoding.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let t0 = std::time::Instant::now();
    let clip = crate::texgen::animenc::Clip::fixed_fps(fw, fh, frames, fps);
    let bytes = crate::texgen::animenc::encode_with(fmt, &clip, &o.gif, &o.vid)?;
    let base = slug(&a.name);
    let kb = bytes.len() / 1024;
    let size = if kb >= 1024 { format!("{:.1} MB", kb as f32 / 1024.0) } else { format!("{kb} KB") };
    let mut note = format!("{nf} frames of {fw}x{fh}px at {fps:.0} fps, {size}, encoded in {:.1} s", t0.elapsed().as_secs_f64());
    if let Some(n) = filter_note(doc, false) {
        note.push_str(" · ");
        note.push_str(&n);
    }
    Ok((format!("{base}.{}", if fmt == crate::texgen::animenc::Format::Apng { "apng" } else { fmt.ext() }), bytes, note))
}

pub fn sheet(
    g: &Gpu,
    c: &mut Compositor,
    doc: &Doc,
    anim: Option<&Anim>,
    scale: f32,
    frames_only: bool,
) -> Result<(String, Vec<u8>, String)> {
    sheet_p(g, c, doc, anim, scale, frames_only, None)
}

pub fn sheet_p(
    g: &Gpu,
    c: &mut Compositor,
    doc: &Doc,
    anim: Option<&Anim>,
    scale: f32,
    frames_only: bool,
    prog: Option<&Progress>,
) -> Result<(String, Vec<u8>, String)> {
    let (base, files, note) = sheet_files_p(g, c, doc, anim, scale, frames_only, prog)?;
    Ok((format!("{base}_{}.zip", if frames_only { "frames" } else { "sheet" }), zip(&files), note))
}

pub fn sheet_files(
    g: &Gpu,
    c: &mut Compositor,
    doc: &Doc,
    anim: Option<&Anim>,
    scale: f32,
    frames_only: bool,
) -> Result<(String, Vec<(String, Vec<u8>)>, String)> {
    sheet_files_p(g, c, doc, anim, scale, frames_only, None)
}

pub fn sheet_files_p(
    g: &Gpu,
    c: &mut Compositor,
    doc: &Doc,
    anim: Option<&Anim>,
    scale: f32,
    frames_only: bool,
    prog: Option<&Progress>,
) -> Result<(String, Vec<(String, Vec<u8>)>, String)> {
    let Some(a) = anim else { bail!("create an animation first") };
    let nf = a.frames();
    let _ = g;
    let Some((x0, y0, x1, y1)) = anim_bounds(doc, a) else { bail!("nothing to render") };
    let (fw, fh) = (((x1 - x0) * scale).round().max(1.0) as u32, ((y1 - y0) * scale).round().max(1.0) as u32);
    let cols = (nf as f32).sqrt().ceil() as usize;
    let rows = (nf + cols - 1) / cols;
    if !frames_only && (cols as u32 * fw > 16384 || rows as u32 * fh > 16384) {
        bail!("sheet would be {}x{}px - lower the scale or fps", cols as u32 * fw, rows as u32 * fh);
    }
    let mut sheet_px = vec![0u8; if frames_only { 0 } else { cols * fw as usize * rows * fh as usize * 4 }];
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let base = slug(&a.name);
    let mut pending: Vec<(usize, Vec<u8>)> = vec![];
    let flush = |pending: &mut Vec<(usize, Vec<u8>)>, files: &mut Vec<(String, Vec<u8>)>| {
        let done: Vec<(String, Vec<u8>)> = std::mem::take(pending)
            .into_par_iter()
            .map(|(f, px)| (format!("{base}_{f:04}.png"), png(fw, fh, &px).unwrap_or_default()))
            .collect();
        files.extend(done);
    };
    render_frames_at(c, doc, a, scale, nf, a.fps, prog, |f, px| {
        if frames_only {
            pending.push((f, px));
            if pending.len() >= 16 {
                flush(&mut pending, &mut files);
            }
        } else {
            let (cx, cy) = ((f % cols) * fw as usize, (f / cols) * fh as usize);
            for y in 0..fh as usize {
                let d = ((cy + y) * cols * fw as usize + cx) * 4;
                sheet_px[d..d + fw as usize * 4].copy_from_slice(&px[y * fw as usize * 4..(y + 1) * fw as usize * 4]);
            }
        }
        Ok(())
    })?;
    if frames_only {
        flush(&mut pending, &mut files);
    }
    let fnote = filter_note(doc, false).map_or(String::new(), |n| format!(" · {n}"));
    if frames_only {
        return Ok((base, files, format!("{nf} frames of {fw}x{fh}px{fnote}")));
    }
    let (sw, sh) = (cols as u32 * fw, rows as u32 * fh);
    let frames: Vec<Value> = (0..nf)
        .map(|f| json!({"name": format!("{base}_{f:04}"), "x": (f % cols) as u32 * fw, "y": (f / cols) as u32 * fh, "w": fw, "h": fh}))
        .collect();
    let meta = serde_json::to_string_pretty(
        &json!({"frames": frames, "meta": {"image": format!("{base}.png"), "size": {"w": sw, "h": sh}, "fps": a.fps, "loop": a.looping, "frame": {"w": fw, "h": fh}}}),
    )?;
    let tres = sprite_frames_tres(&base, nf, cols, fw, fh, a.fps, a.looping);
    files.push((format!("{base}.png"), png(sw, sh, &sheet_px)?));
    files.push((format!("{base}.json"), meta.into_bytes()));
    if let Some(p) = crate::unity::pipeline() {
        let doc = json!({"kind": "sheet", "name": base, "pipeline": p.key(), "sheet": {"image": format!("{base}.png"), "frames": nf, "cols": cols, "rows": rows, "w": fw, "h": fh, "fps": a.fps, "loop": a.looping}});
        files.push((format!("{base}.kiln.json"), serde_json::to_vec_pretty(&doc)?));
        files.extend(crate::unity::package_files("Kiln/"));
    } else {
        files.push((format!("{base}.tres"), tres.into_bytes()));
    }
    Ok((base, files, format!("{nf} frames of {fw}x{fh}px, sheet {sw}x{sh}{fnote}")))
}

pub fn sprite_frames_tres(base: &str, nf: usize, cols: usize, fw: u32, fh: u32, fps: f32, looping: bool) -> String {
    let sub: String = (0..nf)
        .map(|f| {
            format!(
                "[sub_resource type=\"AtlasTexture\" id=\"f{f}\"]\natlas = ExtResource(\"1\")\nregion = Rect2({}, {}, {fw}, {fh})\n\n",
                (f % cols) as u32 * fw,
                (f / cols) as u32 * fh
            )
        })
        .collect();
    let list: Vec<String> = (0..nf).map(|f| format!("{{\n\"duration\": 1.0,\n\"texture\": SubResource(\"f{f}\")\n}}")).collect();
    format!(
        "[gd_resource type=\"SpriteFrames\" load_steps={} format=3]\n\n[ext_resource type=\"Texture2D\" path=\"{base}.png\" id=\"1\"]\n\n{sub}[resource]\nanimations = [{{\n\"frames\": [{}],\n\"loop\": {},\n\"name\": &\"{base}\",\n\"speed\": {}\n}}]\n",
        nf + 2,
        list.join(", "),
        looping,
        {
            let v = format!("{:.4}", fps);
            let v = v.trim_end_matches('0');
            if v.ends_with('.') { format!("{v}0") } else { v.to_string() }
        }
    )
}
