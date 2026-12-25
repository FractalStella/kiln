use super::widget::Style;
use crate::gdscript::ide;
use crate::ui::theme;
use eframe::egui::{
    self, Color32, FontId, Stroke, pos2,
    text::{LayoutJob, TextFormat},
};

pub const CODE_THEMES: [&str; 3] = ["Kiln", "Calm", "High contrast"];
pub const CODE_COLOURS: [[Color32; 7]; 3] = [KILN_CODE, CALM_CODE, HIGH_CONTRAST_CODE];
const KILN_CODE: [Color32; 7] =
    [theme::GROUP_2, theme::GROUP_6, theme::GROUP_4, theme::GROUP_3, theme::TEXT_MUTED, theme::TEXT, theme::GROUP_7];
// not a role: code theme (the user picks it in Settings)
const CALM_CODE: [Color32; 7] = [
    Color32::from_rgb(200, 160, 220),
    Color32::from_rgb(130, 190, 200),
    Color32::from_rgb(170, 200, 150),
    Color32::from_rgb(210, 190, 150),
    Color32::from_rgb(110, 115, 120),
    Color32::from_rgb(210, 210, 200),
    Color32::from_rgb(160, 170, 220),
];
// not a role: code theme (the user picks it in Settings)
const HIGH_CONTRAST_CODE: [Color32; 7] = [
    Color32::from_rgb(255, 170, 60),
    Color32::from_rgb(90, 200, 255),
    Color32::from_rgb(140, 240, 110),
    Color32::from_rgb(255, 220, 90),
    Color32::from_rgb(170, 160, 150),
    Color32::from_rgb(255, 255, 255),
    Color32::from_rgb(230, 140, 255),
];
/// The words coloured in a language with braces that has no word list of its own.
const BRACE_KEYWORDS: &[&str] = &[
    "if", "else", "for", "foreach", "while", "switch", "case", "default", "break", "continue", "return", "class", "new", "is", "in", "as",
    "this", "base", "signal", "static", "const", "enum", "var", "await", "public", "private", "override", "void", "int", "float", "bool",
    "string", "true", "false", "null", "using",
];
pub static CODE_THEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn highlight_as(text: &str, style: Style, plain: bool, font: FontId, real_cs: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let cs: Vec<char> = text.chars().collect();
    let n = cs.len();
    let mut i = 0;
    const REAL_CS: &[&str] = &[
        "abstract",
        "as",
        "async",
        "await",
        "base",
        "bool",
        "break",
        "byte",
        "case",
        "catch",
        "char",
        "checked",
        "class",
        "const",
        "continue",
        "decimal",
        "default",
        "delegate",
        "do",
        "double",
        "else",
        "enum",
        "event",
        "explicit",
        "extern",
        "false",
        "finally",
        "fixed",
        "float",
        "for",
        "foreach",
        "get",
        "goto",
        "if",
        "implicit",
        "in",
        "init",
        "int",
        "interface",
        "internal",
        "is",
        "lock",
        "long",
        "nameof",
        "namespace",
        "new",
        "null",
        "object",
        "operator",
        "out",
        "override",
        "params",
        "partial",
        "private",
        "protected",
        "public",
        "readonly",
        "record",
        "ref",
        "required",
        "return",
        "sbyte",
        "sealed",
        "set",
        "short",
        "sizeof",
        "stackalloc",
        "static",
        "string",
        "struct",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "typeof",
        "uint",
        "ulong",
        "unchecked",
        "unsafe",
        "ushort",
        "using",
        "value",
        "var",
        "virtual",
        "void",
        "volatile",
        "when",
        "where",
        "while",
        "with",
        "yield",
    ];
    let kw: &[&str] = if style == Style::Indented {
        ide::KEYWORDS_GD
    } else if real_cs {
        REAL_CS
    } else {
        BRACE_KEYWORDS
    };
    let [col_kw, col_ty, col_str, col_num, col_cm, col_fn, col_an] =
        CODE_COLOURS[(CODE_THEME.load(std::sync::atomic::Ordering::Relaxed) as usize).min(CODE_COLOURS.len() - 1)];
    let mut push = |s: &str, c: Color32| {
        job.append(s, 0.0, TextFormat { font_id: font.clone(), color: c, ..Default::default() });
    };
    while i < n {
        let c = cs[i];
        let s0 = i;
        if !plain && ((style == Style::Indented && c == '#') || (style == Style::Braces && c == '/' && i + 1 < n && cs[i + 1] == '/')) {
            while i < n && cs[i] != '\n' {
                i += 1;
            }
            push(&cs[s0..i].iter().collect::<String>(), col_cm);
        } else if !plain && style == Style::Braces && c == '/' && i + 1 < n && cs[i + 1] == '*' {
            i += 2;
            while i + 1 < n && !(cs[i] == '*' && cs[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(n);
            push(&cs[s0..i].iter().collect::<String>(), col_cm);
        } else if !plain && (c == '"' || c == '\'') {
            let q = c;
            i += 1;
            while i < n && cs[i] != q && cs[i] != '\n' {
                if cs[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(n);
            push(&cs[s0..i].iter().collect::<String>(), col_str);
        } else if !plain && c.is_ascii_digit() {
            while i < n && (cs[i].is_ascii_alphanumeric() || cs[i] == '.' || cs[i] == '_') {
                i += 1;
            }
            push(&cs[s0..i].iter().collect::<String>(), col_num);
        } else if !plain && (c == '@' || c == '$') {
            i += 1;
            while i < n && (cs[i].is_alphanumeric() || matches!(cs[i], '_' | '/')) {
                i += 1;
            }
            push(&cs[s0..i].iter().collect::<String>(), col_an);
        } else if !plain && (c.is_alphabetic() || c == '_') {
            while i < n && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            let w: String = cs[s0..i].iter().collect();
            let mut j = i;
            while j < n && cs[j] == ' ' {
                j += 1;
            }
            let call = j < n && cs[j] == '(';
            push(
                &w,
                if kw.contains(&w.as_str()) {
                    col_kw
                } else if crate::gdscript::names::is_type(&w) {
                    col_ty
                } else if call {
                    col_fn
                } else {
                    theme::TEXT
                },
            );
        } else {
            i += 1;
            while i < n && !(cs[i].is_alphanumeric() || matches!(cs[i], '_' | '#' | '"' | '\'' | '@' | '$' | '/')) {
                i += 1;
            }
            push(&cs[s0..i].iter().collect::<String>(), theme::TEXT_SECONDARY);
        }
    }
    job
}
pub fn highlight(text: &str, style: Style, plain: bool, font: FontId) -> LayoutJob {
    highlight_as(text, style, plain, font, false)
}
pub fn zig(p: &egui::Painter, a: egui::Pos2, b: egui::Pos2, c: Color32) {
    let mut pts = vec![];
    let mut x = a.x;
    let mut up = false;
    while x < b.x {
        pts.push(pos2(x, a.y + if up { 0.0 } else { 2.0 }));
        x += 2.0;
        up = !up;
    }
    pts.push(pos2(b.x, a.y));
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts, Stroke::new(1.0, c)));
    }
}

pub fn token_colour(kind: &str) -> Option<Color32> {
    let c = CODE_COLOURS[(CODE_THEME.load(std::sync::atomic::Ordering::Relaxed) as usize).min(CODE_COLOURS.len() - 1)];
    Some(match kind {
        "class" | "struct" | "enum" | "interface" | "type" | "typeParameter" | "delegate" | "recordClass" | "recordStruct" | "state" => {
            c[1]
        }
        "method" | "function" | "extensionMethod" | "macro" => c[5],
        "enumMember" | "constant" | "staticField" => c[3],
        "parameter" => theme::TEXT_SECONDARY,
        "property" | "field" | "event" => theme::TEXT_SECONDARY,
        "namespace" => theme::TEXT_MUTED,
        "keyword" | "controlKeyword" => c[0],
        "string" | "nodePath" => c[2],
        "number" | "unit" => c[3],
        "comment" => c[4],
        "decorator" | "attribute" | "gameWord" | "tag" => c[6],
        _ => return None,
    })
}

pub fn recolor(job: &mut LayoutJob, text: &str, spans: &[(usize, usize, Color32)]) {
    restyle(job, text, spans, |_, new| new);
}

/// Weaker than docs/design.md allows for text (4.5:1), so that unused code steps back and keeps its colours
/// (owner, 2026-12-25).
const FADE: f32 = 0.6;

/// Lets these pieces (in letters) keep their colours, but weaker.
pub fn fade(job: &mut LayoutJob, text: &str, spans: &[(usize, usize)]) {
    let spans: Vec<(usize, usize, ())> = spans.iter().map(|(from, to)| (*from, *to, ())).collect();
    restyle(job, text, &spans, |old, ()| old.gamma_multiply(FADE));
}

fn restyle<T: Copy>(job: &mut LayoutJob, text: &str, spans: &[(usize, usize, T)], colour: impl Fn(Color32, T) -> Color32) {
    if spans.is_empty() {
        return;
    }
    let mut bytes: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    bytes.push(text.len());
    let at = |c: usize| bytes.get(c).copied().unwrap_or(text.len());
    let mut marks: Vec<(usize, usize, T)> = spans.iter().map(|(a, b, c)| (at(*a), at(*b), *c)).filter(|(a, b, _)| b > a).collect();
    marks.sort_by_key(|m| m.0);
    let mut out = Vec::with_capacity(job.sections.len() + marks.len() * 2);
    for sec in job.sections.drain(..) {
        let (s0, s1) = (sec.byte_range.start.0, sec.byte_range.end.0);
        let mut cut = s0;
        for &(a, b, col) in marks.iter().filter(|(a, b, _)| *a < s1 && *b > s0) {
            let (a, b) = (a.max(s0), b.min(s1));
            if a > cut {
                let mut part = sec.clone();
                part.byte_range = cut.into()..a.into();
                out.push(part);
            }
            if b > a.max(cut) {
                let mut part = sec.clone();
                part.byte_range = a.max(cut).into()..b.into();
                part.format.color = colour(part.format.color, col);
                out.push(part);
            }
            cut = cut.max(b);
        }
        if cut < s1 {
            let mut part = sec.clone();
            part.byte_range = cut.into()..s1.into();
            out.push(part);
        }
    }
    job.sections = out;
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/highlight/tests.rs"]
mod tests;
