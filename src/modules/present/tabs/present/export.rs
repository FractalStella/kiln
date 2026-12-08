use super::model::*;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use std::collections::HashMap;

pub type Media = HashMap<String, Vec<u8>>;
static INTER: &[u8] = include_bytes!("../../../../../assets/fonts/Inter-Regular.ttf");
static INTER_MED: &[u8] = include_bytes!("../../../../../assets/fonts/Inter-Medium.ttf");
static PETCH: &[u8] = include_bytes!("../../../../../assets/fonts/ChakraPetch-Regular.ttf");
static PETCH_SEMI: &[u8] = include_bytes!("../../../../../assets/fonts/ChakraPetch-SemiBold.ttf");
static MONO: &[u8] = include_bytes!("../../../../../assets/fonts/JetBrainsMono.ttf");
fn font(face: u8, bold: bool) -> Option<FontRef<'static>> {
    FontRef::try_from_slice(match (face, bold) {
        (1, false) => PETCH,
        (1, true) => PETCH_SEMI,
        (2, _) => MONO,
        (_, true) => INTER_MED,
        _ => INTER,
    })
    .ok()
}

pub fn pad(o: &Obj) -> f32 {
    if o.kind == Kind::Text { 12.0 } else { 24.0 }
}
pub fn round_r(o: &Obj) -> f32 {
    o.w.min(o.h) * 0.18
}
pub fn marker(o: &Obj, all: &[&str], i: usize) -> Option<(String, f32)> {
    match o.list {
        1 => Some(("•".into(), 1.0)),
        2 => {
            let lvl = indent(all[i]).0;
            let mut n = 1;
            for j in (0..i).rev() {
                let l = indent(all[j]).0;
                if l < lvl {
                    break;
                }
                if l == lvl {
                    n += 1;
                }
            }
            Some((format!("{n}."), 1.5))
        }
        _ => None,
    }
}

