//! Animated image encoders: GIF89a (transparent, global NeuQuant palette, parallel LZW) and APNG (lossless, parallel filter + deflate), plus the
//! GPU frame bakers that feed them. All per-frame work runs on rayon; the only serial parts are the palette training (on a subsample) and the final concat.
//!
//! Video (MP4 H.264, WebM VP9 with alpha, MOV ProRes 4444 with alpha) is encoded by piping raw frames into the system `ffmpeg` (no Rust video encoder is
//! production-grade); H.264 uses NVENC on the GPU when ffmpeg has it, otherwise libx264.
use crate::{gpu::Gpu, texgen::{anim::Graph, Lab, LabTex}};
use anyhow::{bail, Result};
use rayon::prelude::*;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format { Gif, Apng, Mp4, Webm, Mov }
impl Format {
    pub const ALL: [Format; 5] = [Format::Gif, Format::Apng, Format::Mp4, Format::Webm, Format::Mov];
    pub fn ext(self) -> &'static str { match self { Format::Gif => "gif", Format::Apng => "png", Format::Mp4 => "mp4", Format::Webm => "webm", Format::Mov => "mov" } }
    pub fn label(self) -> &'static str { match self { Format::Gif => "GIF", Format::Apng => "APNG", Format::Mp4 => "MP4", Format::Webm => "WebM (alpha)", Format::Mov => "MOV ProRes (alpha)" } }
    pub fn video_available_ui(f: Format) -> bool { video_available(f) }
    #[cfg(test)] pub fn is_video(self) -> bool { matches!(self, Format::Mp4 | Format::Webm | Format::Mov) }
}

/// Straight-alpha RGBA frames (all `w x h`) with per-frame display time in milliseconds.
pub struct Clip { pub w: u32, pub h: u32, pub frames: Vec<Vec<u8>>, pub delays_ms: Vec<f32> }
impl Clip {
    pub fn fixed_fps(w: u32, h: u32, frames: Vec<Vec<u8>>, fps: f32) -> Clip { let n = frames.len(); Clip { w, h, frames, delays_ms: vec![1000.0 / fps.max(0.1); n] } }
}
pub fn encode(f: Format, c: &Clip) -> Result<Vec<u8>> { match f { Format::Gif => gif(c), Format::Apng => apng(c), Format::Mp4 | Format::Webm | Format::Mov => video(c, f) } }
/// `encode` with the export window's GIF and video settings.
pub fn encode_with(f: Format, c: &Clip, go: &GifOpts, vo: &VideoOpts) -> Result<Vec<u8>> { match f { Format::Gif => gif_with(c, go), Format::Apng => apng(c), _ => video_opts(c, f, vo) } }

