use super::doc::*;
use eframe::egui::{self, Color32, FontFamily, FontId, Galley, Pos2, Rect, Stroke, pos2, vec2};
use egui::text::{CCursor, LayoutJob, TextFormat};
use std::sync::Arc;

pub const INK: Color32 = crate::theme::PAPER_TEXT;
pub const SOFT: Color32 = crate::theme::a(crate::theme::PAPER_TEXT, 150);
// Links on the page use the dark accent: the light ACCENT is too faint on paper.
pub const LINK: Color32 = crate::theme::ACCENT_FILL;
pub const RULE: Color32 = crate::theme::a(crate::theme::PAPER_TEXT, 50);
pub const CODE_BG: Color32 = crate::theme::a(crate::theme::PAPER_TEXT, 13);
pub const PAPER: Color32 = crate::theme::PAPER;
pub use crate::ui::egui_util::rgb;

pub struct Base {
    pub size: f32,
    pub font: Font,
    pub bold: bool,
    pub italic: bool,
    pub color: Color32,
    pub before: f32,
    pub after: f32,
    pub spacing: f32,
}
pub fn base(k: Kind) -> Base {
    let b = |size, bold, before, after| Base { size, font: Font::Sans, bold, italic: false, color: INK, before, after, spacing: 1.15 };
    match k {
        Kind::Title => Base { spacing: 1.0, ..b(26.0, true, 0.0, 6.0) },
        Kind::Subtitle => Base { color: SOFT, ..b(15.0, false, 0.0, 14.0) },
        Kind::H1 => Base { spacing: 1.0, ..b(20.0, true, 18.0, 6.0) },
        Kind::H2 => Base { spacing: 1.0, ..b(16.0, true, 16.0, 4.0) },
        Kind::H3 => Base { spacing: 1.0, color: crate::theme::a(crate::theme::PAPER_TEXT, 220), ..b(13.0, true, 14.0, 4.0) },
        Kind::Body => b(11.0, false, 0.0, 8.0),
        Kind::Quote => Base { italic: true, color: crate::theme::a(crate::theme::PAPER_TEXT, 190), ..b(11.0, false, 4.0, 10.0) },
        Kind::Code => Base { font: Font::Mono, spacing: 1.0, ..b(10.0, false, 0.0, 0.0) },
    }
}
pub const LIST_STEP: f32 = 22.0;
pub fn para_spacing(p: &Para) -> f32 {
    if p.spacing > 0.0 { p.spacing } else { base(p.kind).spacing }
}
pub fn left_indent(p: &Para) -> f32 {
    p.indent
        + if p.list.is_some() { LIST_STEP * (p.level as f32 + 1.0) } else { 0.0 }
        + if p.kind == Kind::Quote { 16.0 } else { 0.0 }
        + if p.kind == Kind::Code { 8.0 } else { 0.0 }
}

