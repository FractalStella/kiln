use crate::gfx::rig2d::model::Blend;

/// A layer or group mask: `a` covers x, y, w, h; outside it the mask is `init`.
#[derive(Clone)]
pub struct MaskPlane {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub a: Vec<u8>,
    pub init: u8,
    /// Kept but switched off: other programs show it greyed out and do not apply it.
    pub disabled: bool,
}

pub enum Node {
    Layer {
        name: String,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        rgba: Vec<u8>,
        opacity: f32,
        hidden: bool,
        blend: Blend,
        clipped: bool,
        mask: Option<MaskPlane>,
    },
    Group {
        name: String,
        children: Vec<Node>,
        open: bool,
        hidden: bool,
        opacity: f32,
        blend: Option<Blend>,
        mask: Option<MaskPlane>,
    },
}
impl Node {
    pub fn layer(name: &str, x: i32, y: i32, w: u32, h: u32, rgba: Vec<u8>) -> Self {
        Node::Layer { name: name.into(), x, y, w, h, rgba, opacity: 1.0, hidden: false, blend: Blend::Normal, clipped: false, mask: None }
    }
    pub fn empty(name: &str) -> Self {
        Node::layer(name, 0, 0, 0, 0, vec![])
    }
    pub fn group(name: &str, children: Vec<Node>) -> Self {
        Node::Group { name: name.into(), children, open: true, hidden: false, opacity: 1.0, blend: None, mask: None }
    }
}

pub fn blend_key(b: Blend) -> &'static [u8; 4] {
    use Blend::*;
    match b {
        Normal => b"norm",
        Darken => b"dark",
        Multiply => b"mul ",
        ColorBurn => b"idiv",
        LinearBurn => b"lbrn",
        Lighten => b"lite",
        Screen => b"scrn",
        ColorDodge => b"div ",
        LinearDodge => b"lddg",
        Overlay => b"over",
        SoftLight => b"sLit",
        HardLight => b"hLit",
        VividLight => b"vLit",
        LinearLight => b"lLit",
        PinLight => b"pLit",
        HardMix => b"hMix",
        Hue => b"hue ",
        Saturation => b"sat ",
        Color => b"colr",
        Luminosity => b"lum ",
        DarkerColor => b"dkCl",
        LighterColor => b"lgCl",
        Dissolve => b"diss",
        Difference => b"diff",
        Exclusion => b"smud",
        Subtract => b"fsub",
        Divide => b"fdiv",
        #[allow(unreachable_patterns)]
        _ => b"norm",
    }
}

struct Rec<'a> {
    name: &'a str,
    px: Option<(i32, i32, u32, u32, &'a [u8])>,
    opacity: u8,
    hidden: bool,
    blend: [u8; 4],
    divider: Option<u32>,
    clipped: bool,
    mask: Option<&'a MaskPlane>,
}

fn flatten<'a>(items: &'a [Node], out: &mut Vec<Rec<'a>>) {
    for it in items.iter().rev() {
        match it {
            Node::Layer { name, x, y, w, h, rgba, opacity, hidden, blend, clipped, mask } => out.push(Rec {
                clipped: *clipped,
                mask: mask.as_ref(),
                name,
                px: (*w > 0 && *h > 0 && rgba.len() >= (*w * *h * 4) as usize).then_some((*x, *y, *w, *h, &rgba[..])),
                opacity: op(*opacity),
                hidden: *hidden,
                blend: *blend_key(*blend),
                divider: None,
            }),
            Node::Group { name, children, open, hidden, opacity, blend, mask } => {
                out.push(Rec {
                    clipped: false,
                    mask: None,
                    name: "</Layer group>",
                    px: None,
                    opacity: 255,
                    hidden: false,
                    blend: *b"norm",
                    divider: Some(3),
                });
                flatten(children, out);
                out.push(Rec {
                    clipped: false,
                    mask: mask.as_ref(),
                    name,
                    px: None,
                    opacity: op(*opacity),
                    hidden: *hidden,
                    blend: blend.map_or(*b"pass", |b| *blend_key(b)),
                    divider: Some(if *open { 1 } else { 2 }),
                });
            }
        }
    }
}
fn op(o: f32) -> u8 {
    (o.clamp(0.0, 1.0) * 255.0).round() as u8
}
fn block(out: &mut Vec<u8>, key: &[u8; 4], mut data: Vec<u8>) {
    if data.len() % 2 == 1 {
        data.push(0);
    }
    out.extend_from_slice(b"8BIM");
    out.extend_from_slice(key);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend(data);
}

pub fn write(w: u32, h: u32, items: &[Node], composite: Option<&[u8]>) -> Vec<u8> {
    write_with(w, h, items, composite, &[])
}

/// The image resource that gives the print resolution, `dpi` pixels per inch both ways (ResolutionInfo, 0x03ED).
pub fn resolution_resource(dpi: u32) -> (u16, Vec<u8>) {
    let mut d = vec![];
    for _ in 0..2 {
        // 16.16 fixed point, then the unit (1, pixels per inch) and the unit the size is shown in (1, inches).
        d.extend_from_slice(&(dpi.min(u16::MAX as u32) << 16).to_be_bytes());
        d.extend_from_slice(&1u16.to_be_bytes());
        d.extend_from_slice(&1u16.to_be_bytes());
    }
    (0x03ED, d)
}

/// The image resource that carries the colour profile (ICC Profile, 0x040F).
pub fn icc_resource(icc: Vec<u8>) -> (u16, Vec<u8>) {
    (0x040F, icc)
}