// ---------------------------------------------------------------------------------------------------- video (ffmpeg)
static ENCODERS: std::sync::Mutex<Option<std::sync::Arc<HashSet<String>>>> = std::sync::Mutex::new(None);
fn ffmpeg_encoders() -> std::sync::Arc<HashSet<String>> {
    let mut g = ENCODERS.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(|| std::sync::Arc::new(crate::ffmpeg::command("ffmpeg").args(["-hide_banner", "-encoders"]).output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split_whitespace().nth(1).map(|s| s.to_string())).collect()).unwrap_or_default())).clone()
}
/// Look for ffmpeg again (after installing or downloading it).
pub fn refresh_ffmpeg() { *ENCODERS.lock().unwrap_or_else(|e| e.into_inner()) = None; }
/// Is any ffmpeg there at all?
pub fn ffmpeg_found() -> bool { !ffmpeg_encoders().is_empty() }
/// True when `ffmpeg` is installed and has an encoder for this format.
pub fn video_available(f: Format) -> bool {
    let e = ffmpeg_encoders();
    match f { Format::Mp4 => e.contains("h264_nvenc") || e.contains("libx264"), Format::Webm => e.contains("libvpx-vp9"), Format::Mov => e.contains("prores_ks"), _ => true }
}
/// Encode straight-alpha RGBA frames to MP4 (opaque, over black), WebM VP9 (alpha) or MOV ProRes 4444 (alpha) with the system ffmpeg.
pub fn video(c: &Clip, f: Format) -> Result<Vec<u8>> { video_opts(c, f, &VideoOpts::default()) }
/// Video settings: quality 0 = smallest file, 1 = balanced, 2 = best; `bg` is what MP4 (no alpha) shows behind transparent parts.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct VideoOpts { pub quality: u8, pub bg: [u8; 3] }
impl Default for VideoOpts { fn default() -> Self { VideoOpts { quality: 2, bg: [0, 0, 0] } } }
pub fn video_opts(c: &Clip, f: Format, vo: &VideoOpts) -> Result<Vec<u8>> {
    use std::io::Write;
    if c.frames.is_empty() { bail!("no frames"); }
    if !video_available(f) { bail!("ffmpeg with a {} encoder was not found. {}", f.label(), crate::ffmpeg::install_hint()); }
    let total_ms: f32 = c.delays_ms.iter().sum(); let fps = (c.frames.len() as f32 * 1000.0 / total_ms.max(1.0)).clamp(1.0, 240.0);
    let (w, h) = (c.w as usize, c.h as usize); let (ew, eh) = (w & !1, h & !1);
    if ew == 0 || eh == 0 { bail!("frame too small"); }
    let out = std::env::temp_dir().join(format!("kiln-video-{}-{}.{}", std::process::id(), c.frames.len(), f.ext()));
    let e = ffmpeg_encoders();
    let (vf, codec): (String, Vec<String>) = match f {
        Format::Mp4 => { let q = vo.quality.min(2) as usize; let bg = format!("0x{:02x}{:02x}{:02x}", vo.bg[0], vo.bg[1], vo.bg[2]);
            (format!("[0:v]crop={ew}:{eh}:0:0[c];color=c={bg}:s={ew}x{eh}:r={fps}[bg];[bg][c]overlay=shortest=1:format=auto,format=yuv420p"),
            if e.contains("h264_nvenc") { vec!["-c:v".into(), "h264_nvenc".into(), "-preset".into(), "p5".into(), "-rc".into(), "vbr".into(), "-cq".into(), ["28", "22", "17"][q].into(), "-b:v".into(), "0".into(), "-movflags".into(), "+faststart".into()] } else { vec!["-c:v".into(), "libx264".into(), "-preset".into(), "medium".into(), "-crf".into(), ["26", "20", "16"][q].into(), "-movflags".into(), "+faststart".into()] }) }
        Format::Webm => (format!("[0:v]crop={ew}:{eh}:0:0,format=yuva420p"), ["-c:v", "libvpx-vp9", "-b:v", "0", "-crf", ["38", "32", "26"][vo.quality.min(2) as usize], "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-auto-alt-ref", "0"].iter().map(|s| s.to_string()).collect()),
        _ => (format!("[0:v]crop={ew}:{eh}:0:0,format=yuva444p10le"), ["-c:v", "prores_ks", "-profile:v", "4444", "-vendor", "apl0"].iter().map(|s| s.to_string()).collect()),
    };
    let mut cmd = crate::ffmpeg::command("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &format!("{fps}"), "-i", "-", "-filter_complex", &vf]).args(&codec).arg(&out)
        .stdin(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).stdout(std::process::Stdio::null());
    let mut child = cmd.spawn()?; let mut stdin = child.stdin.take().unwrap();
    let frames = &c.frames;
    let writer = std::thread::scope(|sc| { let t = sc.spawn(move || -> std::io::Result<()> { for fr in frames { stdin.write_all(fr)?; } Ok(()) }); t.join().unwrap_or(Ok(())) });
    let o = child.wait_with_output()?;
    if !o.status.success() { let _ = std::fs::remove_file(&out); bail!("ffmpeg failed: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("unknown error")); }
    if let Err(er) = writer { let _ = std::fs::remove_file(&out); bail!("ffmpeg pipe: {er}"); }
    let bytes = std::fs::read(&out)?; let _ = std::fs::remove_file(&out); Ok(bytes)
}

// ---------------------------------------------------------------------------------------------------- timing
/// Centisecond delays whose running total tracks the exact timeline (12 fps -> 8,8,9,8,8,9 ... instead of drifting). Browsers clamp < 2 cs to 10 cs, so keep >= 2.
pub fn gif_delays_cs(ms: &[f32]) -> Vec<u16> {
    let (mut acc, mut given) = (0.0f64, 0i64);
    ms.iter().map(|d| { acc += *d as f64 / 10.0; let want = acc.round() as i64; let v = (want - given).clamp(2, 65535); given += v; v as u16 }).collect()
}

// ---------------------------------------------------------------------------------------------------- quantiser
pub struct Quantized { pub palette: Vec<[u8; 3]>, pub transparent: Option<u8>, pub frames: Vec<Vec<u8>> }

const BAYER4: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// One global palette for the whole clip (stable colours between frames): exact when the clip has <= 255/256 colours, otherwise NeuQuant trained on an
/// even subsample of opaque pixels, then every frame is mapped in parallel through a 6-bit-per-channel LUT with an (animation-stable) ordered dither.
pub fn quantize(c: &Clip, dither: bool) -> Quantized { quantize_n(c, dither, 256, false) }
/// `max` colours at most (transparency included); `reserve` keeps index 255 free even without transparency (for delta frames).
pub fn quantize_n(c: &Clip, dither: bool, max: usize, reserve: bool) -> Quantized {
    let has_alpha = c.frames.par_iter().any(|f| f.chunks_exact(4).any(|p| p[3] < 128));
    let ncol = (max.clamp(8, 256) - (has_alpha || reserve) as usize).min(255 + !(has_alpha || reserve) as usize);
    let key = |p: &[u8]| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32;
    // exact palette?
    let sets: Vec<Option<HashSet<u32>>> = c.frames.par_iter().map(|f| { let mut s = HashSet::new(); for p in f.chunks_exact(4) { if p[3] >= 128 { s.insert(key(p)); if s.len() > ncol { return None; } } } Some(s) }).collect();
    let exact: Option<Vec<u32>> = if sets.iter().all(|s| s.is_some()) { let mut all = HashSet::new(); for s in sets.into_iter().flatten() { all.extend(s); if all.len() > ncol { break; } } if all.len() <= ncol { let mut v: Vec<u32> = all.into_iter().collect(); v.sort_unstable(); Some(v) } else { None } } else { None };
    let (mut palette, lut, exact_map): (Vec<[u8; 3]>, Vec<u8>, Option<std::collections::HashMap<u32, u8>>) = if let Some(cols) = exact {
        let m = cols.iter().enumerate().map(|(i, k)| (*k, i as u8)).collect();
        (cols.iter().map(|k| [(k >> 16) as u8, (k >> 8) as u8, *k as u8]).collect(), vec![], Some(m))
    } else {
        // subsample (~200k pixels, offset per frame so static clips still see every texel position)
        let total: usize = c.frames.iter().map(|f| f.len() / 4).sum(); let stride = (total / 200_000).max(1);
        let samples: Vec<u8> = c.frames.par_iter().enumerate().flat_map_iter(|(fi, f)| { let mut v = Vec::new(); let mut i = (fi * 7) % stride; while i < f.len() / 4 { let p = &f[i * 4..i * 4 + 4]; if p[3] >= 128 { v.extend_from_slice(&[p[0], p[1], p[2], 255]); } i += stride; } v }).collect();
        let nq = color_quant::NeuQuant::new(2, ncol, &samples);
        let pal: Vec<[u8; 3]> = nq.color_map_rgba().chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect();
        // 64^3 nearest-colour LUT, built in parallel
        let lut: Vec<u8> = (0..64u32 * 64 * 64).into_par_iter().map(|i| { let (r, g, b) = ((i >> 12) as u8, ((i >> 6) & 63) as u8, (i & 63) as u8); nq.index_of(&[r << 2 | r >> 4, g << 2 | g >> 4, b << 2 | b >> 4, 255]) as u8 }).collect();
        (pal, lut, None)
    };
    let transparent = if has_alpha || reserve { palette.resize(255, [0, 0, 0]); palette.push([0, 0, 0]); Some(255u8) } else { None };
    let w = c.w as usize;
    let frames: Vec<Vec<u8>> = c.frames.par_iter().map(|f| {
        let mut out = vec![0u8; f.len() / 4];
        for (i, (o, p)) in out.iter_mut().zip(f.chunks_exact(4)).enumerate() {
            if p[3] < 128 { *o = transparent.unwrap_or(0); continue; }
            if let Some(m) = &exact_map { *o = m[&key(p)]; continue; }
            let d = if dither { (BAYER4[(i / w) & 3][(i % w) & 3] - 8) * 3 / 2 } else { 0 };
            let q = |v: u8| ((v as i32 + d).clamp(0, 255) >> 2) as usize;
            *o = lut[q(p[0]) << 12 | q(p[1]) << 6 | q(p[2])];
        }
        out
    }).collect();
    Quantized { palette, transparent, frames }
}

// ---------------------------------------------------------------------------------------------------- GIF
fn lzw(indices: &[u8]) -> Result<Vec<u8>> {
    let mut enc = weezl::encode::Encoder::new(weezl::BitOrder::Lsb, 8);
    enc.encode(indices).map_err(|e| anyhow::anyhow!("lzw: {e}"))
}
pub fn gif(c: &Clip) -> Result<Vec<u8>> { gif_opts(c, true) }
pub fn gif_opts(c: &Clip, dither: bool) -> Result<Vec<u8>> { gif_with(c, &GifOpts { dither, ..GifOpts::legacy() }) }

/// How semi-transparent edge pixels become GIF's on / off transparency.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Edge { /** cut at a threshold: crisp, jaggy */ Hard, /** ordered dither of the alpha: soft-looking, grainy edges */ Dither, /** blend edges onto a colour, then cut: smooth on that background */ Matte, /** no transparency: everything over a colour (smallest files) */ Solid }
/// GIF settings from the export window.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GifOpts { pub edge: Edge, /** alpha cut 1..255 (Hard / Matte) */ pub cut: u8, /** Matte and Solid colour */ pub matte: [u8; 3], /** palette size 4..256 */ pub colours: u16, /** ordered colour dither (smoother gradients, bigger files) */ pub dither: bool, /** 0 = loop forever, 1 = play once */ pub once: bool }
impl Default for GifOpts { fn default() -> Self { GifOpts { edge: Edge::Hard, cut: 128, matte: [255, 255, 255], colours: 256, dither: false, once: false } } }
impl GifOpts { fn legacy() -> Self { GifOpts { dither: true, ..Default::default() } } }

/// Edge handling: turn straight-alpha frames into fully opaque / fully transparent ones (Bayer thresholds keep dithered edges still between frames).
fn prep_edges(c: &Clip, o: &GifOpts) -> Clip {
    let w = c.w as usize; let cut = o.cut.max(1); let m = o.matte;
    let frames = c.frames.par_iter().map(|f| { let mut f = f.clone();
        for (i, p) in f.chunks_exact_mut(4).enumerate() { let a = p[3];
            let blend = |p: &mut [u8]| { let af = a as u32; for k in 0..3 { p[k] = ((p[k] as u32 * af + m[k] as u32 * (255 - af) + 127) / 255) as u8; } };
            let on = match o.edge {
                Edge::Hard => a >= cut,
                Edge::Dither => { let th = (BAYER4[(i / w) & 3][(i % w) & 3] as u32 * 16 + 8) as u8; a > th }
                Edge::Matte => { if a >= cut { blend(p); true } else { false } }
                Edge::Solid => { blend(p); true }
            };
            p[3] = if on { 255 } else { 0 };
        }
        f }).collect();
    Clip { w: c.w, h: c.h, frames, delays_ms: c.delays_ms.clone() }
}
/// Bounding box (x0, y0, x1, y1 exclusive) of the indices for which `keep` is true; None when there are none.
fn bbox(w: usize, h: usize, keep: impl Fn(usize) -> bool) -> Option<(usize, usize, usize, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h { for x in 0..w { if keep(y * w + x) { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x + 1); y1 = y1.max(y + 1); } } }
    (x1 > x0).then_some((x0, y0, x1, y1))
}
/// GIF89a with the given edge mode, palette size and dither. Files stay small: transparent GIFs store each frame cropped to what is visible in it
/// (and clear it before the next one); solid GIFs store only the rectangle that changed, unchanged pixels inside it left transparent.
pub fn gif_with(c: &Clip, o: &GifOpts) -> Result<Vec<u8>> {
    if c.frames.is_empty() { bail!("no frames"); }
    if c.w == 0 || c.h == 0 || c.w > 65535 || c.h > 65535 { bail!("GIF size {}x{} not supported", c.w, c.h); }
    let solid = o.edge == Edge::Solid;
    let pc = prep_edges(c, o);
    let q = quantize_n(&pc, o.dither, o.colours as usize, solid && pc.frames.len() > 1); let delays = gif_delays_cs(&pc.delays_ms);
    let (w, h) = (c.w as usize, c.h as usize); let tr = q.transparent.unwrap_or(0);
    // per frame: rectangle, indices inside it, disposal
    let crop = q.transparent.is_some() && !solid; let delta = q.transparent.is_some() && solid;
    let rects: Vec<(usize, usize, usize, usize, Vec<u8>, u8)> = (0..q.frames.len()).into_par_iter().map(|i| {
        let f = &q.frames[i];
        let r = if crop { bbox(w, h, |k| f[k] != tr) } else if delta && i > 0 { let prev = &q.frames[i - 1]; bbox(w, h, |k| f[k] != prev[k]) } else { Some((0, 0, w, h)) };
        let (x0, y0, x1, y1) = r.unwrap_or((0, 0, 1, 1));
        let mut px = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 { for x in x0..x1 { let k = y * w + x; px.push(if r.is_none() || (delta && i > 0 && f[k] == q.frames[i - 1][k]) { tr } else { f[k] }); } }
        (x0, y0, x1, y1, px, if crop { 2 } else { 1 })
    }).collect();
    let lz: Vec<Result<Vec<u8>>> = rects.par_iter().map(|r| lzw(&r.4)).collect();
    let mut o_ = Vec::with_capacity(lz.iter().map(|b| b.as_ref().map_or(0, |b| b.len())).sum::<usize>() + 1024); let o2 = &mut o_;
    o2.extend_from_slice(b"GIF89a"); o2.extend_from_slice(&(c.w as u16).to_le_bytes()); o2.extend_from_slice(&(c.h as u16).to_le_bytes());
    o2.extend_from_slice(&[0xF7, tr, 0]);                                             // global table, 256 entries, 8-bit
    for i in 0..256 { o2.extend_from_slice(&q.palette.get(i).copied().unwrap_or([0, 0, 0])); }
    if !o.once { o2.extend_from_slice(&[0x21, 0xFF, 0x0B]); o2.extend_from_slice(b"NETSCAPE2.0"); o2.extend_from_slice(&[3, 1, 0, 0, 0]); }   // loop forever
    for (i, data) in lz.into_iter().enumerate() {
        let data = data?; let (x0, y0, x1, y1, _, disp) = &rects[i];
        let packed = (disp << 2) | q.transparent.is_some() as u8;      // dispose: restore to background (transparent) / leave in place (solid deltas)
        o2.extend_from_slice(&[0x21, 0xF9, 4, packed]); o2.extend_from_slice(&delays[i].to_le_bytes()); o2.extend_from_slice(&[tr, 0]);
        o2.push(0x2C); for v in [*x0, *y0, x1 - x0, y1 - y0] { o2.extend_from_slice(&(v as u16).to_le_bytes()); } o2.push(0);
        o2.push(8); for chunk in data.chunks(255) { o2.push(chunk.len() as u8); o2.extend_from_slice(chunk); } o2.push(0);
    }
    o2.push(0x3B); Ok(o_)
}

// ---------------------------------------------------------------------------------------------------- APNG
fn chunk(o: &mut Vec<u8>, ty: &[u8; 4], data: &[u8]) {
    o.extend_from_slice(&(data.len() as u32).to_be_bytes()); o.extend_from_slice(ty); o.extend_from_slice(data);
    let mut c = flate2::Crc::new(); c.update(ty); c.update(data); o.extend_from_slice(&c.sum().to_be_bytes());
}
fn paeth(a: u8, b: u8, c: u8) -> u8 { let (ia, ib, ic) = (a as i32, b as i32, c as i32); let p = ia + ib - ic; let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs()); if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c } }
/// PNG-filter every row with the cheapest of the five filters (min sum of absolute residuals), then zlib it.
fn deflate_frame(w: usize, h: usize, px: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let stride = w * 4; let mut raw = Vec::with_capacity((stride + 1) * h); let zero = vec![0u8; stride];
    let mut cand: [Vec<u8>; 5] = std::array::from_fn(|_| vec![0u8; stride]);
    for y in 0..h {
        let row = &px[y * stride..(y + 1) * stride]; let up = if y > 0 { &px[(y - 1) * stride..y * stride] } else { &zero[..] };
        for i in 0..stride {
            let a = if i >= 4 { row[i - 4] } else { 0 }; let b = up[i]; let cc = if i >= 4 { up[i - 4] } else { 0 }; let x = row[i];
            cand[0][i] = x; cand[1][i] = x.wrapping_sub(a); cand[2][i] = x.wrapping_sub(b); cand[3][i] = x.wrapping_sub(((a as u16 + b as u16) / 2) as u8); cand[4][i] = x.wrapping_sub(paeth(a, b, cc));
        }
        let best = (0..5).min_by_key(|k| cand[*k].iter().map(|v| (*v as i8).unsigned_abs() as u32).sum::<u32>()).unwrap();
        raw.push(best as u8); raw.extend_from_slice(&cand[best]);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6)); let _ = z.write_all(&raw); z.finish().unwrap_or_default()
}
pub fn apng(c: &Clip) -> Result<Vec<u8>> {
    if c.frames.is_empty() { bail!("no frames"); }
    let (w, h) = (c.w as usize, c.h as usize);
    let comp: Vec<Vec<u8>> = c.frames.par_iter().map(|f| { let mut f = f.clone(); for p in f.chunks_exact_mut(4) { if p[3] == 0 { p[0] = 0; p[1] = 0; p[2] = 0; } } deflate_frame(w, h, &f) }).collect();
    let mut o = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new(); ihdr.extend_from_slice(&c.w.to_be_bytes()); ihdr.extend_from_slice(&c.h.to_be_bytes()); ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); chunk(&mut o, b"IHDR", &ihdr);
    let mut actl = Vec::new(); actl.extend_from_slice(&(c.frames.len() as u32).to_be_bytes()); actl.extend_from_slice(&0u32.to_be_bytes()); chunk(&mut o, b"acTL", &actl);
    let mut seq = 0u32;
    for (i, z) in comp.iter().enumerate() {
        let mut f = Vec::new(); f.extend_from_slice(&seq.to_be_bytes()); seq += 1; f.extend_from_slice(&c.w.to_be_bytes()); f.extend_from_slice(&c.h.to_be_bytes()); f.extend_from_slice(&[0; 8]);
        f.extend_from_slice(&(c.delays_ms[i].round().clamp(1.0, 65535.0) as u16).to_be_bytes()); f.extend_from_slice(&1000u16.to_be_bytes()); f.push(1); f.push(0);   // dispose: background, blend: source
        chunk(&mut o, b"fcTL", &f);
        if i == 0 { chunk(&mut o, b"IDAT", z); } else { let mut d = seq.to_be_bytes().to_vec(); seq += 1; d.extend_from_slice(z); chunk(&mut o, b"fdAT", &d); }
    }
    chunk(&mut o, b"IEND", &[]); Ok(o)
}

