use super::lib::{PKind, Template};

pub const PRELUDE: &str = include_str!("../../../assets/shaders/screenfx_prelude.glsl");

pub const BLEND_NAMES: [&str; 9] = ["Normal", "Add", "Screen", "Multiply", "Overlay", "Soft light", "Lighten", "Darken", "Difference"];
pub const MASK_NAMES: [&str; 3] = ["Everywhere", "Only on content (alpha)", "Only behind content"];
pub fn blend_from_layer(layer_blend: u32) -> u32 {
    match layer_blend {
        1 => 3,
        2 => 2,
        3 => 4,
        4 => 5,
        5 => 4,
        8 => 1,
        10 => 7,
        11 => 6,
        12 => 8,
        _ => 0,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Id(String),
    Other(String),
    Ws(String),
}
fn lex(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            let st = i;
            while i < cs.len() && cs[i].is_whitespace() {
                i += 1;
            }
            out.push(Tok::Ws(cs[st..i].iter().collect()));
        } else if c.is_alphabetic() || c == '_' {
            let st = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            out.push(Tok::Id(cs[st..i].iter().collect()));
        } else if c.is_ascii_digit() || (c == '.' && i + 1 < cs.len() && cs[i + 1].is_ascii_digit()) {
            let st = i;
            while i < cs.len()
                && (cs[i].is_ascii_alphanumeric()
                    || cs[i] == '.'
                    || ((cs[i] == '-' || cs[i] == '+') && (cs[i - 1] == 'e' || cs[i - 1] == 'E')))
            {
                i += 1;
            }
            out.push(Tok::Other(cs[st..i].iter().collect()));
        } else if c == '/' && i + 1 < cs.len() && cs[i + 1] == '/' {
            let st = i;
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
            out.push(Tok::Other(cs[st..i].iter().collect()));
        } else {
            out.push(Tok::Other(c.to_string()));
            i += 1;
        }
    }
    out
}
fn is_type(s: &str) -> bool {
    matches!(s, "float" | "int" | "uint" | "bool" | "vec2" | "vec3" | "vec4")
}
fn wty(t: &str) -> String {
    match t {
        "float" => "f32".into(),
        "int" => "i32".into(),
        "uint" => "u32".into(),
        "bool" => "bool".into(),
        v => format!("{v}<f32>"),
    }
}