struct Piece {
    x: f32,
    base: f32,
    text: String,
    bold: bool,
    italic: bool,
    accent: bool,
}
fn advance(text: &str, face: u8, bold: bool, size: f32) -> f32 {
    let Some(f) = font(face, bold) else { return 0.0 };
    let sf = f.as_scaled(PxScale::from(size));
    let mut prev = None;
    let mut w = 0.0;
    for c in text.chars() {
        let g = sf.glyph_id(c);
        if let Some(p) = prev {
            w += sf.kern(p, g);
        }
        w += sf.h_advance(g);
        prev = Some(g);
    }
    w
}
fn layout(o: &Obj, th: &Theme) -> (Vec<Piece>, f32) {
    let face = face(o.font, th);
    let s = o.size;
    let Some(f) = font(face, o.bold) else { return (vec![], 0.0) };
    let sf = f.as_scaled(PxScale::from(s));
    let (asc, line) = (sf.ascent(), sf.height() + sf.line_gap());
    let avail = o.w - 2.0 * pad(o);
    let paras: Vec<&str> = o.text.split('\n').collect();
    let mut out = vec![];
    let mut y = 0.0;
    for (i, p) in paras.iter().enumerate() {
        let (lvl, t) = indent(p);
        let x0 = lvl as f32 * 1.2 * s;
        let mk = marker(o, &paras, i);
        let tx = x0 + mk.as_ref().map_or(0.0, |m| m.1 * s);
        let width = (avail - tx).max(s);
        let mut words: Vec<(String, bool, bool)> = vec![];
        for (run, fl) in spans(t) {
            let (b, it) = (o.bold || fl & 1 != 0, o.italic || fl & 2 != 0);
            let mut cur = String::new();
            for c in run.chars() {
                cur.push(c);
                if c == ' ' {
                    words.push((std::mem::take(&mut cur), b, it));
                }
            }
            if !cur.is_empty() {
                words.push((cur, b, it));
            }
        }
        let mut lines: Vec<(Vec<(String, bool, bool, f32)>, f32)> = vec![(vec![], 0.0)];
        for (w, b, it) in words {
            let wd = advance(&w, face, b, s);
            let trim = advance(w.trim_end(), face, b, s);
            let l = lines.last_mut().unwrap();
            if !l.0.is_empty() && l.1 + trim > width {
                lines.push((vec![], 0.0));
            }
            let l = lines.last_mut().unwrap();
            l.0.push((w, b, it, l.1));
            l.1 += wd;
        }
        for (k, (ws, lw)) in lines.into_iter().enumerate() {
            let used = ws.last().map_or(0.0, |w| w.3 + advance(w.0.trim_end(), face, w.1, s)).min(lw);
            let off = match o.align {
                1 => (width - used) / 2.0,
                2 => width - used,
                _ => 0.0,
            };
            if k == 0 {
                if let Some((m, _)) = &mk {
                    out.push(Piece {
                        x: x0 + if o.align == 0 { 0.0 } else { off },
                        base: y + asc,
                        text: m.clone(),
                        bold: o.bold,
                        italic: false,
                        accent: true,
                    });
                }
            }
            for (w, b, it, x) in ws {
                out.push(Piece { x: tx + off + x, base: y + asc, text: w, bold: b, italic: it, accent: false });
            }
            y += line;
        }
        if i + 1 < paras.len() {
            y += s * 0.25;
        }
    }
    (out, y)
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    px: Vec<[f32; 3]>,
}
impl Canvas {
    fn put(&mut self, x: usize, y: usize, c: [f32; 3], a: f32) {
        if a <= 0.0 {
            return;
        }
        let p = &mut self.px[y * self.w + x];
        let a = a.min(1.0);
        for i in 0..3 {
            p[i] = p[i] * (1.0 - a) + c[i] * a;
        }
    }
    fn over(&mut self, x: usize, y: usize, c: [f32; 4]) {
        if c[3] <= 0.0 {
            return;
        }
        let p = &mut self.px[y * self.w + x];
        for i in 0..3 {
            p[i] = p[i] * (1.0 - c[3].min(1.0)) + c[i];
        }
    }
    pub fn rgb(&self) -> Vec<u8> {
        self.px.iter().flat_map(|p| p.map(|v| v.round().clamp(0.0, 255.0) as u8)).collect()
    }
}
fn c3(c: [u8; 4]) -> [f32; 3] {
    [c[0] as f32, c[1] as f32, c[2] as f32]
}
fn sd_box(l: P, hw: f32, hh: f32) -> f32 {
    let q = [l[0].abs() - hw, l[1].abs() - hh];
    (q[0].max(0.0).hypot(q[1].max(0.0))) + q[0].max(q[1]).min(0.0)
}
fn sd_poly(p: P, v: &[P]) -> f32 {
    let n = v.len();
    let mut d = f32::MAX;
    let mut s = 1.0;
    let mut j = n - 1;
    for i in 0..n {
        let e = [v[j][0] - v[i][0], v[j][1] - v[i][1]];
        let w = [p[0] - v[i][0], p[1] - v[i][1]];
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-9)).clamp(0.0, 1.0);
        let b = [w[0] - e[0] * t, w[1] - e[1] * t];
        d = d.min(b[0] * b[0] + b[1] * b[1]);
        let c = [p[1] >= v[i][1], p[1] < v[j][1], e[0] * w[1] > e[1] * w[0]];
        if c.iter().all(|x| *x) || c.iter().all(|x| !*x) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt()
}
fn sd(o: &Obj, l: P) -> f32 {
    let (hw, hh) = (o.w / 2.0, o.h / 2.0);
    match o.kind {
        Kind::Round => {
            let r = round_r(o);
            sd_box(l, hw - r, hh - r) - r
        }
        Kind::Ellipse => {
            let k = (l[0] / hw).hypot(l[1] / hh);
            let g = (l[0] / (hw * hw)).hypot(l[1] / (hh * hh));
            if g < 1e-6 { -hw.min(hh) } else { k * (k - 1.0) / g }
        }
        Kind::Triangle | Kind::Star => sd_poly(l, &o.polygon()),
        _ => sd_box(l, hw, hh),
    }
}
fn span(cv: &Canvas, b: B, g: f32, s: f32) -> (usize, usize, usize, usize) {
    let c = |v: f32, m: usize| (v.max(0.0) as usize).min(m);
    (
        c(((b[0] - g) * s).floor(), cv.w),
        c(((b[1] - g) * s).floor(), cv.h),
        c(((b[2] + g) * s).ceil(), cv.w),
        c(((b[3] + g) * s).ceil(), cv.h),
    )
}
fn draw_sd(cv: &mut Canvas, s: f32, b: B, grow: f32, f: impl Fn(P) -> f32, col: [u8; 4], band: Option<f32>) {
    let (x0, y0, x1, y1) = span(cv, b, grow, s);
    let a = col[3] as f32 / 255.0;
    let c = c3(col);
    for y in y0..y1 {
        for x in x0..x1 {
            let d = f([(x as f32 + 0.5) / s, (y as f32 + 0.5) / s]) * s;
            let cov = match band {
                None => (0.5 - d).clamp(0.0, 1.0),
                Some(w) => (0.5 - d).clamp(0.0, 1.0) * (0.5 + d + w * s).clamp(0.0, 1.0),
            };
            cv.put(x, y, c, cov * a);
        }
    }
}
fn composite(cv: &mut Canvas, o: &Obj, s: f32, org: P, lw: usize, lh: usize, layer: &[[f32; 4]], alpha: f32) {
    if lw == 0 || lh == 0 {
        return;
    }
    let corners =
        [org, [org[0] + lw as f32 / s, org[1]], [org[0] + lw as f32 / s, org[1] + lh as f32 / s], [org[0], org[1] + lh as f32 / s]]
            .map(|l| o.to_world(l));
    let b = union(corners.iter().map(|p| [p[0], p[1], p[0], p[1]])).unwrap_or([0.0; 4]);
    let (x0, y0, x1, y1) = span(cv, b, 1.0, s);
    let at =
        |x: i64, y: i64| if x < 0 || y < 0 || x >= lw as i64 || y >= lh as i64 { [0.0; 4] } else { layer[y as usize * lw + x as usize] };
    for y in y0..y1 {
        for x in x0..x1 {
            let l = o.to_local([(x as f32 + 0.5) / s, (y as f32 + 0.5) / s]);
            let (fx, fy) = ((l[0] - org[0]) * s - 0.5, (l[1] - org[1]) * s - 0.5);
            if fx < -1.0 || fy < -1.0 || fx > lw as f32 || fy > lh as f32 {
                continue;
            }
            let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
            let (tx, ty) = (fx - ix as f32, fy - iy as f32);
            let (p00, p10, p01, p11) = (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1));
            let mut c = [0.0; 4];
            for i in 0..4 {
                c[i] = (p00[i] * (1.0 - tx) + p10[i] * tx) * (1.0 - ty) + (p01[i] * (1.0 - tx) + p11[i] * tx) * ty;
                c[i] *= alpha;
            }
            cv.over(x, y, c);
        }
    }
}
fn decode(bytes: &[u8]) -> Option<image::RgbaImage> {
    crate::imgfmt::load(bytes).ok().map(|i| i.to_rgba8())
}
fn draw_image(cv: &mut Canvas, o: &Obj, s: f32, img: &image::RgbaImage) {
    let (pw, ph) = ((o.w * s).round().max(1.0) as u32, (o.h * s).round().max(1.0) as u32);
    if pw > 8000 || ph > 8000 {
        return;
    }
    let r = image::imageops::resize(img, pw, ph, image::imageops::FilterType::Triangle);
    let layer: Vec<[f32; 4]> = r
        .pixels()
        .map(|p| {
            let a = p[3] as f32 / 255.0;
            [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, a]
        })
        .collect();
    composite(cv, o, s, [-o.w / 2.0, -o.h / 2.0], pw as usize, ph as usize, &layer, 1.0);
}
fn draw_text(cv: &mut Canvas, o: &Obj, s: f32, th: &Theme) {
    let (pieces, total) = layout(o, th);
    if pieces.is_empty() {
        return;
    }
    let p = pad(o);
    let avail_h = o.h - 2.0 * p;
    let voff = match o.valign {
        1 => (avail_h - total) / 2.0,
        2 => avail_h - total,
        _ => 0.0,
    };
    let m = o.size;
    let org = [-o.w / 2.0 - m, (-o.h / 2.0 + p + voff).min(-o.h / 2.0) - m];
    let lw = ((o.w + 2.0 * m) * s).ceil() as usize;
    let lh = ((o.h.max(total + 2.0 * p + voff.abs()) + 2.0 * m) * s).ceil() as usize;
    if lw * lh > 40_000_000 {
        return;
    }
    let mut cov = vec![0f32; lw * lh];
    let mut acc = vec![false; lw * lh];
    let face = face(o.font, th);
    for pc in &pieces {
        let Some(f) = font(face, pc.bold) else { continue };
        let sc = PxScale::from(o.size * s);
        let sf = f.as_scaled(sc);
        let (bx, by) = ((-o.w / 2.0 + p + pc.x - org[0]) * s, (-o.h / 2.0 + p + voff + pc.base - org[1]) * s);
        let mut x = bx;
        let mut prev = None;
        for c in pc.text.chars() {
            let g = sf.glyph_id(c);
            if let Some(q) = prev {
                x += sf.kern(q, g);
            }
            prev = Some(g);
            if let Some(og) = f.outline_glyph(g.with_scale_and_position(sc, point(x, by))) {
                let r = og.px_bounds();
                og.draw(|gx, gy, v| {
                    let yy = r.min.y as i64 + gy as i64;
                    let sh = if pc.italic { ((by - yy as f32) * 0.2).round() as i64 } else { 0 };
                    let xx = r.min.x as i64 + gx as i64 + sh;
                    if xx >= 0 && yy >= 0 && (xx as usize) < lw && (yy as usize) < lh {
                        let i = yy as usize * lw + xx as usize;
                        cov[i] = (cov[i] + v).min(1.0);
                        if pc.accent {
                            acc[i] = true;
                        }
                    }
                });
            }
            x += sf.h_advance(g);
        }
    }
    let (ink, ac) = (o.color.rgba(th), Col::T(3).rgba(th));
    let layer: Vec<[f32; 4]> = cov
        .iter()
        .zip(&acc)
        .map(|(v, a)| {
            let c = if *a { ac } else { ink };
            let al = v * c[3] as f32 / 255.0;
            [c[0] as f32 * al, c[1] as f32 * al, c[2] as f32 * al, al]
        })
        .collect();
    composite(cv, o, s, org, lw, lh, &layer, 1.0);
}
fn arrow_head(a: P, b: P, w: f32) -> Vec<P> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy).max(1e-3);
    let (ux, uy) = (dx / l, dy / l);
    let len = (w * 4.0).max(18.0);
    let half = len * 0.55;
    vec![b, [b[0] - ux * len - uy * half, b[1] - uy * len + ux * half], [b[0] - ux * len + uy * half, b[1] - uy * len - ux * half]]
}
pub fn line_end(o: &Obj) -> P {
    let (a, b) = o.ends();
    if o.kind != Kind::Arrow {
        return b;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy).max(1e-3);
    let k = ((o.stroke_w * 4.0).max(18.0) * 0.8).min(l);
    [b[0] - dx / l * k, b[1] - dy / l * k]
}
pub fn head(o: &Obj) -> Vec<P> {
    let (a, b) = o.ends();
    arrow_head(a, b, o.stroke_w)
}
pub fn draw_obj(cv: &mut Canvas, o: &Obj, s: f32, th: &Theme, imgs: &HashMap<String, image::RgbaImage>) {
    let b = o.aabb();
    if o.kind.is_line() {
        let (a, _) = o.ends();
        let e = line_end(o);
        let col = o.stroke.rgba(th);
        let w = o.stroke_w.max(1.0);
        draw_sd(cv, s, b, w + 40.0, |p| crate::util::geom::segment_distance(p, a, e) - w / 2.0, col, None);
        if o.kind == Kind::Arrow {
            let h = head(o);
            draw_sd(cv, s, b, w * 4.0 + 40.0, |p| sd_poly(p, &h), col, None);
        }
        return;
    }
    if o.kind == Kind::Image {
        if let Some(img) = imgs.get(&o.media) {
            draw_image(cv, o, s, img);
        }
    } else if o.kind != Kind::Text || o.fill.visible(th) || o.stroke.visible(th) {
        let g = 2.0;
        if o.fill.visible(th) {
            draw_sd(cv, s, b, g, |p| sd(o, o.to_local(p)), o.fill.rgba(th), None);
        }
        if o.stroke.visible(th) && o.stroke_w > 0.0 {
            draw_sd(cv, s, b, g, |p| sd(o, o.to_local(p)), o.stroke.rgba(th), Some(o.stroke_w));
        }
    }
    if o.kind.holds_text() && !o.text.is_empty() {
        draw_text(cv, o, s, th);
    }
}
pub fn bg_of(deck: &Deck, i: usize) -> Col {
    deck.slides.get(i).and_then(|s| s.bg).or(deck.bg).unwrap_or(Col::T(0))
}
pub fn render(deck: &Deck, i: usize, media: &Media, w: usize) -> Canvas {
    let th = theme(deck.theme);
    let s = w as f32 / SW;
    let h = (SH * s).round() as usize;
    let mut cv = Canvas { w, h, px: vec![c3(bg_of(deck, i).rgba(th)); w * h] };
    let Some(sl) = deck.slides.get(i) else { return cv };
    let mut imgs = HashMap::new();
    for k in deck.uses_media() {
        if let Some(img) = media.get(&k).and_then(|b| decode(b)) {
            imgs.insert(k, img);
        }
    }
    if sl.bg.is_none() {
        if let Some(img) = imgs.get(&deck.bg_media) {
            let o = cover(img.width() as f32, img.height() as f32);
            draw_image(&mut cv, &o, s, img);
        }
    }
    for o in &sl.objs {
        draw_obj(&mut cv, o, s, th, &imgs);
    }
    cv
}
pub fn cover(w: f32, h: f32) -> Obj {
    let k = (SW / w.max(1.0)).max(SH / h.max(1.0));
    let (w, h) = (w * k, h * k);
    Obj { kind: Kind::Image, x: (SW - w) / 2.0, y: (SH - h) / 2.0, w, h, ..Default::default() }
}
pub fn png_rgb(cv: &Canvas) -> Vec<u8> {
    crate::imgfmt::png(cv.w as u32, cv.h as u32, &cv.rgb(), image::ExtendedColorType::Rgb8).unwrap_or_default()
}

