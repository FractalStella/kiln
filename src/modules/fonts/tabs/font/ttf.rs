#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: i16,
    pub y: i16,
    pub on: bool,
}
pub struct Glyph {
    pub ch: char,
    pub advance: u16,
    pub contours: Vec<Vec<Pt>>,
}
pub struct Info<'a> {
    pub family: &'a str,
    pub author: &'a str,
    /// The licences of what is in it that others made; empty when there is nothing.
    pub notice: &'a str,
    pub ascender: i16,
    pub descender: i16,
    pub line_gap: i16,
    pub cap_height: i16,
    pub x_height: i16,
}

pub const UPM: u16 = 1000;
/// `gsub` counts its offsets in 16 bits.
pub const MOST_LIGATURES: usize = 400;
/// The longest name a font file may have for PostScript.
const PS_NAME: usize = 63;

#[derive(Default)]
struct W(Vec<u8>);
impl W {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn i16(&mut self, v: i16) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn i64(&mut self, v: i64) {
        self.0.extend_from_slice(&v.to_be_bytes());
    }
    fn pad4(&mut self) {
        while self.0.len() % 4 != 0 {
            self.0.push(0);
        }
    }
}
fn checksum(b: &[u8]) -> u32 {
    let mut s = 0u32;
    for c in b.chunks(4) {
        let mut w = [0u8; 4];
        w[..c.len()].copy_from_slice(c);
        s = s.wrapping_add(u32::from_be_bytes(w));
    }
    s
}
fn bbox(g: &Glyph) -> Option<(i16, i16, i16, i16)> {
    let mut it = g.contours.iter().flatten();
    let f = it.next()?;
    let mut b = (f.x, f.y, f.x, f.y);
    for p in it {
        b = (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y));
    }
    Some(b)
}
fn glyph_bytes(g: &Glyph) -> Vec<u8> {
    let Some(b) = bbox(g) else { return vec![] };
    let mut w = W::default();
    w.i16(g.contours.len() as i16);
    w.i16(b.0);
    w.i16(b.1);
    w.i16(b.2);
    w.i16(b.3);
    let mut end = 0usize;
    for c in &g.contours {
        end += c.len();
        w.u16((end - 1) as u16);
    }
    w.u16(0);
    for p in g.contours.iter().flatten() {
        w.u8(p.on as u8);
    }
    let mut last = 0i16;
    for p in g.contours.iter().flatten() {
        w.i16(p.x.wrapping_sub(last));
        last = p.x;
    }
    let mut last = 0i16;
    for p in g.contours.iter().flatten() {
        w.i16(p.y.wrapping_sub(last));
        last = p.y;
    }
    w.pad4();
    w.0
}
fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
}

fn gsub(ligs: &[(Vec<u16>, u16)]) -> Vec<u8> {
    let mut sets: std::collections::BTreeMap<u16, Vec<&(Vec<u16>, u16)>> = Default::default();
    for l in ligs {
        sets.entry(l.0[0]).or_default().push(l);
    }
    for v in sets.values_mut() {
        v.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    }
    let mut sub = W::default();
    let n = sets.len() as u16;
    let mut body = W::default();
    let mut offs = vec![];
    for v in sets.values() {
        offs.push(6 + 2 * n + body.0.len() as u16);
        let mut set = W::default();
        set.u16(v.len() as u16);
        let mut ligb = W::default();
        for l in v {
            set.u16(2 + 2 * v.len() as u16 + ligb.0.len() as u16);
            ligb.u16(l.1);
            ligb.u16(l.0.len() as u16);
            for c in &l.0[1..] {
                ligb.u16(*c);
            }
        }
        body.0.extend(set.0);
        body.0.extend(ligb.0);
    }
    sub.u16(1);
    sub.u16(6 + 2 * n + body.0.len() as u16);
    sub.u16(n);
    for o in offs {
        sub.u16(o);
    }
    sub.0.extend(body.0);
    sub.u16(1);
    sub.u16(n);
    for g in sets.keys() {
        sub.u16(*g);
    }
    let mut w = W::default();
    w.u32(0x0001_0000);
    w.u16(10);
    w.u16(10 + 38);
    w.u16(10 + 38 + 14);
    w.u16(4);
    for tag in [b"DFLT", b"cyrl", b"grek", b"latn"] {
        w.0.extend_from_slice(tag);
        w.u16(26);
    }
    w.u16(4);
    w.u16(0);
    w.u16(0);
    w.u16(0xFFFF);
    w.u16(1);
    w.u16(0);
    w.u16(1);
    w.0.extend_from_slice(b"liga");
    w.u16(8);
    w.u16(0);
    w.u16(1);
    w.u16(0);
    w.u16(1);
    w.u16(4);
    w.u16(4);
    w.u16(0);
    w.u16(1);
    w.u16(8);
    w.0.extend(sub.0);
    w.0
}