/// `write` with image resources (resolution, colour profile), each an id and its data.
pub fn write_with(w: u32, h: u32, items: &[Node], composite: Option<&[u8]>, resources: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut res = vec![];
    for (id, data) in resources {
        res.extend_from_slice(b"8BIM");
        res.extend_from_slice(&id.to_be_bytes());
        // An empty name, as a Pascal string padded to an even length.
        res.extend_from_slice(&[0, 0]);
        res.extend_from_slice(&(data.len() as u32).to_be_bytes());
        res.extend_from_slice(data);
        if data.len() % 2 == 1 {
            res.push(0);
        }
    }
    let mut recs = vec![];
    flatten(items, &mut recs);
    let (mut rb, mut cb): (Vec<u8>, Vec<u8>) = (vec![], vec![]);
    for r in &recs {
        let (rect, planes): ([i32; 4], Vec<(i16, Vec<u8>)>) = match r.px {
            Some((x, y, lw, lh, px)) => {
                let n = (lw * lh) as usize;
                let ch = |c: usize| (0..n).map(|i| px[i * 4 + c]).collect::<Vec<u8>>();
                ([y, x, y + lh as i32, x + lw as i32], vec![(-1, ch(3)), (0, ch(0)), (1, ch(1)), (2, ch(2))])
            }
            None => ([0; 4], vec![(-1, vec![]), (0, vec![]), (1, vec![]), (2, vec![])]),
        };
        let mut planes = planes;
        if let Some(m) = r.mask.filter(|m| m.w > 0 && m.h > 0 && m.a.len() >= (m.w * m.h) as usize) {
            planes.push((-2, m.a[..(m.w * m.h) as usize].to_vec()));
        }
        for v in rect {
            rb.extend_from_slice(&v.to_be_bytes());
        }
        rb.extend_from_slice(&(planes.len() as u16).to_be_bytes());
        for (id, d) in &planes {
            rb.extend_from_slice(&id.to_be_bytes());
            rb.extend_from_slice(&(d.len() as u32 + 2).to_be_bytes());
            cb.extend_from_slice(&0u16.to_be_bytes());
            cb.extend_from_slice(d);
        }
        rb.extend_from_slice(b"8BIM");
        rb.extend_from_slice(&r.blend);
        let mut flags = if r.hidden { 0x02u8 } else { 0 };
        if r.divider.is_some() {
            flags |= 0x18;
        }
        rb.extend_from_slice(&[r.opacity, r.clipped as u8, flags, 0]);
        let mut extra = vec![];
        match r.mask.filter(|m| m.w > 0 && m.h > 0 && m.a.len() >= (m.w * m.h) as usize) {
            Some(m) => {
                extra.extend_from_slice(&20u32.to_be_bytes());
                for v in [m.y, m.x, m.y + m.h as i32, m.x + m.w as i32] {
                    extra.extend_from_slice(&v.to_be_bytes());
                }
                // Flags bit 1: the mask is disabled.
                extra.extend_from_slice(&[m.init, if m.disabled { 2 } else { 0 }, 0, 0]);
            }
            None => extra.extend_from_slice(&0u32.to_be_bytes()),
        }
        extra.extend_from_slice(&0u32.to_be_bytes());
        let nb: Vec<u8> = r.name.chars().map(|c| if c.is_ascii() { c as u8 } else { b'_' }).take(255).collect();
        let mut pas = vec![nb.len() as u8];
        pas.extend(&nb);
        while pas.len() % 4 != 0 {
            pas.push(0);
        }
        extra.extend(pas);
        let u: Vec<u16> = r.name.encode_utf16().collect();
        let mut lu = (u.len() as u32).to_be_bytes().to_vec();
        for c in u {
            lu.extend_from_slice(&c.to_be_bytes());
        }
        block(&mut extra, b"luni", lu);
        if let Some(d) = r.divider {
            let mut s = d.to_be_bytes().to_vec();
            if d != 3 {
                s.extend_from_slice(b"8BIM");
                s.extend_from_slice(&r.blend);
            }
            block(&mut extra, b"lsct", s);
        }
        rb.extend_from_slice(&(extra.len() as u32).to_be_bytes());
        rb.extend(extra);
    }
    let mut info = (recs.len() as i16).to_be_bytes().to_vec();
    info.extend(rb);
    info.extend(cb);
    if info.len() % 2 == 1 {
        info.push(0);
    }
    let mut lm = (info.len() as u32).to_be_bytes().to_vec();
    lm.extend(info);
    lm.extend_from_slice(&0u32.to_be_bytes());
    let mut out = b"8BPS".to_vec();
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&[0; 6]);
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&8u16.to_be_bytes());
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&(res.len() as u32).to_be_bytes());
    out.extend(res);
    out.extend_from_slice(&(lm.len() as u32).to_be_bytes());
    out.extend(lm);
    out.extend_from_slice(&0u16.to_be_bytes());
    let n = (w * h) as usize;
    for c in 0..3 {
        match composite {
            Some(p) if p.len() >= n * 4 => out.extend((0..n).map(|i| {
                let a = p[i * 4 + 3] as u32;
                ((p[i * 4 + c] as u32 * a + 255 * (255 - a)) / 255) as u8
            })),
            _ => out.extend(std::iter::repeat_n(255u8, n)),
        }
    }
    out
}

#[cfg(test)]
#[path = "../../tests/unit/formats/psd/tests.rs"]
mod tests;