fn idat(png: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut i = 8;
    while i + 8 <= png.len() {
        let n = u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]) as usize;
        let t = &png[i + 4..i + 8];
        if t == b"IDAT" && i + 8 + n <= png.len() {
            out.extend_from_slice(&png[i + 8..i + 8 + n]);
        }
        i += 12 + n;
    }
    out
}
pub fn pdf(deck: &Deck, media: &Media, w: usize) -> Vec<u8> {
    let mut objs: Vec<Vec<u8>> = vec![];
    let n = deck.slides.len();
    let page = |k: usize| 3 + k * 3;
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: String = (0..n).map(|k| format!("{} 0 R ", page(k))).collect();
    objs.push(format!("<< /Type /Pages /Kids [{kids}] /Count {n} >>").into_bytes());
    for k in 0..n {
        let cv = render(deck, k, media, w);
        let data = idat(&png_rgb(&cv));
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 540] /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
                page(k) + 2,
                page(k) + 1
            )
            .into_bytes(),
        );
        let c = b"q 960 0 0 540 0 0 cm /Im0 Do Q";
        let mut o = format!("<< /Length {} >>\nstream\n", c.len()).into_bytes();
        o.extend_from_slice(c);
        o.extend_from_slice(b"\nendstream");
        objs.push(o);
        let mut o = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {w} >> /Length {} >>\nstream\n", data.len(), h = cv.h).into_bytes();
        o.extend_from_slice(&data);
        o.extend_from_slice(b"\nendstream");
        objs.push(o);
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