/// The font's name as PostScript takes it: only plain letters and digits. A name without any (Japanese, Greek) is made of
/// its letters' codes, so that two fonts do not get the same one. Pure.
fn ps_name(family: &str) -> String {
    let style = "-Regular";
    let mut plain: String = family.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if plain.is_empty() {
        plain = family.chars().filter(|c| !c.is_whitespace()).map(|c| format!("u{:04X}", c as u32)).collect();
    }
    plain.truncate(PS_NAME - style.len());
    plain + style
}

pub fn build(info: &Info, mut glyphs: Vec<Glyph>, ligs: &[(Vec<char>, char)], kern: &[(char, char, i16)]) -> Vec<u8> {
    glyphs.retain(|g| g.ch != '\0');
    glyphs.sort_by_key(|g| g.ch as u32);
    glyphs.dedup_by_key(|g| g.ch as u32);
    for g in &mut glyphs {
        g.contours.retain(|c| c.len() >= 3 && c.len() < 60000);
    }
    let on = |x: i16, y: i16| Pt { x, y, on: true };
    let (bw, bh, t) = (500i16, info.cap_height.max(200), 50i16);
    let notdef = Glyph {
        ch: '\0',
        advance: 600,
        contours: vec![
            vec![on(50, 0), on(50, bh), on(50 + bw, bh), on(50 + bw, 0)],
            vec![on(50 + t, t), on(50 + bw - t, t), on(50 + bw - t, bh - t), on(50 + t, bh - t)],
        ],
    };
    glyphs.insert(0, notdef);
    let n = glyphs.len().min(65535);
    glyphs.truncate(n);

    let (mut glyf, mut loca, mut hmtx) = (W::default(), W::default(), W::default());
    let (mut fx0, mut fy0, mut fx1, mut fy1) = (i16::MAX, i16::MAX, i16::MIN, i16::MIN);
    let (mut adv_max, mut min_lsb, mut min_rsb, mut max_extent, mut max_pts, mut max_cont) =
        (0u16, i16::MAX, i16::MAX, i16::MIN, 0usize, 0usize);
    let (mut adv_sum, mut adv_n) = (0u64, 0u64);
    for g in &glyphs {
        loca.u32(glyf.0.len() as u32);
        glyf.0.extend(glyph_bytes(g));
        let lsb = match bbox(g) {
            Some(b) => {
                fx0 = fx0.min(b.0);
                fy0 = fy0.min(b.1);
                fx1 = fx1.max(b.2);
                fy1 = fy1.max(b.3);
                min_lsb = min_lsb.min(b.0);
                min_rsb = min_rsb.min((g.advance as i32 - b.2 as i32).clamp(-32768, 32767) as i16);
                max_extent = max_extent.max(b.2);
                b.0
            }
            None => 0,
        };
        hmtx.u16(g.advance);
        hmtx.i16(lsb);
        adv_max = adv_max.max(g.advance);
        if g.advance > 0 {
            adv_sum += g.advance as u64;
            adv_n += 1;
        }
        max_pts = max_pts.max(g.contours.iter().map(|c| c.len()).sum());
        max_cont = max_cont.max(g.contours.len());
    }
    loca.u32(glyf.0.len() as u32);
    if fx0 > fx1 {
        (fx0, fy0, fx1, fy1) = (0, 0, 0, 0);
        min_lsb = 0;
        min_rsb = 0;
        max_extent = 0;
    }
    // The line height is what the user set. Windows cuts off what stands out of its own two numbers, so those take in
    // everything that is drawn.
    let (asc, desc) = (info.ascender, info.descender);
    let (win_asc, win_desc) = (asc.max(fy1).max(0) as u16, (-(desc.min(fy0) as i32)).max(0) as u16);

    let map: Vec<(u32, u32)> = glyphs.iter().enumerate().skip(1).map(|(i, g)| (g.ch as u32, i as u32)).collect();
    let mut runs: Vec<(u32, u32, u32)> = vec![];
    for &(c, g) in &map {
        match runs.last_mut() {
            Some(r) if r.1 + 1 == c && r.2 + (r.1 - r.0) + 1 == g => r.1 = c,
            _ => runs.push((c, c, g)),
        }
    }
    let bmp: Vec<(u32, u32, u32)> = runs.iter().filter(|r| r.0 < 0xFFFF).map(|r| (r.0, r.1.min(0xFFFE), r.2)).collect();
    let mut f4 = W::default();
    let segs = bmp.len() as u16 + 1;
    let es = 15 - segs.leading_zeros() as u16;
    let sr = 2 * (1u16 << es);
    f4.u16(4);
    f4.u16(16 + 8 * segs);
    f4.u16(0);
    f4.u16(segs * 2);
    f4.u16(sr);
    f4.u16(es);
    f4.u16(segs * 2 - sr);
    for r in &bmp {
        f4.u16(r.1 as u16);
    }
    f4.u16(0xFFFF);
    f4.u16(0);
    for r in &bmp {
        f4.u16(r.0 as u16);
    }
    f4.u16(0xFFFF);
    for r in &bmp {
        f4.u16((r.2 as u16).wrapping_sub(r.0 as u16));
    }
    f4.u16(1);
    for _ in 0..segs {
        f4.u16(0);
    }
    let mut f12 = W::default();
    f12.u16(12);
    f12.u16(0);
    f12.u32(16 + 12 * runs.len() as u32);
    f12.u32(0);
    f12.u32(runs.len() as u32);
    for r in &runs {
        f12.u32(r.0);
        f12.u32(r.1);
        f12.u32(r.2);
    }
    let mut cmap = W::default();
    cmap.u16(0);
    cmap.u16(4);
    let (o4, o12) = (4 + 8 * 4, 4 + 8 * 4 + f4.0.len() as u32);
    for (pid, eid, off) in [(0u16, 3u16, o4), (0, 4, o12), (3, 1, o4), (3, 10, o12)] {
        cmap.u16(pid);
        cmap.u16(eid);
        cmap.u32(off);
    }
    cmap.0.extend(&f4.0);
    cmap.0.extend(&f12.0);

    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + 2_082_844_800;
    let mut head = W::default();
    head.u32(0x0001_0000);
    head.u32(0x0001_0000);
    head.u32(0);
    head.u32(0x5F0F_3CF5);
    head.u16(0x0003);
    head.u16(UPM);
    head.i64(now);
    head.i64(now);
    head.i16(fx0);
    head.i16(fy0);
    head.i16(fx1);
    head.i16(fy1);
    head.u16(0);
    head.u16(8);
    head.i16(2);
    head.i16(1);
    head.i16(0);
    let mut hhea = W::default();
    hhea.u32(0x0001_0000);
    hhea.i16(asc);
    hhea.i16(desc);
    hhea.i16(info.line_gap);
    hhea.u16(adv_max);
    hhea.i16(min_lsb);
    hhea.i16(min_rsb);
    hhea.i16(max_extent);
    hhea.i16(1);
    hhea.i16(0);
    hhea.i16(0);
    for _ in 0..4 {
        hhea.i16(0);
    }
    hhea.i16(0);
    hhea.u16(n as u16);
    let mut maxp = W::default();
    maxp.u32(0x0001_0000);
    maxp.u16(n as u16);
    maxp.u16(max_pts.min(65535) as u16);
    maxp.u16(max_cont.min(65535) as u16);
    maxp.u16(0);
    maxp.u16(0);
    maxp.u16(2);
    for _ in 0..8 {
        maxp.u16(0);
    }
    let has = |lo: u32, hi: u32| map.iter().any(|m| m.0 >= lo && m.0 <= hi);
    let mut uni1 = 0u32;
    for (bit, lo, hi) in [(0, 0x20, 0x7F), (1, 0x80, 0xFF), (2, 0x100, 0x17F), (7, 0x370, 0x3FF), (9, 0x400, 0x4FF)] {
        if has(lo, hi) {
            uni1 |= 1 << bit;
        }
    }
    let mut cp1 = 1u32;
    if has(0x100, 0x17F) {
        cp1 |= 2;
    }
    if has(0x400, 0x4FF) {
        cp1 |= 4;
    }
    if has(0x370, 0x3FF) {
        cp1 |= 8;
    }
    let (first, last) = (map.first().map_or(0x20, |m| m.0.min(0xFFFF)) as u16, map.last().map_or(0x20, |m| m.0.min(0xFFFF)) as u16);
    let gid = |c: char| map.binary_search_by_key(&(c as u32), |m| m.0).ok().map(|i| map[i].1 as u16);
    let mut seen = std::collections::HashSet::new();
    let lg: Vec<(Vec<u16>, u16)> = ligs
        .iter()
        .filter(|l| l.0.len() >= 2 && l.0.len() <= 8 && seen.insert(l.0.clone()))
        .filter_map(|l| Some((l.0.iter().map(|c| gid(*c)).collect::<Option<Vec<u16>>>()?, gid(l.1)?)))
        .take(MOST_LIGATURES)
        .collect();
    let pairs: Vec<(u16, u16, i16)> = kern.iter().filter_map(|&(a, b, by)| Some((gid(a)?, gid(b)?, by))).collect();
    // How many characters a program has to look at together: the longest ligature, or a pair.
    let context = lg.iter().map(|l| l.0.len() as u16).max().unwrap_or(1).max(if pairs.is_empty() { 1 } else { 2 });
    let mut os2 = W::default();
    os2.u16(4);
    os2.i16(if adv_n > 0 { (adv_sum / adv_n) as i16 } else { 500 });
    os2.u16(400);
    os2.u16(5);
    os2.u16(0);
    for v in [650, 600, 0, 75, 650, 600, 0, 350, 50, 250] {
        os2.i16(v);
    }
    os2.i16(0);
    for _ in 0..10 {
        os2.u8(0);
    }
    os2.u32(uni1);
    os2.u32(0);
    os2.u32(0);
    os2.u32(0);
    os2.0.extend_from_slice(b"KILN");
    os2.u16(0x00C0);
    os2.u16(first);
    os2.u16(last);
    os2.i16(asc);
    os2.i16(desc);
    os2.i16(info.line_gap);
    os2.u16(win_asc);
    os2.u16(win_desc);
    os2.u32(cp1);
    os2.u32(0);
    os2.i16(info.x_height);
    os2.i16(info.cap_height);
    os2.u16(0);
    os2.u16(0x20);
    os2.u16(context);
    let family = if info.family.trim().is_empty() { "Untitled" } else { info.family.trim() };
    let mut names: Vec<(u16, String)> = vec![
        (1, family.into()),
        (2, "Regular".into()),
        (3, format!("Kiln:{family}:Regular")),
        (4, family.into()),
        (5, "Version 1.000".into()),
        (6, ps_name(family)),
    ];
    if !info.author.trim().is_empty() {
        names.insert(0, (0, format!("Copyright (c) {}", info.author.trim())));
        names.push((9, info.author.trim().into()));
    }
    if !info.notice.is_empty() {
        names.push((13, info.notice.into()));
    }
    let mut name = W::default();
    let mut strings: Vec<u8> = vec![];
    name.u16(0);
    name.u16(names.len() as u16);
    name.u16(6 + 12 * names.len() as u16);
    for (id, s) in &names {
        let b = utf16(s);
        name.u16(3);
        name.u16(1);
        name.u16(0x409);
        name.u16(*id);
        name.u16(b.len() as u16);
        name.u16(strings.len() as u16);
        strings.extend(b);
    }
    name.0.extend(strings);
    let mut post = W::default();
    post.u32(0x0003_0000);
    post.u32(0);
    post.i16(-100);
    post.i16(50);
    post.u32(0);
    for _ in 0..4 {
        post.u32(0);
    }

    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = vec![
        (b"OS/2", os2.0),
        (b"cmap", cmap.0),
        (b"glyf", glyf.0),
        (b"head", head.0),
        (b"hhea", hhea.0),
        (b"hmtx", hmtx.0),
        (b"loca", loca.0),
        (b"maxp", maxp.0),
        (b"name", name.0),
        (b"post", post.0),
    ];
    if !lg.is_empty() {
        tables.push((b"GSUB", gsub(&lg)));
    }
    if !pairs.is_empty() {
        tables.push((b"kern", super::kern::table(pairs)));
    }
    // The directory is read by halves, so it is in order of the names.
    tables.sort_by_key(|t| *t.0);
    let nt = tables.len() as u16;
    let es = 15 - nt.leading_zeros() as u16;
    let sr = 16 * (1u16 << es);
    let mut f = W::default();
    f.u32(0x0001_0000);
    f.u16(nt);
    f.u16(sr);
    f.u16(es);
    f.u16(nt * 16 - sr);
    let mut off = 12 + 16 * tables.len() as u32;
    let mut head_at = 0usize;
    for (tag, data) in &mut tables {
        f.0.extend_from_slice(*tag);
        f.u32(checksum(data));
        f.u32(off);
        f.u32(data.len() as u32);
        if *tag == b"head" {
            head_at = off as usize;
        }
        while data.len() % 4 != 0 {
            data.push(0);
        }
        off += data.len() as u32;
    }
    for (_, data) in &tables {
        f.0.extend(data);
    }
    let adj = 0xB1B0_AFBAu32.wrapping_sub(checksum(&f.0));
    f.0[head_at + 8..head_at + 12].copy_from_slice(&adj.to_be_bytes());
    f.0
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/fonts/tabs/font/ttf/tests.rs"]
mod tests;