static SERIF: std::sync::OnceLock<Option<(Vec<u8>, Option<Vec<u8>>)>> = std::sync::OnceLock::new();
fn find_serif() -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let pairs: &[(&str, &str)] = &[
        ("/usr/share/fonts/liberation/LiberationSerif-Regular.ttf", "/usr/share/fonts/liberation/LiberationSerif-Bold.ttf"),
        ("/usr/share/fonts/TTF/LiberationSerif-Regular.ttf", "/usr/share/fonts/TTF/LiberationSerif-Bold.ttf"),
        (
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
        ),
        ("/usr/share/fonts/noto/NotoSerif-Regular.ttf", "/usr/share/fonts/noto/NotoSerif-Bold.ttf"),
        ("/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSerif-Bold.ttf"),
        ("/usr/share/fonts/TTF/DejaVuSerif.ttf", "/usr/share/fonts/TTF/DejaVuSerif-Bold.ttf"),
        ("/usr/share/fonts/dejavu/DejaVuSerif.ttf", "/usr/share/fonts/dejavu/DejaVuSerif-Bold.ttf"),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"),
        ("C:\\Windows\\Fonts\\georgia.ttf", "C:\\Windows\\Fonts\\georgiab.ttf"),
        ("C:\\Windows\\Fonts\\times.ttf", "C:\\Windows\\Fonts\\timesbd.ttf"),
        ("/System/Library/Fonts/Supplemental/Georgia.ttf", "/System/Library/Fonts/Supplemental/Georgia Bold.ttf"),
    ];
    pairs.iter().find_map(|(r, b)| {
        std::fs::read(r)
            .ok()
            .filter(|d| ab_glyph::FontRef::try_from_slice(d).is_ok())
            .map(|d| (d, std::fs::read(b).ok().filter(|d| ab_glyph::FontRef::try_from_slice(d).is_ok())))
    })
}
fn serif_family(bold: bool) -> FontFamily {
    FontFamily::Name(if bold { "scribe-serif-b" } else { "scribe-serif" }.into())
}
pub fn has_serif() -> bool {
    SERIF.get_or_init(find_serif).is_some()
}
pub fn ensure_fonts(ctx: &egui::Context) -> bool {
    if !has_serif() {
        return false;
    }
    let ok = ctx.fonts(|f| f.definitions().families.contains_key(&serif_family(false)));
    if !ok && let Some(Some((reg, bold))) = SERIF.get() {
        let mut defs = ctx.fonts(|f| f.definitions().clone());
        defs.font_data.insert("scribe-serif".into(), egui::FontData::from_owned(reg.clone()).into());
        if let Some(b) = bold {
            defs.font_data.insert("scribe-serif-b".into(), egui::FontData::from_owned(b.clone()).into());
        }
        defs.families.insert(serif_family(false), vec!["scribe-serif".into(), "inter".into(), "jbmono".into()]);
        defs.families.insert(
            serif_family(true),
            vec![if bold.is_some() { "scribe-serif-b" } else { "scribe-serif" }.into(), "inter-med".into(), "jbmono".into()],
        );
        ctx.set_fonts(defs);
    }
    ok
}
thread_local! { static SERIF_OK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn begin_frame(ctx: &egui::Context) {
    let ok = ensure_fonts(ctx);
    SERIF_OK.with(|c| c.set(ok));
    super::faces::begin_frame(ctx);
}
pub fn family(font: Font, bold: bool) -> FontFamily {
    match font {
        Font::Sans => {
            if bold {
                FontFamily::Name("semibold".into())
            } else {
                FontFamily::Proportional
            }
        }
        Font::Display => FontFamily::Name(if bold { "logo" } else { "display" }.into()),
        Font::Mono => FontFamily::Monospace,
        Font::Serif => {
            if SERIF_OK.with(|c| c.get()) {
                serif_family(bold)
            } else {
                family(Font::Sans, bold)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub face: Option<String>,
    pub size: f32,
    pub font: Font,
    pub bold: bool,
    pub italic: bool,
    pub color: Color32,
    pub underline: bool,
    pub strike: bool,
    pub script: i8,
    pub highlight: Option<Color32>,
    pub link: Option<String>,
}
pub fn look(p: &Para, st: &Style) -> Look {
    let b = base(p.kind);
    let link = st.link.clone().filter(|l| !l.is_empty());
    let color = if p.checked && p.list == Some(ListKind::Check) {
        SOFT
    } else {
        st.color.map(rgb).unwrap_or(if link.is_some() { LINK } else { b.color })
    };
    Look {
        face: st.face.clone().filter(|f| !f.is_empty()),
        size: st.size.unwrap_or(b.size).clamp(4.0, 200.0),
        font: st.font.unwrap_or(b.font),
        bold: st.bold || b.bold,
        italic: st.italic || b.italic,
        color,
        underline: st.underline || link.is_some(),
        strike: st.strike || (p.checked && p.list == Some(ListKind::Check)),
        script: st.script,
        highlight: st.highlight.map(rgb),
        link,
    }
}
fn format(p: &Para, st: &Style, s: f32) -> TextFormat {
    let l = look(p, st);
    let px = l.size * s * if l.script != 0 { 0.62 } else { 1.0 };
    let line = (l.size * s * 1.2 * para_spacing(p)).max(1.0);
    TextFormat {
        font_id: FontId::new(px, l.face.as_deref().and_then(|f| super::faces::family(f, l.bold)).unwrap_or_else(|| family(l.font, l.bold))),
        color: l.color,
        italics: l.italic,
        background: l.highlight.unwrap_or(Color32::TRANSPARENT),
        underline: if l.underline { Stroke::new((l.size * s / 15.0).max(1.0), l.color) } else { Stroke::NONE },
        strikethrough: if l.strike { Stroke::new((l.size * s / 15.0).max(1.0), l.color) } else { Stroke::NONE },
        valign: match l.script {
            1 => egui::Align::TOP,
            -1 => egui::Align::BOTTOM,
            _ => egui::Align::Center,
        },
        line_height: if l.script == 0 { Some(line) } else { None },
        ..Default::default()
    }
}
pub fn job(p: &Para, s: f32, width: f32) -> LayoutJob {
    let mut j = LayoutJob::default();
    j.wrap.max_width = width.max(8.0);
    j.halign = match p.align {
        Align::Center => egui::Align::Center,
        Align::Right => egui::Align::RIGHT,
        _ => egui::Align::LEFT,
    };
    j.justify = p.align == Align::Justify;
    let lead = (p.first * s).max(0.0);
    if p.is_empty() {
        j.append(" ", lead, format(p, &p.style_at(0), s));
    } else {
        for (i, r) in p.runs.iter().enumerate() {
            j.append(&r.text, if i == 0 { lead } else { 0.0 }, format(p, &r.style, s));
        }
    }
    j
}
pub fn row_starts(g: &Galley) -> Vec<usize> {
    let mut v = Vec::with_capacity(g.rows.len() + 1);
    let mut at = 0;
    for r in &g.rows {
        v.push(at);
        at += r.row.glyphs.len() + r.ends_with_newline as usize;
    }
    v.push(at);
    v
}

#[derive(Clone)]
pub struct Frag {
    pub id: Pid,
    pub galley: Arc<Galley>,
    pub starts: Arc<Vec<usize>>,
    pub len: usize,
    pub origin: Pos2,
    pub rows: std::ops::Range<usize>,
    pub clip: Rect,
    pub page: usize,
}
pub enum Deco {
    Fill(Rect, Color32),
    Line([Pos2; 2], Stroke),
    Frame(Rect, Stroke),
    Bullet(Pos2, f32, u8, Color32),
    Label(Pos2, Arc<Galley>),
    Check(Rect, bool, usize),
    Image(usize, Rect),
}
pub struct Flow {
    pub scale: f32,
    pub pages: Vec<Rect>,
    pub frags: Vec<Frag>,
    pub decos: Vec<(usize, Deco)>,
    pub atoms: Vec<(usize, Rect, usize)>,
    pub cells: Vec<(Pid, Rect)>,
    pub order: Vec<Pid>,
    pub block_y: Vec<f32>,
    pub size: egui::Vec2,
    pub content: Vec<Rect>,
}

pub fn roman(mut n: usize) -> String {
    let t = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut o = String::new();
    for (v, s) in t {
        while n >= v {
            o += s;
            n -= v;
        }
    }
    o
}
pub fn alpha(n: usize) -> String {
    let mut n = n;
    let mut o = vec![];
    while n > 0 {
        n -= 1;
        o.push((b'a' + (n % 26) as u8) as char);
        n /= 26;
    }
    o.iter().rev().collect()
}
pub fn number_label(n: usize, level: u8) -> String {
    match level % 3 {
        0 => format!("{n}."),
        1 => format!("{}.", alpha(n)),
        _ => format!("{}.", roman(n)),
    }
}

#[allow(unused_assignments)]
pub fn flow(ctx: &egui::Context, doc: &Doc, s: f32, origin: Pos2, gap: f32) -> Flow {
    let (pw, ph) = doc.page.size();
    let [mt, mr, mb, ml] = doc.page.margins;
    let cw = doc.page.content_w();
    let lay = |j: LayoutJob| ctx.fonts_mut(|f| f.layout_job(j));
    let page_rect = |i: usize| Rect::from_min_size(pos2(origin.x, origin.y + i as f32 * (ph * s + gap)), vec2(pw * s, ph * s));
    let content = |i: usize| {
        let r = page_rect(i);
        Rect::from_min_max(pos2(r.min.x + ml * s, r.min.y + mt * s), pos2(r.max.x - mr * s, r.max.y - mb.min(ph - mt - 36.0) * s))
    };
    let mut f = Flow {
        scale: s,
        pages: vec![page_rect(0)],
        frags: vec![],
        decos: vec![],
        atoms: vec![],
        cells: vec![],
        order: vec![],
        block_y: vec![],
        size: egui::Vec2::ZERO,
        content: vec![content(0)],
    };
    let (mut page, mut y, mut prev_after, mut fresh) = (0usize, content(0).min.y, 0.0f32, true);
    let mut counters = [0usize; 9];
    macro_rules! new_page {
        () => {{
            page += 1;
            f.pages.push(page_rect(page));
            f.content.push(content(page));
            y = content(page).min.y;
            fresh = true;
        }};
    }
    for (bi, block) in doc.blocks.iter().enumerate() {
        match block {
            Block::Para(p) => {
                let b = base(p.kind);
                if p.page_break && !fresh {
                    new_page!();
                }
                let before = p.before.unwrap_or(b.before) * s;
                let after = p.after.unwrap_or(b.after) * s;
                if !fresh {
                    y += before.max(prev_after);
                }
                let ind = left_indent(p) * s;
                let width = cw * s - ind - if p.kind == Kind::Code { 8.0 * s } else { 0.0 };
                let g = lay(job(p, s, width));
                let starts = Arc::new(row_starts(&g));
                let len = p.len();
                let c = content(page);
                if p.kind.level() > 0 && !fresh && y + g.size().y + b.size * s * 2.5 > c.max.y {
                    new_page!();
                }
                f.block_y.push(y);
                let x = content(page).min.x
                    + ind
                    + match p.align {
                        Align::Center => width * 0.5,
                        Align::Right => width,
                        _ => 0.0,
                    };
                let first_frag = f.frags.len();
                let (mut r0, mut fy) = (0usize, y);
                for r in 0..g.rows.len() {
                    let bottom = fy + (g.rows[r].max_y() - g.rows[r0].min_y());
                    if bottom > content(page).max.y + 0.5 && !(fresh && r == r0) {
                        if r > r0 {
                            f.frags.push(Frag {
                                id: Pid::top(bi),
                                galley: g.clone(),
                                starts: starts.clone(),
                                len,
                                origin: pos2(x, fy - g.rows[r0].min_y()),
                                rows: r0..r,
                                clip: Rect::NOTHING,
                                page,
                            });
                        }
                        new_page!();
                        r0 = r;
                        fy = y;
                    }
                    fresh = false;
                }
                let n = g.rows.len().max(1);
                f.frags.push(Frag {
                    id: Pid::top(bi),
                    galley: g.clone(),
                    starts: starts.clone(),
                    len,
                    origin: pos2(x, fy - g.rows.get(r0).map_or(0.0, |r| r.min_y())),
                    rows: r0..n,
                    clip: Rect::NOTHING,
                    page,
                });
                y = fy + g.rows.last().map_or(0.0, |r| r.max_y()) - g.rows.get(r0).map_or(0.0, |r| r.min_y());
                prev_after = after;
                f.order.push(Pid::top(bi));
                let first_row = g.rows.first().map(|r| r.rect()).unwrap_or(Rect::ZERO);
                for k in first_frag..f.frags.len() {
                    let fr = &mut f.frags[k];
                    let (a, z) = (fr.rows.start, fr.rows.end.min(g.rows.len()));
                    let top = fr.origin.y + g.rows.get(a).map_or(0.0, |r| r.min_y());
                    let bot = fr.origin.y + g.rows.get(z.max(1) - 1).map_or(0.0, |r| r.max_y());
                    let cr = content(fr.page);
                    fr.clip = Rect::from_min_max(pos2(cr.min.x - 40.0 * s, top - 1.0), pos2(cr.max.x + 40.0 * s, bot + 1.0));
                    let pg = fr.page;
                    if p.kind == Kind::Code {
                        f.decos.push((
                            pg,
                            Deco::Fill(
                                Rect::from_min_max(pos2(cr.min.x + p.indent * s, top - 4.0 * s), pos2(cr.max.x, bot + 4.0 * s)),
                                CODE_BG,
                            ),
                        ));
                    }
                    if p.kind == Kind::Quote {
                        let bx = cr.min.x + (p.indent + 4.0) * s;
                        f.decos.push((
                            pg,
                            Deco::Line(
                                [pos2(bx, top + 1.0), pos2(bx, bot - 1.0)],
                                Stroke::new(3.0 * s, crate::theme::a(crate::theme::ACCENT_FILL, 140)),
                            ),
                        ));
                    }
                }
                match p.list {
                    Some(kind) => {
                        let lvl = p.level.min(8) as usize;
                        let fr = &f.frags[first_frag];
                        let row = first_row.translate(fr.origin.to_vec2());
                        let ml = content(fr.page).min.x + (p.indent + LIST_STEP * p.level as f32) * s;
                        let l = look(p, &p.style_at(0));
                        let sz = l.size * s;
                        let cy = row.center().y;
                        match kind {
                            ListKind::Bullet => {
                                counters[lvl] = 0;
                                f.decos.push((fr.page, Deco::Bullet(pos2(ml + LIST_STEP * s * 0.45, cy), sz * 0.17, p.level, l.color)));
                            }
                            ListKind::Check => {
                                counters[lvl] = 0;
                                let r = Rect::from_center_size(pos2(ml + LIST_STEP * s * 0.45, cy), egui::Vec2::splat(sz * 0.95));
                                f.decos.push((fr.page, Deco::Check(r, p.checked, bi)));
                            }
                            ListKind::Number => {
                                counters[lvl] += 1;
                                let label = number_label(counters[lvl], p.level);
                                let mut j = LayoutJob::default();
                                j.append(
                                    &label,
                                    0.0,
                                    TextFormat {
                                        font_id: FontId::new(sz, family(l.font, false)),
                                        color: if p.checked { SOFT } else { look(p, &Style::default()).color },
                                        ..Default::default()
                                    },
                                );
                                let lg = lay(j);
                                f.decos.push((
                                    fr.page,
                                    Deco::Label(pos2(ml + LIST_STEP * s - 5.0 * s - lg.size().x, cy - lg.size().y * 0.5), lg),
                                ));
                            }
                        }
                        for c in counters.iter_mut().skip(lvl + 1) {
                            *c = 0;
                        }
                    }
                    None => counters = [0; 9],
                }
            }
            Block::Table(t) => {
                counters = [0; 9];
                if !fresh {
                    y += prev_after.max(6.0 * s);
                }
                f.block_y.push(y);
                let cols = t.cols();
                let total: f32 = t.widths.iter().take(cols).sum::<f32>().max(0.01);
                let pad = 5.0 * s;
                for (ri, row) in t.rows.iter().enumerate() {
                    let mut gs = vec![];
                    let mut h = 0.0f32;
                    let mut cx = 0.0;
                    for ci in 0..cols {
                        let w = cw * s * t.widths.get(ci).copied().unwrap_or(1.0) / total;
                        let p = row.get(ci).cloned().unwrap_or_default();
                        let g = lay(job(&p, s, w - 2.0 * pad));
                        h = h.max(g.size().y + 2.0 * pad);
                        gs.push((cx, w, g, p));
                        cx += w;
                    }
                    if y + h > content(page).max.y && !fresh {
                        new_page!();
                    }
                    fresh = false;
                    let c = content(page);
                    for (ci, (cx, w, g, p)) in gs.into_iter().enumerate() {
                        let rect = Rect::from_min_size(pos2(c.min.x + cx, y), vec2(w, h));
                        let id = Pid { block: bi, cell: Some((ri, ci)) };
                        if t.header && ri == 0 {
                            f.decos.push((page, Deco::Fill(rect, CODE_BG)));
                        }
                        f.decos.push((page, Deco::Frame(rect, Stroke::new(1.0f32.max(s * 0.75), RULE))));
                        let ax = rect.min.x
                            + pad
                            + match p.align {
                                Align::Center => w * 0.5 - pad,
                                Align::Right => w - 2.0 * pad,
                                _ => 0.0,
                            };
                        let starts = Arc::new(row_starts(&g));
                        let n = g.rows.len();
                        f.frags.push(Frag { id, len: p.len(), starts, origin: pos2(ax, y + pad), rows: 0..n, clip: rect, page, galley: g });
                        f.cells.push((id, rect));
                        f.order.push(id);
                    }
                    y += h;
                }
                prev_after = 10.0 * s;
            }
            Block::Image(im) => {
                counters = [0; 9];
                if !fresh {
                    y += prev_after.max(6.0 * s);
                }
                let c = content(page);
                let (mut w, mut h) = (im.w.max(8.0) * s, im.h.max(8.0) * s);
                if w > c.width() {
                    h *= c.width() / w;
                    w = c.width();
                }
                if h > c.height() {
                    w *= c.height() / h;
                    h = c.height();
                }
                if y + h > c.max.y && !fresh {
                    new_page!();
                }
                fresh = false;
                f.block_y.push(y);
                let c = content(page);
                let x = match im.align {
                    Align::Center => c.center().x - w * 0.5,
                    Align::Right => c.max.x - w,
                    _ => c.min.x,
                };
                let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
                f.decos.push((page, Deco::Image(bi, r)));
                f.atoms.push((bi, r, page));
                y += h;
                prev_after = 8.0 * s;
            }
            Block::Rule => {
                counters = [0; 9];
                if !fresh {
                    y += prev_after.max(4.0 * s);
                }
                if y + 12.0 * s > content(page).max.y {
                    new_page!();
                }
                fresh = false;
                f.block_y.push(y);
                let c = content(page);
                let r = Rect::from_min_size(pos2(c.min.x, y), vec2(c.width(), 12.0 * s));
                f.decos.push((
                    page,
                    Deco::Line([pos2(r.min.x, r.center().y), pos2(r.max.x, r.center().y)], Stroke::new((0.75 * s).max(1.0), RULE)),
                ));
                f.atoms.push((bi, r, page));
                y += 12.0 * s;
                prev_after = 6.0 * s;
            }
        }
    }
    let n = f.pages.len();
    let small = |t: &str| {
        let mut j = LayoutJob::default();
        j.append(t, 0.0, TextFormat { font_id: FontId::new(9.0 * s, FontFamily::Proportional), color: SOFT, ..Default::default() });
        lay(j)
    };
    for i in 0..n {
        let (pr, c) = (f.pages[i], f.content[i]);
        let fill = |t: &str| t.replace("{page}", &(i + 1).to_string()).replace("{pages}", &n.to_string());
        if !doc.header.trim().is_empty() {
            let g = small(&fill(doc.header.trim()));
            f.decos.push((i, Deco::Label(pos2(c.min.x, pr.min.y + mt * s * 0.5 - g.size().y * 0.5), g)));
        }
        let fy = pr.max.y - mb * s * 0.5;
        if !doc.footer.trim().is_empty() {
            let g = small(&fill(doc.footer.trim()));
            f.decos.push((i, Deco::Label(pos2(c.min.x, fy - g.size().y * 0.5), g)));
        }
        if doc.page_numbers {
            let g = small(&format!("{}", i + 1));
            f.decos.push((i, Deco::Label(pos2(c.max.x - g.size().x, fy - g.size().y * 0.5), g)));
        }
    }
    f.size = vec2(pw * s, f.pages.last().map_or(0.0, |r| r.max.y) - origin.y);
    f
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Text(Pos),
    Atom(usize),
    Check(usize),
}
impl Flow {
    pub fn page_at(&self, p: Pos2) -> usize {
        self.pages.iter().position(|r| p.y <= r.max.y).unwrap_or(self.pages.len().saturating_sub(1))
    }
    fn offset_in(fr: &Frag, p: Pos2) -> usize {
        let g = &fr.galley;
        let (a, z) = (fr.rows.start, fr.rows.end.min(g.rows.len()).max(fr.rows.start + 1).min(g.rows.len()));
        let mut local = p - fr.origin;
        if let (Some(r0), Some(r1)) = (g.rows.get(a), g.rows.get(z.saturating_sub(1))) {
            local.y = local.y.clamp(r0.min_y() + 0.5, r1.max_y() - 0.5);
        }
        g.cursor_from_pos(local).index.0.min(fr.len)
    }
    pub fn hit(&self, p: Pos2) -> Option<Hit> {
        let page = self.page_at(p);
        for (b, r) in
            self.decos.iter().filter(|d| d.0 == page).filter_map(|d| if let Deco::Check(r, _, b) = &d.1 { Some((*b, *r)) } else { None })
        {
            if r.expand(3.0).contains(p) {
                return Some(Hit::Check(b));
            }
        }
        if let Some(a) = self.atoms.iter().find(|a| a.2 == page && a.1.contains(p)) {
            return Some(Hit::Atom(a.0));
        }
        if let Some((id, _)) = self.cells.iter().find(|c| c.1.contains(p)) {
            if let Some(fr) = self.frags.iter().find(|f| f.id == *id) {
                return Some(Hit::Text(Pos { p: *id, off: Self::offset_in(fr, p) }));
            }
        }
        let fr = self.frags.iter().filter(|f| f.page == page && f.id.cell.is_none()).min_by(|a, b| {
            let d = |f: &Frag| {
                if p.y < f.clip.min.y {
                    f.clip.min.y - p.y
                } else if p.y > f.clip.max.y {
                    p.y - f.clip.max.y
                } else {
                    0.0
                }
            };
            d(a).total_cmp(&d(b))
        })?;
        Some(Hit::Text(Pos { p: fr.id, off: Self::offset_in(fr, p) }))
    }
    pub fn locate(&self, id: Pid, off: usize) -> Option<(&Frag, usize)> {
        let mut best = None;
        for fr in self.frags.iter().filter(|f| f.id == id) {
            let g = &fr.galley;
            let c = g.pos_from_cursor(CCursor::new(off));
            let row = g.rows.iter().position(|r| c.center().y >= r.min_y() - 0.01 && c.center().y <= r.max_y() + 0.01).unwrap_or(0);
            if fr.rows.contains(&row) || (best.is_none() && row >= fr.rows.start) {
                best = Some((fr, row));
            }
        }
        best
    }
    pub fn caret(&self, pos: Pos) -> Option<Rect> {
        let (fr, _) = self.locate(pos.p, pos.off)?;
        let r = fr.galley.pos_from_cursor(CCursor::new(pos.off.min(fr.len)));
        Some(r.translate(fr.origin.to_vec2()))
    }
    pub fn line_edge(&self, pos: Pos, end: bool) -> usize {
        let Some((fr, row)) = self.locate(pos.p, pos.off) else { return pos.off };
        let (a, z) = (fr.starts[row], fr.starts.get(row + 1).copied().unwrap_or(fr.len));
        if end {
            let ends_nl = fr.galley.rows.get(row).is_some_and(|r| r.ends_with_newline);
            if row + 1 == fr.galley.rows.len() {
                fr.len
            } else if ends_nl {
                z.saturating_sub(1).min(fr.len)
            } else {
                z.saturating_sub(1).max(a).min(fr.len)
            }
        } else {
            a.min(fr.len)
        }
    }
    pub fn vertical(&self, pos: Pos, dir: i32, want_x: f32) -> Option<Pos> {
        let (fr, row) = self.locate(pos.p, pos.off)?;
        let g = &fr.galley;
        let nr = row as i64 + dir as i64;
        if nr >= 0 && (nr as usize) < g.rows.len() {
            let r = &g.rows[nr as usize];
            let ffr = self.frags.iter().find(|f| f.id == pos.p && f.rows.contains(&(nr as usize))).unwrap_or(fr);
            let local = pos2(want_x - ffr.origin.x, r.rect().center().y).to_vec2();
            return Some(Pos { p: pos.p, off: g.cursor_from_pos(local).index.0.min(fr.len) });
        }
        let i = self.order.iter().position(|p| *p == pos.p)?;
        let j = i as i64 + dir as i64;
        if j < 0 || j as usize >= self.order.len() {
            return Some(Pos { p: pos.p, off: if dir < 0 { 0 } else { fr.len } });
        }
        let id = self.order[j as usize];
        let nf = if dir > 0 { self.frags.iter().find(|f| f.id == id)? } else { self.frags.iter().rfind(|f| f.id == id)? };
        let g = &nf.galley;
        let ri = if dir > 0 { nf.rows.start } else { nf.rows.end.saturating_sub(1) };
        let r = g.rows.get(ri)?;
        let local = pos2(want_x - nf.origin.x, r.rect().center().y).to_vec2();
        Some(Pos { p: id, off: g.cursor_from_pos(local).index.0.min(nf.len) })
    }
    pub fn span_rects(&self, spans: &[(Pid, usize, usize)], out: &mut Vec<(usize, Rect)>) {
        let many = spans.len() > 1;
        for &(id, a, b) in spans {
            for fr in self.frags.iter().filter(|f| f.id == id) {
                for ri in fr.rows.clone() {
                    let Some(pr) = fr.galley.rows.get(ri) else { continue };
                    let n = pr.row.glyphs.len();
                    let rs = fr.starts[ri];
                    let re = rs + n + pr.ends_with_newline as usize;
                    let x = |ci: usize| {
                        pr.pos.x
                            + if ci >= rs && ci - rs < n {
                                pr.row.glyphs[ci - rs].pos.x
                            } else {
                                pr.row.glyphs.last().map_or(0.0, |g| g.max_x())
                            }
                    };
                    let (x0, x1) = if fr.len == 0 {
                        if !many {
                            continue;
                        }
                        (x(rs), x(rs) + 5.0 * self.scale)
                    } else {
                        let (s, e) = (a.max(rs), b.min(re));
                        if s >= e {
                            continue;
                        }
                        (x(s), x(e.min(rs + n)) + if e > rs + n { 4.0 * self.scale } else { 0.0 })
                    };
                    out.push((
                        fr.page,
                        Rect::from_min_max(pos2(x0, pr.min_y()), pos2(x1.max(x0 + 1.0), pr.max_y())).translate(fr.origin.to_vec2()),
                    ));
                }
            }
        }
    }
}