pub use crc32fast::hash as crc32;
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut cd) = (vec![], vec![]);
    let le16 = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let le32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());
    for (name, data) in files {
        let (crc, off, n) = (crc32(data), out.len() as u32, data.len() as u32);
        le32(&mut out, 0x0403_4b50);
        for v in [20, 0, 0, 0, 33] {
            le16(&mut out, v);
        }
        le32(&mut out, crc);
        le32(&mut out, n);
        le32(&mut out, n);
        le16(&mut out, name.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        le32(&mut cd, 0x0201_4b50);
        for v in [20, 20, 0, 0, 0, 33] {
            le16(&mut cd, v);
        }
        le32(&mut cd, crc);
        le32(&mut cd, n);
        le32(&mut cd, n);
        le16(&mut cd, name.len() as u16);
        for v in [0, 0, 0, 0] {
            le16(&mut cd, v);
        }
        le32(&mut cd, 0);
        le32(&mut cd, off);
        cd.extend_from_slice(name.as_bytes());
    }
    let (at, len) = (out.len() as u32, cd.len() as u32);
    out.extend_from_slice(&cd);
    le32(&mut out, 0x0605_4b50);
    for v in [0, 0, files.len() as u16, files.len() as u16] {
        le16(&mut out, v);
    }
    le32(&mut out, len);
    le32(&mut out, at);
    le16(&mut out, 0);
    out
}