// ---------------------------------------------------------------------------------------------------- GPU frame bakers
/// Largest sheet edge we ask the GPU for.
const MAX_SHEET: u32 = 8192;
/// Frames actually baked for `n` requested: the full `cols x rows` grid (the flipbook baker samples cell i at i / cells of the loop, so using every cell keeps the timing exact).
pub fn grid_cells(n: u32) -> (u32, u32, u32) { let n = n.max(2); let cols = (n as f32).sqrt().ceil() as u32; let rows = (n + cols - 1) / cols; (cols, rows, cols * rows) }
/// Bake the animated texture over one loop of `secs` seconds into `fps * secs` (rounded up to a full grid) frames of `fpx` px: one GPU pass per frame into a
/// sheet, a single readback, then the cells are cropped out in parallel. Returns the frames and the per-frame time in ms.
pub fn bake_texture(gpu: &Gpu, src: &LabTex, g: &Graph, fpx: u32, fps: f32, secs: f32) -> Result<(Vec<Vec<u8>>, f32)> {
    let n = ((fps * secs).round() as u32).clamp(2, 240); let (cols, rows, cells) = grid_cells(n);
    if cols * fpx > MAX_SHEET || rows * fpx > MAX_SHEET { bail!("{cells} frames of {fpx}px do not fit one bake - lower fps / duration / frame size"); }
    let secs = secs.max(0.05); let sheet = Lab::global(gpu).bake_flipbook(src, g, cols, rows, fpx, secs);
    let px = sheet.read(gpu); let sw = (cols * fpx) as usize; let f = fpx as usize;
    let frames = (0..cells as usize).into_par_iter().map(|i| { let (cx, cy) = ((i % cols as usize) * f, (i / cols as usize) * f); let mut o = Vec::with_capacity(f * f * 4); for r in 0..f { let s = ((cy + r) * sw + cx) * 4; o.extend_from_slice(&px[s..s + f * 4]); } o }).collect();
    Ok((frames, secs * 1000.0 / cells as f32))
}
/// Animated texture (already on the GPU) -> GIF / APNG bytes.
pub fn texture_anim_tex(gpu: &Gpu, src: &LabTex, g: &Graph, fpx: u32, fps: f32, secs: f32, f: Format) -> Result<Vec<u8>> {
    let (frames, ms) = bake_texture(gpu, src, g, fpx, fps, secs)?; let n = frames.len();
    encode(f, &Clip { w: fpx, h: fpx, delays_ms: vec![ms; n], frames })
}
/// Same, from CPU pixels (library export workers).
pub fn texture_anim(gpu: &Gpu, w: u32, h: u32, rgba: &[u8], g: &Graph, fpx: u32, fps: f32, secs: f32, f: Format) -> Result<Vec<u8>> {
    texture_anim_tex(gpu, &LabTex::from_rgba(gpu, w, h, rgba), g, fpx, fps, secs, f)
}