pub fn to_wgsl(src: &str, t: Option<&Template>) -> String {
    let mut map: Vec<(String, String)> = [
        ("RES", "u.res"),
        ("TIME", "g_time"),
        ("LOOP", "u.lp.x"),
        ("AMOUNT", "u.amount"),
        ("LIGHT", "u.light"),
        ("BLENDMODE", "u.bm.x"),
        ("MASKMODE", "u.bm.y"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    if let Some(t) = t {
        let (mut fi, mut ci) = (0usize, 0usize);
        for p in t.params {
            match p.kind {
                PKind::Color => {
                    map.push((format!("c_{}", p.key), format!("u.col[{ci}].rgb")));
                    ci += 1;
                }
                _ => {
                    map.push((format!("p_{}", p.key), format!("u.p[{}][{}]", fi / 4, fi % 4)));
                    fi += 1;
                }
            }
        }
    }
    let toks = lex(src);
    let mut out = String::new();
    let mut i = 0;
    let mut depth = 0i32;
    let next_nonws = |mut j: usize| -> Option<usize> {
        while j < toks.len() {
            if !matches!(toks[j], Tok::Ws(_)) {
                return Some(j);
            }
            j += 1;
        }
        None
    };
    let mut prev_const = false;
    while i < toks.len() {
        match &toks[i] {
            Tok::Ws(w) => {
                out.push_str(w);
                i += 1;
            }
            Tok::Other(o) => {
                if o == "{" {
                    depth += 1;
                }
                if o == "}" {
                    depth -= 1;
                }
                out.push_str(o);
                i += 1;
            }
            Tok::Id(id) => {
                if id == "const" {
                    prev_const = true;
                    i += 1;
                    while i < toks.len() && matches!(toks[i], Tok::Ws(_)) {
                        i += 1;
                    }
                    continue;
                }
                if is_type(id) {
                    let n1 = next_nonws(i + 1);
                    match n1.map(|j| &toks[j]) {
                        Some(Tok::Id(name)) => {
                            let j = n1.unwrap();
                            let n2 = next_nonws(j + 1);
                            match n2.map(|k| &toks[k]) {
                                Some(Tok::Other(o)) if o == "(" && depth == 0 => {
                                    let mut k = n2.unwrap() + 1;
                                    let mut params = vec![];
                                    let mut cur: Vec<String> = vec![];
                                    while k < toks.len() {
                                        match &toks[k] {
                                            Tok::Other(o) if o == ")" => break,
                                            Tok::Other(o) if o == "," => {
                                                params.push(cur.clone());
                                                cur.clear();
                                            }
                                            Tok::Id(x) => cur.push(x.clone()),
                                            _ => {}
                                        }
                                        k += 1;
                                    }
                                    if !cur.is_empty() {
                                        params.push(cur);
                                    }
                                    let ps: Vec<String> = params.iter().map(|p| format!("{}: {}", p[1], wty(&p[0]))).collect();
                                    out.push_str(&format!("fn {}({}) -> {}", name, ps.join(", "), wty(id)));
                                    i = k + 1;
                                    continue;
                                }
                                Some(Tok::Other(o)) if o == "=" || o == ";" => {
                                    if prev_const {
                                        out.push_str(&format!("const {name}: {}", wty(id)));
                                    } else {
                                        out.push_str(&format!("var {name}: {}", wty(id)));
                                    }
                                    prev_const = false;
                                    i = j + 1;
                                    continue;
                                }
                                _ => {}
                            }
                        }
                        Some(Tok::Other(o)) if o == "(" => {
                            out.push_str(&match id.as_str() {
                                "float" => "f32".to_string(),
                                "int" => "i32".to_string(),
                                "uint" => "u32".to_string(),
                                v => format!("{v}<f32>"),
                            });
                            i += 1;
                            continue;
                        }
                        _ => {}
                    }
                    out.push_str(&wty(id));
                    i += 1;
                    continue;
                }
                match map.iter().find(|(a, _)| a == id) {
                    Some((_, b)) => out.push_str(b),
                    None => out.push_str(id),
                }
                i += 1;
            }
        }
    }
    out
}

const WGSL_HEAD: &str = include_str!("../../../assets/shaders/screenfx_head.wgsl");
const WGSL_TAIL: &str = include_str!("../../../assets/shaders/screenfx_tail.wgsl");
pub const IDENTITY: &str = "vec4 effect(vec2 uv, vec4 c) { return c; }";

pub fn wgsl_module(t: Option<&Template>) -> String {
    let body = t.map(|t| t.code).unwrap_or(IDENTITY);
    let tail = WGSL_TAIL.replace("XFADE", if loop_native(body) { "" } else { XFADE_WGSL });
    format!("{WGSL_HEAD}\n{}\n{}\n{tail}", to_wgsl(PRELUDE, None), to_wgsl(body, t))
}
pub fn loop_native(code: &str) -> bool {
    code.contains("LOOP") || code.contains("framei(")
}
#[cfg(test)]
pub const XFADE_FRAC: f32 = 0.3;
const XFADE_WGSL: &str = "if (u.lp.x > 0.0) { let xf = u.lp.x * 0.3; let w = clamp((u.time - (u.lp.x - xf)) / xf, 0.0, 1.0); if (w > 0.0) { g_time = u.time - u.lp.x; let r2 = effect(uv, c); r = mix(r, r2, w * w * (3.0 - 2.0 * w)); } }";

pub fn godot_shader(t: &Template, item: &super::stack::FxItem, title: &str) -> String {
    let mut s = String::new();
    s.push_str(&format!("// {title} - generated by Kiln (Screen FX: {}).\n// Put this on a full-rect ColorRect inside a CanvasLayer; it reads the screen behind it (hint_screen_texture).\nshader_type canvas_item;\n\n", t.label));
    s.push_str("uniform sampler2D fx_screen : hint_screen_texture, repeat_disable, filter_linear;\n");
    s.push_str(&format!("uniform float fx_amount : hint_range(0.0, 1.0) = {};\n", f(item.amount)));
    s.push_str(&format!("uniform float fx_blend : hint_range(0.0, 8.0, 1.0) = {};  // 0 normal 1 add 2 screen 3 multiply 4 overlay 5 soft light 6 lighten 7 darken 8 difference\n", f(item.blend as f32)));
    s.push_str(&format!(
        "uniform float fx_mask : hint_range(0.0, 2.0, 1.0) = {};  // 0 everywhere, 1 only on content, 2 only behind content\n",
        f(item.mask as f32)
    ));
    s.push_str(&format!("uniform float fx_play : hint_range(0.0, 1.0, 1.0) = {};  // 1 = animate with TIME, 0 = hold the frame at fx_offset\nuniform float fx_speed : hint_range(0.0, 8.0) = {};  // animation speed multiplier\nuniform float fx_offset = {};  // time offset in seconds\nuniform float fx_loop : hint_range(0.0, 120.0) = {};  // loop length in seconds (0 = no loop; time wraps, unlike Kiln exports there is no end crossfade here)\n", f(item.play as u32 as f32), f(item.tspeed), f(item.toffset), f(item.tloop)));
    let l = item.light.unwrap_or(t.light);
    s.push_str(&format!("uniform vec2 light_pos = vec2({}, {});\n", f(l[0]), f(l[1])));
    for p in t.params {
        match p.kind {
            PKind::Color => {
                let c = item.colors.get(p.key).copied().unwrap_or(p.color);
                s.push_str(&format!(
                    "uniform vec3 c_{} : source_color = vec3({}, {}, {});  // {}\n",
                    p.key,
                    f(c[0]),
                    f(c[1]),
                    f(c[2]),
                    p.label
                ));
            }
            _ => {
                let v = item.params.get(p.key).copied().unwrap_or(p.def);
                s.push_str(&format!("uniform float p_{} : hint_range({}, {}) = {};  // {}\n", p.key, f(p.min), f(p.max), f(v), p.label));
            }
        }
    }
    s.push_str("\nfloat fx_clock() { float t = TIME * fx_speed * fx_play + fx_offset; if (fx_loop > 0.0) { t = mod(t, fx_loop); } return t; }\n#define g_time fx_clock()\nvec2 fx_res() { return vec2(textureSize(fx_screen, 0)); }\n");
    s.push_str("vec4 tex(vec2 uv) { vec4 c = textureLod(fx_screen, uv, 0.0); return vec4(c.rgb * c.a, c.a); }\n");
    s.push_str("vec4 tex_base(vec2 uv) { return tex(uv); }\nfloat angle2(float y, float x) { return atan(y, x); }\nfloat fmodf(float x, float y) { return x - y * floor(x / y); }\n\n");
    let tok = |src: &str| -> String {
        let mut o = String::new();
        for t in lex(src) {
            match t {
                Tok::Id(x) => o.push_str(match x.as_str() {
                    "RES" => "fx_res()",
                    "TIME" => "g_time",
                    "LOOP" => "fx_loop",
                    "AMOUNT" => "fx_amount",
                    "LIGHT" => "light_pos",
                    "BLENDMODE" => "fx_blend",
                    "MASKMODE" => "fx_mask",
                    y => y,
                }),
                Tok::Other(x) | Tok::Ws(x) => o.push_str(&x),
            }
        }
        o
    };
    s.push_str(tok(PRELUDE).trim_start());
    s.push('\n');
    s.push_str(&tok(t.code));
    s.push('\n');
    s.push_str(&format!("\nvoid fragment() {{\n\tvec2 uv = SCREEN_UV;\n\tvec4 c = tex(uv);\n\tvec4 r = effect(uv, c);\n\tvec4 o = combine(c, r);\n\tCOLOR = vec4(o.rgb / max(o.a, 0.0001), o.a);\n}}\n"));
    s
}
pub struct SpatialGroup<'a> {
    pub items: Vec<(&'a Template, &'a super::stack::FxItem)>,
    pub mask: Option<usize>,
    pub opacity: f32,
    pub blend: u32,
    pub alpha_mask: bool,
}
pub fn godot_pass(t: &Template, item: &super::stack::FxItem, title: &str) -> String {
    godot_shader(t, item, title)
        .replace(" : source_color = vec3(", " = vec3(")
        .replace("uniform sampler2D fx_screen : hint_screen_texture, repeat_disable, filter_linear;", "uniform sampler2D fx_screen : repeat_disable, filter_linear;   // the previous pass (set by kiln_fx.gd)\nuniform sampler2D fx_base : repeat_disable, filter_linear;   // the picture before this effect layer")
        .replace("vec4 tex(vec2 uv) { vec4 c = textureLod(fx_screen, uv, 0.0); return vec4(c.rgb * c.a, c.a); }", "vec4 tex(vec2 uv) { return textureLod(fx_screen, uv, 0.0); }")
        .replace("vec4 tex_base(vec2 uv) { return tex(uv); }", "vec4 tex_base(vec2 uv) { return textureLod(fx_base, uv, 0.0); }")
        .replace("vec2 uv = SCREEN_UV;", "vec2 uv = UV;")
        .replace("// Put this on a full-rect ColorRect inside a CanvasLayer; it reads the screen behind it (hint_screen_texture).", "// One pass of the Kiln effects chain (kiln_fx.gd): a full-rect ColorRect in its own SubViewport.")
}
pub fn godot_group_pass(opacity: f32, blend: u32, alpha_mask: bool, mask: Option<usize>, title: &str) -> String {
    let tok = |src: &str| -> String {
        let mut o = String::new();
        for t in lex(src) {
            match t {
                Tok::Id(x) => o.push_str(match x.as_str() {
                    "RES" => "fx_res()",
                    "TIME" => "g_time",
                    "LOOP" => "0.0",
                    "AMOUNT" => "fx_amount",
                    "BLENDMODE" => "fx_blend",
                    "MASKMODE" => "fx_mask",
                    y => y,
                }),
                Tok::Other(x) | Tok::Ws(x) => o.push_str(&x),
            }
        }
        o
    };
    let prelude = tok(PRELUDE)
        .replace("vec4 combine(vec4 c, vec4 r)", "vec4 combine(vec4 c, vec4 r, float fx_amount, float fx_blend, float fx_mask)");
    let mut s = format!(
        "// {title} - effect layer composite, generated by Kiln (used by kiln_fx.gd).\\nshader_type canvas_item;\\n\\nuniform sampler2D fx_screen : repeat_disable, filter_linear;   // the layer's result\\nuniform sampler2D fx_base : repeat_disable, filter_linear;   // the picture before the layer\\nuniform sampler2D fx_masks : repeat_disable, filter_linear, hint_default_white;\\n"
    );
    s = s.replace("\\n", "\n");
    s.push_str(&format!(
        "uniform float g_opacity = {};\nuniform float g_blend = {};\nuniform float g_mask = {};\nuniform float g_channel = {};\n\n",
        f(opacity),
        f(blend as f32),
        f(alpha_mask as u32 as f32),
        mask.map_or(-1.0, |c| c as f32)
    ));
    s.push_str("#define g_time TIME\nvec2 fx_res() { return vec2(textureSize(fx_screen, 0)); }\nvec4 fx_in(sampler2D t, vec2 uv) { return textureLod(t, uv, 0.0); }\nfloat angle2(float y, float x) { return atan(y, x); }\nfloat fmodf(float x, float y) { return x - y * floor(x / y); }\n");
    s.push_str(prelude.trim_start());
    s.push('\n');
    s.push_str("\nvoid fragment() {\n\tvec2 uv = UV;\n\tvec4 base = fx_in(fx_base, uv);\n\tvec4 c = combine(base, fx_in(fx_screen, uv), g_opacity, g_blend, g_mask);\n\tif (g_channel > -0.5) { vec3 m = textureLod(fx_masks, uv, 0.0).rgb; float mm = m.b; if (g_channel < 0.5) { mm = m.r; } else if (g_channel < 1.5) { mm = m.g; } c = mix(base, c, mm); }\n\tCOLOR = vec4(c.rgb / max(c.a, 0.0001), c.a);\n}\n");
    s
}
fn f(v: f32) -> String {
    if v.fract() == 0.0 { format!("{v:.1}") } else { format!("{v}") }
}