pub use crate::util::text::xml_attr as esc;
const EMU: f32 = 6350.0;
fn hex(c: [u8; 4]) -> String {
    crate::util::color::ooxml_hex([c[0], c[1], c[2]])
}
fn solid(c: [u8; 4]) -> String {
    if c[3] == 0 {
        "<a:noFill/>".into()
    } else if c[3] == 255 {
        format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex(c))
    } else {
        format!("<a:solidFill><a:srgbClr val=\"{}\"><a:alpha val=\"{}\"/></a:srgbClr></a:solidFill>", hex(c), c[3] as u32 * 100000 / 255)
    }
}
pub fn typeface(face: u8) -> &'static str {
    match face {
        1 => "Chakra Petch",
        2 => "JetBrains Mono",
        _ => "Inter",
    }
}
fn e(v: f32) -> i64 {
    (v * EMU).round() as i64
}
fn xfrm(o: &Obj) -> String {
    let rot = ((o.rot.rem_euclid(360.0)) * 60000.0).round() as i64;
    let flip = if o.kind.is_line() && o.flip { " flipV=\"1\"" } else { "" };
    format!(
        "<a:xfrm{}{flip}><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>",
        if rot != 0 { format!(" rot=\"{rot}\"") } else { String::new() },
        e(o.x),
        e(o.y),
        e(o.w.max(0.0)),
        e(o.h.max(0.0))
    )
}
fn tx_body(o: &Obj, th: &Theme) -> String {
    let face = typeface(face(o.font, th));
    let col = solid(o.color.rgba(th));
    let sz = (o.size * 50.0).round() as i64;
    let ins = e(pad(o));
    let anchor = ["t", "ctr", "b"][o.valign.min(2) as usize];
    let algn = ["l", "ctr", "r"][o.align.min(2) as usize];
    let mut x = format!(
        "<p:txBody><a:bodyPr wrap=\"square\" lIns=\"{ins}\" tIns=\"{ins}\" rIns=\"{ins}\" bIns=\"{ins}\" anchor=\"{anchor}\" rtlCol=\"0\"><a:noAutofit/></a:bodyPr><a:lstStyle/>"
    );
    for p in o.text.split('\n') {
        let (lvl, t) = indent(p);
        let step = (o.size * 1.2 * EMU) as i64;
        let bu = match o.list {
            1 => format!(
                " marL=\"{}\" indent=\"{}\"><a:buFont typeface=\"Arial\"/><a:buChar char=\"&#8226;\"/></a:pPr>",
                (lvl as i64 + 1) * step,
                -step
            ),
            2 => format!(
                " marL=\"{}\" indent=\"{}\"><a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"arabicPeriod\"/></a:pPr>",
                (lvl as i64 + 1) * step,
                -step
            ),
            _ => format!(" marL=\"{}\" indent=\"0\"><a:buNone/></a:pPr>", lvl as i64 * step),
        };
        x += &format!("<a:p><a:pPr algn=\"{algn}\"{bu}");
        for (run, f) in spans(t) {
            if run.is_empty() {
                continue;
            }
            let (b, i) = (o.bold || f & 1 != 0, o.italic || f & 2 != 0);
            x += &format!(
                "<a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" b=\"{}\" i=\"{}\" dirty=\"0\">{col}<a:latin typeface=\"{face}\"/></a:rPr><a:t>{}</a:t></a:r>",
                b as u8,
                i as u8,
                esc(&run)
            );
        }
        x += &format!("<a:endParaRPr lang=\"en-US\" sz=\"{sz}\" dirty=\"0\"/></a:p>");
    }
    x + "</p:txBody>"
}
const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
fn rels(items: &[(String, &str, String)]) -> Vec<u8> {
    let mut x = format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for (id, kind, target) in items {
        x += &format!("<Relationship Id=\"{id}\" Type=\"{REL}/{kind}\" Target=\"{target}\"/>");
    }
    (x + "</Relationships>").into_bytes()
}
const TREE: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";
fn theme_xml(th: &Theme) -> String {
    let c = |i: usize| hex([th.c[i][0], th.c[i][1], th.c[i][2], 255]);
    let f = typeface(th.font);
    let accents: String =
        (1..=6).map(|k| format!("<a:accent{k}><a:srgbClr val=\"{}\"/></a:accent{k}>", if k % 2 == 1 { c(3) } else { c(4) })).collect();
    let fill = "<a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill>";
    let ln = |w: u32| format!("<a:ln w=\"{w}\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln>");
    format!(
        "{XML}<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"{n}\"><a:themeElements><a:clrScheme name=\"{n}\"><a:dk1><a:srgbClr val=\"{d}\"/></a:dk1><a:lt1><a:srgbClr val=\"{l}\"/></a:lt1><a:dk2><a:srgbClr val=\"{d}\"/></a:dk2><a:lt2><a:srgbClr val=\"{q}\"/></a:lt2>{accents}<a:hlink><a:srgbClr val=\"{a}\"/></a:hlink><a:folHlink><a:srgbClr val=\"{a}\"/></a:folHlink></a:clrScheme>\
<a:fontScheme name=\"{n}\"><a:majorFont><a:latin typeface=\"{f}\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont><a:minorFont><a:latin typeface=\"Inter\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme>\
<a:fmtScheme name=\"{n}\"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{l1}{l2}{l3}</a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>",
        n = th.name,
        d = c(1),
        l = c(0),
        q = c(2),
        a = c(3),
        l1 = ln(6350),
        l2 = ln(12700),
        l3 = ln(19050)
    )
}
pub fn pptx(deck: &Deck, media: &Media) -> Vec<u8> {
    let th = theme(deck.theme);
    let n = deck.slides.len();
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let ov = |part: &str, t: &str| {
        format!("<Override PartName=\"/{part}\" ContentType=\"application/vnd.openxmlformats-officedocument.{t}+xml\"/>")
    };
    let mut ct = format!(
        "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/>"
    );
    ct += &ov("ppt/presentation.xml", "presentationml.presentation.main");
    ct += &ov("ppt/slideMasters/slideMaster1.xml", "presentationml.slideMaster");
    ct += &ov("ppt/slideLayouts/slideLayout1.xml", "presentationml.slideLayout");
    ct += &ov("ppt/theme/theme1.xml", "theme");
    for i in 1..=n {
        ct += &ov(&format!("ppt/slides/slide{i}.xml"), "presentationml.slide");
    }
    files.push(("[Content_Types].xml".into(), (ct + "</Types>").into_bytes()));
    files.push(("_rels/.rels".into(), rels(&[("rId1".into(), "officeDocument", "ppt/presentation.xml".into())])));
    let ids: String = (0..n).map(|i| format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 256 + i, i + 2)).collect();
    files.push(("ppt/presentation.xml".into(), format!("{XML}<p:presentation {NS} saveSubsetFonts=\"1\"><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>").into_bytes()));
    let mut pr = vec![("rId1".to_string(), "slideMaster", "slideMasters/slideMaster1.xml".to_string())];
    for i in 0..n {
        pr.push((format!("rId{}", i + 2), "slide", format!("slides/slide{}.xml", i + 1)));
    }
    pr.push((format!("rId{}", n + 2), "theme", "theme/theme1.xml".into()));
    files.push(("ppt/_rels/presentation.xml.rels".into(), rels(&pr)));
    files.push(("ppt/slideMasters/slideMaster1.xml".into(), format!("{XML}<p:sldMaster {NS}><p:cSld><p:spTree>{TREE}</p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst></p:sldMaster>").into_bytes()));
    files.push((
        "ppt/slideMasters/_rels/slideMaster1.xml.rels".into(),
        rels(&[
            ("rId1".into(), "slideLayout", "../slideLayouts/slideLayout1.xml".into()),
            ("rId2".into(), "theme", "../theme/theme1.xml".into()),
        ]),
    ));
    files.push(("ppt/slideLayouts/slideLayout1.xml".into(), format!("{XML}<p:sldLayout {NS} type=\"blank\" preserve=\"1\"><p:cSld name=\"Blank\"><p:spTree>{TREE}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>").into_bytes()));
    files.push((
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(),
        rels(&[("rId1".into(), "slideMaster", "../slideMasters/slideMaster1.xml".into())]),
    ));
    files.push(("ppt/theme/theme1.xml".into(), theme_xml(th).into_bytes()));
    let mut pics: HashMap<String, String> = HashMap::new();
    for k in deck.uses_media() {
        if let Some(img) = media.get(&k).and_then(|b| decode(b)) {
            let name = format!("image{}.png", pics.len() + 1);
            files.push((
                format!("ppt/media/{name}"),
                crate::imgfmt::png(img.width(), img.height(), img.as_raw(), image::ExtendedColorType::Rgba8).unwrap_or_default(),
            ));
            pics.insert(k, name);
        }
    }
    for (i, s) in deck.slides.iter().enumerate() {
        let mut rl = vec![("rId1".to_string(), "slideLayout", "../slideLayouts/slideLayout1.xml".to_string())];
        let pic_rel = |key: &str, rl: &mut Vec<(String, &str, String)>| -> Option<String> {
            let name = pics.get(key)?;
            let id = format!("rId{}", rl.len() + 1);
            rl.push((id.clone(), "image", format!("../media/{name}")));
            Some(id)
        };
        let bg = match (s.bg, pic_rel(&deck.bg_media, &mut rl)) {
            (None, Some(id)) => format!(
                "<a:blipFill dpi=\"0\" rotWithShape=\"1\"><a:blip r:embed=\"{id}\"/><a:srcRect/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"
            ),
            _ => solid(bg_of(deck, i).rgba(th)),
        };
        let mut x = format!("{XML}<p:sld {NS}><p:cSld><p:bg><p:bgPr>{bg}<a:effectLst/></p:bgPr></p:bg><p:spTree>{TREE}");
        for (k, o) in s.objs.iter().enumerate() {
            let id = k + 2;
            let name = format!("{} {id}", o.kind.name());
            if o.kind == Kind::Image {
                let Some(r) = pic_rel(&o.media, &mut rl) else { continue };
                x += &format!(
                    "<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"{r}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
                    xfrm(o)
                );
                continue;
            }
            let geom = match o.kind {
                Kind::Round => "roundRect",
                Kind::Ellipse => "ellipse",
                Kind::Triangle => "triangle",
                Kind::Star => "star5",
                Kind::Line | Kind::Arrow => "line",
                _ => "rect",
            };
            let av = if o.kind == Kind::Round { format!("<a:gd name=\"adj\" fmla=\"val {}\"/>", 18000) } else { String::new() };
            let st = o.stroke.rgba(th);
            let ln = if st[3] == 0 || o.stroke_w <= 0.0 {
                "<a:ln><a:noFill/></a:ln>".to_string()
            } else {
                let end = if o.kind == Kind::Arrow {
                    if o.rev {
                        "<a:headEnd type=\"triangle\" w=\"med\" len=\"med\"/>"
                    } else {
                        "<a:tailEnd type=\"triangle\" w=\"med\" len=\"med\"/>"
                    }
                } else {
                    ""
                };
                format!("<a:ln w=\"{}\">{}{end}</a:ln>", e(o.stroke_w), solid(st))
            };
            let txb = if o.kind == Kind::Text { " txBox=\"1\"" } else { "" };
            x += &format!(
                "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr{txb}/><p:nvPr/></p:nvSpPr><p:spPr>{}<a:prstGeom prst=\"{geom}\"><a:avLst>{av}</a:avLst></a:prstGeom>{}{ln}</p:spPr>{}</p:sp>",
                xfrm(o),
                if o.kind.is_line() { "<a:noFill/>".into() } else { solid(o.fill.rgba(th)) },
                if o.kind.holds_text() { tx_body(o, th) } else { String::new() }
            );
        }
        x += "</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>";
        x += &match s.trans {
            1 => Some("<p:fade/>"),
            2 => Some("<p:push dir=\"l\"/>"),
            3 => Some("<p:wipe dir=\"l\"/>"),
            4 => Some("<p:zoom dir=\"in\"/>"),
            5 => Some("<p:cover dir=\"u\"/>"),
            6 => Some("<p:fade thruBlk=\"1\"/>"),
            _ => None,
        }
        .map_or_else(String::new, |t| format!("<p:transition spd=\"med\">{t}</p:transition>"));
        files.push((format!("ppt/slides/slide{}.xml", i + 1), (x + "</p:sld>").into_bytes()));
        files.push((format!("ppt/slides/_rels/slide{}.xml.rels", i + 1), rels(&rl)));
    }
    zip(&files)
}