/// Ask for a path, bake + encode, write. Returns a status line.
/// Bake + encode now (it needs the GPU), then ask where to save on a worker: the result arrives as a notification.
pub fn save_texture_anim(gpu: &Gpu, src: &LabTex, g: &Graph, name: &str, fpx: u32, fps: f32, secs: f32, f: Format) -> Option<String> {
    match texture_anim_tex(gpu, src, g, fpx, fps, secs, f) {
        Ok(b) => { let (n, label, ext) = (format!("{name}.{}", f.ext()), f.label().to_string(), f.ext().to_string()); crate::tabs::fd::save_bytes(move || rfd::FileDialog::new().add_filter(label, &[ext.as_str()]).set_file_name(&n), b); None }
        Err(e) => Some(format!("{} export failed: {e}", f.label())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clip(n: usize, alpha: bool, many: bool) -> Clip {
        let (w, h) = (24usize, 16usize);
        let frames = (0..n).map(|f| (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); let a = if alpha && x < 4 { 0 } else { 255 };
            if many { [(x * 10 + f * 3) as u8, (y * 15) as u8, ((x + y) * 5) as u8, a] } else { [if (x + f) % 2 == 0 { 255 } else { 20 }, (y * 8) as u8, 40, a] } }).collect()).collect();
        Clip::fixed_fps(w as u32, h as u32, frames, 12.0)
    }
    #[test] fn delays_track_timeline() { let d = gif_delays_cs(&vec![1000.0 / 12.0; 12]); assert_eq!(d.iter().map(|x| *x as u32).sum::<u32>(), 100); assert!(d.iter().all(|x| *x == 8 || *x == 9)); }
    #[test] fn gif_roundtrip_exact_palette_with_alpha() {
        let c = clip(4, true, false); let g = gif(&c).unwrap(); assert_eq!(&g[..6], b"GIF89a"); assert_eq!(*g.last().unwrap(), 0x3B);
        let q = quantize(&c, true); assert_eq!(q.transparent, Some(255));
        for (f, px) in q.frames.iter().zip(&c.frames) { for (i, p) in px.chunks_exact(4).enumerate() { if p[3] == 0 { assert_eq!(f[i], 255); } else { assert_eq!(q.palette[f[i] as usize], [p[0], p[1], p[2]]); } } }
        // LZW stream decodes back to the indices
        let enc = lzw(&q.frames[0]).unwrap(); let dec = weezl::decode::Decoder::new(weezl::BitOrder::Lsb, 8).decode(&enc).unwrap(); assert_eq!(dec, q.frames[0]);
    }
    #[test] fn gif_many_colours_close() {
        let c = clip(3, false, true); let q = quantize(&c, false); assert!(q.transparent.is_none());
        let mut err = 0u64; let mut n = 0u64; for (f, px) in q.frames.iter().zip(&c.frames) { for (i, p) in px.chunks_exact(4).enumerate() { let pc = q.palette[f[i] as usize]; for k in 0..3 { err += (pc[k] as i32 - p[k] as i32).unsigned_abs() as u64; n += 1; } } }
        assert!((err as f64 / n as f64) < 12.0, "mean abs error {}", err as f64 / n as f64);
        gif(&c).unwrap();
    }
    #[test] fn apng_first_frame_decodes_and_structure() {
        let c = clip(3, true, true); let b = apng(&c).unwrap(); let im = image::load_from_memory(&b).unwrap().to_rgba8();
        assert_eq!((im.width(), im.height()), (24, 16)); for (a, b) in im.pixels().zip(c.frames[0].chunks_exact(4)) { assert_eq!(a.0[3], b[3]); if b[3] > 0 { assert_eq!(&a.0[..3], &b[..3]); } }
        let s = String::from_utf8_lossy(&b); assert_eq!(s.matches("fcTL").count(), 3); assert_eq!(s.matches("fdAT").count(), 2); assert!(s.contains("acTL"));
    }
}
