use eframe::egui::{
    self, Color32, FontId,
    text::{LayoutJob, TextFormat},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    Plain,
    Comment,
    Keyword,
    Type,
    Builtin,
    Hint,
    Number,
    Func,
}

const KW: &[&str] = &[
    "shader_type",
    "render_mode",
    "uniform",
    "varying",
    "const",
    "void",
    "return",
    "if",
    "else",
    "for",
    "while",
    "discard",
    "in",
    "out",
    "inout",
    "flat",
    "smooth",
    "lowp",
    "mediump",
    "highp",
    "group_uniforms",
];
const TY: &[&str] = &[
    "float",
    "int",
    "uint",
    "bool",
    "vec2",
    "vec3",
    "vec4",
    "ivec2",
    "ivec3",
    "ivec4",
    "mat2",
    "mat3",
    "mat4",
    "sampler2D",
    "sampler3D",
    "samplerCube",
];
const BI: &[&str] = &[
    "VERTEX",
    "UV",
    "UV2",
    "COLOR",
    "NORMAL",
    "VIEW",
    "ALBEDO",
    "ALPHA",
    "ALPHA_SCISSOR_THRESHOLD",
    "EMISSION",
    "ROUGHNESS",
    "METALLIC",
    "SPECULAR",
    "TIME",
    "POSITION",
    "FRAGCOORD",
    "MODELVIEW_MATRIX",
    "PROJECTION_MATRIX",
    "MODEL_MATRIX",
    "VIEWPORT_SIZE",
    "LIGHT",
    "LIGHT_COLOR",
    "ATTENUATION",
    "DIFFUSE_LIGHT",
    "SPECULAR_LIGHT",
    "PI",
];
const FN: &[&str] = &[
    "texture",
    "floor",
    "fract",
    "sin",
    "cos",
    "pow",
    "abs",
    "clamp",
    "mix",
    "min",
    "max",
    "dot",
    "normalize",
    "smoothstep",
    "step",
    "mod",
    "ceil",
    "float",
    "vec2",
    "vec3",
    "vec4",
];

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

pub fn tokenize(src: &str) -> Vec<(Tok, std::ops::Range<usize>)> {
    let b = src.as_bytes();
    let mut out: Vec<(Tok, std::ops::Range<usize>)> = vec![];
    let mut i = 0;
    let mut plain = 0;
    let push = |out: &mut Vec<(Tok, std::ops::Range<usize>)>, plain: &mut usize, t: Tok, s: usize, e: usize| {
        if *plain < s {
            out.push((Tok::Plain, *plain..s));
        }
        out.push((t, s..e));
        *plain = e;
    };
    while i < b.len() {
        if b[i] == b'/' && b.get(i + 1) == Some(&b'/') {
            let e = src[i..].find('\n').map_or(b.len(), |k| i + k);
            push(&mut out, &mut plain, Tok::Comment, i, e);
            i = e;
            continue;
        }
        if is_word(b[i]) {
            let s = i;
            while i < b.len() && is_word(b[i]) {
                i += 1;
            }
            let w = &src[s..i];
            if b[s].is_ascii_digit() {
                let mut e = s;
                while e < b.len() && b[e].is_ascii_digit() {
                    e += 1;
                }
                if e == i && b.get(e) == Some(&b'.') {
                    e += 1;
                    while e < b.len() && b[e].is_ascii_digit() {
                        e += 1;
                    }
                    i = e;
                }
                if e == i {
                    push(&mut out, &mut plain, Tok::Number, s, i);
                }
                continue;
            }
            let t = if KW.contains(&w) {
                Some(Tok::Keyword)
            } else if TY.contains(&w) {
                Some(Tok::Type)
            } else if BI.contains(&w) {
                Some(Tok::Builtin)
            } else if w.starts_with("hint_") || w == "source_color" || w.starts_with("filter_") || w.starts_with("repeat_") {
                Some(Tok::Hint)
            } else if FN.contains(&w) && src[i..].trim_start_matches([' ', '\t']).starts_with('(') {
                Some(Tok::Func)
            } else {
                None
            };
            if let Some(t) = t {
                push(&mut out, &mut plain, t, s, i);
            }
            continue;
        }
        i += src[i..].chars().next().map_or(1, |c| c.len_utf8());
    }
    if plain < b.len() {
        out.push((Tok::Plain, plain..b.len()));
    }
    out
}

pub fn color(t: Tok) -> Color32 {
    match t {
        Tok::Plain => Color32::from_rgb(0xe6, 0xdf, 0xc8),
        Tok::Comment => Color32::from_rgb(0x8a, 0x82, 0x6a),
        Tok::Keyword => Color32::from_rgb(0xff, 0x6a, 0x3d),
        Tok::Type => Color32::from_rgb(0x5f, 0xa8, 0xff),
        Tok::Builtin => Color32::from_rgb(0xff, 0xd2, 0x3f),
        Tok::Hint => Color32::from_rgb(0xd9, 0xa4, 0x41),
        Tok::Number => Color32::from_rgb(0xe5, 0x8c, 0xff),
        Tok::Func => Color32::from_rgb(0x8f, 0xc7, 0xff),
    }
}

pub fn layout_job(src: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(crate::theme::text::BODY);
    for (t, r) in tokenize(src) {
        job.append(&src[r], 0.0, TextFormat { font_id: font.clone(), color: color(t), ..Default::default() });
    }
    let _ = egui::Align::Min;
    job
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/texture/tabs/shaders/highlight/tests.rs"]
mod tests;