pub use crate::util::text::b64;
fn mime(d: &[u8]) -> &'static str {
    if d.starts_with(b"\x89PNG") {
        "image/png"
    } else if d.starts_with(&[0xff, 0xd8]) {
        "image/jpeg"
    } else if d.starts_with(b"GIF") {
        "image/gif"
    } else if d.len() > 12 && &d[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}
fn css(c: [u8; 4]) -> String {
    format!("rgba({},{},{},{:.3})", c[0], c[1], c[2], c[3] as f32 / 255.0)
}
pub fn css_font(face: u8) -> &'static str {
    match face {
        1 => "'Chakra Petch','Inter',sans-serif",
        2 => "'JetBrains Mono',monospace",
        _ => "'Inter','Helvetica Neue',Arial,sans-serif",
    }
}
fn obj_html(o: &Obj, th: &Theme, media: &Media) -> String {
    let fmt = |v: f32| format!("{v:.1}");
    let mut x = format!(
        "<div class=\"o\" style=\"left:{}px;top:{}px;width:{}px;height:{}px;transform:rotate({}deg)\"",
        fmt(o.x),
        fmt(o.y),
        fmt(o.w),
        fmt(o.h),
        fmt(o.rot)
    );
    if o.build > 0 && o.step > 0 {
        x += &format!(" data-b=\"{}\" data-s=\"{}\"", o.build, o.step);
    }
    x += ">";
    let (f, s) = (o.fill.rgba(th), o.stroke.rgba(th));
    let sw = if s[3] > 0 { o.stroke_w } else { 0.0 };
    let svg = |inner: String| {
        format!(
            "<svg width=\"100%\" height=\"100%\" viewBox=\"0 0 {} {}\" preserveAspectRatio=\"none\" overflow=\"visible\">{inner}</svg>",
            fmt(o.w.max(0.1)),
            fmt(o.h.max(0.1))
        )
    };
    let paint = format!("fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"", css(f), css(s), fmt(sw));
    let i = sw / 2.0;
    match o.kind {
        Kind::Rect | Kind::Round => {
            x += &svg(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" {paint}/>",
                fmt(i),
                fmt(i),
                fmt((o.w - sw).max(0.0)),
                fmt((o.h - sw).max(0.0)),
                fmt(if o.kind == Kind::Round { (round_r(o) - i).max(0.0) } else { 0.0 })
            ))
        }
        Kind::Ellipse => {
            x += &svg(format!(
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {paint}/>",
                fmt(o.w / 2.0),
                fmt(o.h / 2.0),
                fmt((o.w / 2.0 - i).max(0.0)),
                fmt((o.h / 2.0 - i).max(0.0))
            ))
        }
        Kind::Triangle | Kind::Star => {
            let pts: String = o.polygon().iter().map(|p| format!("{},{} ", fmt(p[0] + o.w / 2.0), fmt(p[1] + o.h / 2.0))).collect();
            x += &svg(format!("<polygon points=\"{pts}\" {paint} stroke-linejoin=\"round\"/>"));
        }
        Kind::Line | Kind::Arrow => {
            let (a, _) = o.ends();
            let b = line_end(o);
            let l = |p: P| [p[0] - o.x, p[1] - o.y];
            let (a, b) = (l(a), l(b));
            let mut inner = format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
                fmt(a[0]),
                fmt(a[1]),
                fmt(b[0]),
                fmt(b[1]),
                css(s),
                fmt(o.stroke_w)
            );
            if o.kind == Kind::Arrow {
                let pts: String = head(o).iter().map(|p| format!("{},{} ", fmt(p[0] - o.x), fmt(p[1] - o.y))).collect();
                inner += &format!("<polygon points=\"{pts}\" fill=\"{}\"/>", css(s));
            }
            x +=
                &format!("<svg width=\"100%\" height=\"100%\" overflow=\"visible\" style=\"position:absolute;left:0;top:0\">{inner}</svg>");
        }
        Kind::Image => {
            if let Some(d) = media.get(&o.media) {
                x += &format!("<img src=\"data:{};base64,{}\" alt=\"\">", mime(d), b64(d));
            }
        }
        Kind::Text => {
            if f[3] > 0 || sw > 0.0 {
                x += &svg(format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {paint}/>",
                    fmt(i),
                    fmt(i),
                    fmt((o.w - sw).max(0.0)),
                    fmt((o.h - sw).max(0.0))
                ));
            }
        }
    }
    if o.kind.holds_text() && !o.text.is_empty() {
        let jc = ["flex-start", "center", "flex-end"][o.valign.min(2) as usize];
        let ta = ["left", "center", "right"][o.align.min(2) as usize];
        x += &format!(
            "<div class=\"t\" style=\"justify-content:{jc};text-align:{ta};padding:{}px;font-family:{};font-size:{}px;color:{};font-weight:{};font-style:{}\">",
            fmt(pad(o)),
            css_font(face(o.font, th)),
            fmt(o.size),
            css(o.color.rgba(th)),
            if o.bold { 600 } else { 400 },
            if o.italic { "italic" } else { "normal" }
        );
        let paras: Vec<&str> = o.text.split('\n').collect();
        for (k, p) in paras.iter().enumerate() {
            let (lvl, t) = indent(p);
            let mk = marker(o, &paras, k);
            let hang = mk.as_ref().map_or(0.0, |m| m.1);
            let inner: String = spans(t)
                .into_iter()
                .map(|(r, f)| {
                    let mut s = esc(&r);
                    if f & 2 != 0 {
                        s = format!("<i>{s}</i>");
                    }
                    if f & 1 != 0 {
                        s = format!("<b>{s}</b>");
                    }
                    s
                })
                .collect();
            let m = mk.map_or(String::new(), |m| {
                format!("<span class=\"m\" style=\"width:{hang}em;margin-left:-{hang}em\">{}</span>", esc(&m.0))
            });
            x += &format!(
                "<p style=\"padding-left:{}em\">{m}{}</p>",
                lvl as f32 * 1.2 + hang,
                if inner.is_empty() { "&nbsp;".into() } else { inner }
            );
        }
        x += "</div>";
    }
    x + "</div>"
}
pub fn html(deck: &Deck, media: &Media) -> String {
    let th = theme(deck.theme);
    let ac = css(Col::T(3).rgba(th));
    let bgimg = media.get(&deck.bg_media).map(|d| format!("url(data:{};base64,{})", mime(d), b64(d)));
    let mut body = String::new();
    for (i, s) in deck.slides.iter().enumerate() {
        let img = if s.bg.is_none() {
            bgimg.as_ref().map_or(String::new(), |u| format!(";background-image:{u};background-size:cover;background-position:center"))
        } else {
            String::new()
        };
        body += &format!("<section data-t=\"{}\" style=\"background-color:{}{img}\">", s.trans, css(bg_of(deck, i).rgba(th)));
        for o in &s.objs {
            body += &obj_html(o, th, media);
        }
        body += "</section>\n";
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>Slides</title><style>\n\
html,body{{margin:0;height:100%;background:#000;overflow:hidden}}#stage{{position:absolute;left:50%;top:50%;width:1920px;height:1080px;transform-origin:0 0;overflow:hidden}}\n\
section{{position:absolute;inset:0;visibility:hidden;overflow:hidden}}section.on{{visibility:visible}}\n\
.o{{position:absolute;box-sizing:border-box}}.o>svg{{position:absolute;left:0;top:0}}.o>img{{position:absolute;inset:0;width:100%;height:100%}}\n\
.t{{position:absolute;inset:0;display:flex;flex-direction:column;box-sizing:border-box;line-height:1.21}}.t p{{margin:0 0 .25em}}.t .m{{display:inline-block;color:{ac}}}\n\
.o[data-b]{{opacity:0}}.o[data-b].in{{opacity:1}}.o[data-b=\"2\"]{{transition:opacity .4s}}.o[data-b=\"3\"]{{transition:opacity .5s,translate .5s cubic-bezier(.2,.8,.2,1);translate:0 600px}}.o[data-b=\"3\"].in{{translate:0 0}}\n\
@media print{{html,body{{overflow:visible;height:auto}}#stage{{position:static;transform:none!important}}section{{position:relative;visibility:visible;page-break-after:always}}.o[data-b]{{opacity:1;translate:0 0}}}}\n\
</style></head><body><div id=\"stage\">\n{body}</div><script>\n\
const st=document.getElementById('stage'),S=[...document.querySelectorAll('section')];let i=0,shown=0;\n\
function fit(){{const k=Math.min(innerWidth/1920,innerHeight/1080);st.style.transform=`scale(${{k}}) translate(-50%,-50%)`;}}addEventListener('resize',fit);fit();\n\
const steps=s=>Math.max(0,...[...s.querySelectorAll('[data-s]')].map(e=>+e.dataset.s));\n\
function builds(){{S[i].querySelectorAll('[data-s]').forEach(e=>e.classList.toggle('in',+e.dataset.s<=shown));}}\n\
function show(n,anim,all){{const old=S[i];i=Math.max(0,Math.min(S.length-1,n));const s=S[i];shown=all?steps(s):0;S.forEach(e=>{{if(e!==s&&e!==old)e.classList.remove('on')}});builds();\n\
 s.getAnimations().forEach(a=>a.cancel());s.classList.add('on');const t=+s.dataset.t;\n\
 if(anim&&old!==s&&t){{const K={{1:[{{opacity:0}},{{opacity:1}}],2:[{{translate:'100% 0'}},{{translate:'0 0'}}],3:[{{clipPath:'inset(0 0 0 100%)'}},{{clipPath:'inset(0 0 0 0)'}}],4:[{{scale:.8,opacity:0}},{{scale:1,opacity:1}}],5:[{{translate:'0 100%'}},{{translate:'0 0'}}],6:[{{opacity:0}},{{opacity:0,offset:.5}},{{opacity:1}}]}};s.animate(K[t]||K[1],{{duration:500,easing:'ease-out'}});\n\
  if(t==2)old.animate([{{translate:'0 0'}},{{translate:'-100% 0'}}],{{duration:500,easing:'ease-out'}});if(t==6)old.animate([{{opacity:1}},{{opacity:0,offset:.5}},{{opacity:0}}],{{duration:500}});setTimeout(()=>{{if(S[i]!==old)old.classList.remove('on')}},500);}}else if(old!==s)old.classList.remove('on');}}\n\
function next(){{if(shown<steps(S[i])){{shown++;builds();}}else if(i<S.length-1)show(i+1,true,false);}}\n\
function prev(){{if(i>0)show(i-1,false,true);}}show(0,false,false);\n\
addEventListener('keydown',e=>{{if(['ArrowRight','ArrowDown','PageDown',' ','Enter'].includes(e.key))next();if(['ArrowLeft','ArrowUp','PageUp','Backspace'].includes(e.key))prev();if(e.key==='f')document.documentElement.requestFullscreen()}});addEventListener('click',next);\n\
</script></body></html>\n"
    )
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/present/tabs/present/export/tests.rs"]
mod tests;
