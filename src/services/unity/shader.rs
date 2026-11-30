use super::Pipeline;

enum Tok {
    Id(String),
    Other(String),
}
fn lex(src: &str) -> Vec<Tok> {
    let c: Vec<char> = src.chars().collect();
    let (mut i, mut out) = (0, vec![]);
    while i < c.len() {
        if c[i].is_alphabetic() || c[i] == '_' {
            let st = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            out.push(Tok::Id(c[st..i].iter().collect()));
        } else if c[i].is_ascii_digit() || (c[i] == '.' && i + 1 < c.len() && c[i + 1].is_ascii_digit()) {
            let st = i;
            while i < c.len()
                && (c[i].is_ascii_alphanumeric() || c[i] == '.' || ((c[i] == '-' || c[i] == '+') && matches!(c[i - 1], 'e' | 'E')))
            {
                i += 1;
            }
            out.push(Tok::Other(c[st..i].iter().collect()));
        } else if c[i] == '/' && i + 1 < c.len() && c[i + 1] == '/' {
            let st = i;
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            out.push(Tok::Other(c[st..i].iter().collect()));
        } else {
            out.push(Tok::Other(c[i].to_string()));
            i += 1;
        }
    }
    out
}
fn vec_type(x: &str) -> Option<String> {
    let (pre, n) = x.split_at(x.len().saturating_sub(1));
    if !matches!(n, "2" | "3" | "4") {
        return None;
    }
    match pre {
        "vec" => Some(format!("float{n}")),
        "ivec" => Some(format!("int{n}")),
        "uvec" => Some(format!("uint{n}")),
        "bvec" => Some(format!("bool{n}")),
        _ => None,
    }
}
fn is(t: &Tok, s: &str) -> bool {
    matches!(t, Tok::Other(x) if x == s)
}
fn blank(t: &Tok) -> bool {
    matches!(t, Tok::Other(x) if x.trim().is_empty())
}
fn close_of(t: &[Tok], open: usize) -> usize {
    let mut d = 0;
    for (i, x) in t.iter().enumerate().skip(open) {
        if is(x, "(") {
            d += 1;
        } else if is(x, ")") {
            d -= 1;
            if d == 0 {
                return i;
            }
        }
    }
    t.len().saturating_sub(1)
}
fn commas(t: &[Tok]) -> usize {
    let (mut d, mut n) = (0, 0);
    for x in t {
        if is(x, "(") {
            d += 1;
        } else if is(x, ")") {
            d -= 1;
        } else if d == 0 && is(x, ",") {
            n += 1;
        }
    }
    n
}
fn emit(t: &[Tok]) -> String {
    let (mut o, mut i) = (String::new(), 0);
    while i < t.len() {
        match &t[i] {
            Tok::Other(x) => {
                o.push_str(x);
                i += 1;
            }
            Tok::Id(x) => {
                let mut j = i + 1;
                while j < t.len() && blank(&t[j]) {
                    j += 1;
                }
                let call = j < t.len() && is(&t[j], "(");
                if call && (vec_type(x).is_some() || x == "atan") {
                    let k = close_of(t, j);
                    let inner = &t[j + 1..k];
                    let n = commas(inner);
                    let s = emit(inner);
                    if x == "atan" {
                        o.push_str(if n == 1 { "atan2(" } else { "atan(" });
                        o.push_str(&s);
                        o.push(')');
                    } else if n == 0 {
                        o.push_str(&format!("(({})({s}))", vec_type(x).unwrap()));
                    } else {
                        o.push_str(&format!("{}({s})", vec_type(x).unwrap()));
                    }
                    i = k + 1;
                    continue;
                }
                if x == "const" {
                    let mut p = i;
                    let mut in_args = false;
                    while p > 0 {
                        p -= 1;
                        if !blank(&t[p]) {
                            in_args = is(&t[p], "(") || is(&t[p], ",");
                            break;
                        }
                    }
                    o.push_str(if in_args { "const" } else { "static const" });
                    i += 1;
                    continue;
                }
                o.push_str(&match x.as_str() {
                    "mix" => "lerp".into(),
                    "fract" => "frac".into(),
                    "mod" => "kiln_mod".into(),
                    "texture" => "kiln_tex".into(),
                    "textureLod" => "kiln_tex_lod".into(),
                    "dFdx" => "ddx".into(),
                    "dFdy" => "ddy".into(),
                    "TIME" => "_Time.y".into(),
                    "mat2" => "float2x2".into(),
                    "mat3" => "float3x3".into(),
                    "mat4" => "float4x4".into(),
                    "inversesqrt" => "1.0 / sqrt".into(),
                    "half" | "fixed" | "point" | "line" | "triangle" | "sample" | "sampler" | "pass" | "string" | "linear" | "matrix"
                    | "vector" | "packed" | "shared" | "technique" | "register" | "unsigned" | "dword" | "precise" | "export"
                    | "inline" | "centroid" => format!("k_{x}"),
                    y => vec_type(y).unwrap_or_else(|| y.to_string()),
                });
                i += 1;
            }
        }
    }
    o
}
pub fn translate(src: &str) -> String {
    emit(&lex(src))
}

const HELPERS: &str = "#ifndef PI\n#define PI 3.14159265359\n#endif\n#ifndef TAU\n#define TAU 6.28318530718\n#endif\nfloat kiln_mod(float a, float b) { return a - b * floor(a / b); }\nfloat2 kiln_mod(float2 a, float2 b) { return a - b * floor(a / b); }\nfloat3 kiln_mod(float3 a, float3 b) { return a - b * floor(a / b); }\nfloat4 kiln_mod(float4 a, float4 b) { return a - b * floor(a / b); }\nfloat2 kiln_mod(float2 a, float b) { return a - b * floor(a / b); }\nfloat3 kiln_mod(float3 a, float b) { return a - b * floor(a / b); }\nfloat4 kiln_mod(float4 a, float b) { return a - b * floor(a / b); }\n";
const TEX_HELPERS: &str = "float4 kiln_tex(sampler2D s, float2 uv) { return tex2D(s, float2(uv.x, 1.0 - uv.y)); }\nfloat4 kiln_tex_lod(sampler2D s, float2 uv, float l) { return tex2Dlod(s, float4(uv.x, 1.0 - uv.y, 0.0, l)); }\n";

struct Uniform {
    ty: String,
    name: String,
    hints: String,
    def: String,
}
#[derive(Default)]
struct Parsed {
    modes: Vec<String>,
    uniforms: Vec<Uniform>,
    varyings: Vec<(String, String)>,
    globals: String,
    vertex: String,
    fragment: String,
    light: bool,
}

fn parse(src: &str) -> Parsed {
    let c: Vec<char> = src.chars().collect();
    let (mut i, mut p) = (0, Parsed::default());
    while i < c.len() {
        if c[i].is_whitespace() {
            i += 1;
            continue;
        }
        if c[i] == '/' && c.get(i + 1) == Some(&'/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c[i] == '#' {
            let st = i;
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            let l: String = c[st..i].iter().collect();
            p.globals.push_str(&l);
            p.globals.push('\n');
            continue;
        }
        let st = i;
        let mut d = 0;
        let mut block = None;
        while i < c.len() {
            match c[i] {
                '{' => {
                    if d == 0 {
                        block = Some(i);
                    }
                    d += 1;
                }
                '}' => {
                    d -= 1;
                    if d == 0 {
                        i += 1;
                        break;
                    }
                }
                ';' if d == 0 => {
                    i += 1;
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        let text: String = c[st..i].iter().collect();
        let head = text.trim();
        if let Some(b) = block {
            let name: String = c[st..b].iter().collect();
            let body: String = c[b + 1..i.saturating_sub(1)].iter().collect();
            let n = name.split_whitespace().collect::<String>();
            match n.as_str() {
                "voidvertex()" => p.vertex = body,
                "voidfragment()" => p.fragment = body,
                "voidlight()" => p.light = true,
                _ => {
                    p.globals.push_str(&text);
                    p.globals.push('\n');
                }
            }
            continue;
        }
        if head.starts_with("shader_type") {
            continue;
        }
        if let Some(r) = head.strip_prefix("render_mode") {
            p.modes = r.trim_end_matches(';').split(',').map(|s| s.trim().to_string()).collect();
            continue;
        }
        if let Some(r) = head.strip_prefix("varying") {
            let w: Vec<&str> = r.trim_end_matches(';').split_whitespace().collect();
            if w.len() >= 2 {
                p.varyings.push((w[w.len() - 2].to_string(), w[w.len() - 1].to_string()));
            }
            continue;
        }
        if let Some(r) = head.strip_prefix("uniform") {
            let r = r.trim_end_matches(';').trim();
            let (decl, def) = match r.split_once('=') {
                Some((a, b)) => (a.trim(), b.trim().to_string()),
                None => (r, String::new()),
            };
            let (decl, hints) = match decl.split_once(':') {
                Some((a, b)) => (a.trim(), b.trim().to_string()),
                None => (decl, String::new()),
            };
            let w: Vec<&str> = decl.split_whitespace().collect();
            if w.len() >= 2 {
                p.uniforms.push(Uniform { ty: w[0].to_string(), name: w[1].to_string(), hints, def });
            }
            continue;
        }
        p.globals.push_str(&text);
        p.globals.push('\n');
    }
    p
}
fn floats(s: &str) -> Vec<f64> {
    let s = s.split_once('(').map_or(s, |x| x.1);
    let (mut o, mut cur) = (vec![], String::new());
    for ch in s.chars().chain(" ".chars()) {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == 'e' {
            cur.push(ch);
        } else {
            if let Ok(v) = cur.parse() {
                o.push(v);
            }
            cur.clear();
        }
    }
    o
}
fn properties(us: &[Uniform]) -> String {
    let mut o = String::new();
    for u in us {
        let n = translate(&u.name);
        let d = floats(&u.def);
        let g = |k: usize, dv: f64| d.get(k).or(if d.len() == 1 { d.first() } else { None }).copied().unwrap_or(dv);
        match u.ty.as_str() {
            "sampler2D" => o += &format!("        {n} (\"{n}\", 2D) = \"white\" {{}}\n"),
            "float" => {
                let hr = u.hints.split_once("hint_range(").map(|x| floats(x.1.split(')').next().unwrap_or(""))).unwrap_or_default();
                o += &if hr.len() >= 2 {
                    format!("        {n} (\"{n}\", Range({}, {})) = {}\n", hr[0], hr[1], g(0, 0.0))
                } else {
                    format!("        {n} (\"{n}\", Float) = {}\n", g(0, 0.0))
                };
            }
            "int" => o += &format!("        {n} (\"{n}\", Integer) = {}\n", g(0, 0.0) as i64),
            "vec2" => o += &format!("        {n} (\"{n}\", Vector) = ({}, {}, 0, 0)\n", g(0, 0.0), g(1, 0.0)),
            "vec3" | "vec4" => {
                o += &format!(
                    "        {n} (\"{n}\", Color) = ({}, {}, {}, {})\n",
                    g(0, 1.0),
                    g(1, 1.0),
                    g(2, 1.0),
                    if u.ty == "vec4" { d.get(3).copied().unwrap_or(1.0) } else { 1.0 }
                )
            }
            _ => {}
        }
    }
    o
}
fn declarations(us: &[Uniform]) -> String {
    us.iter().map(|u| format!("{} {};\n", translate(&u.ty), translate(&u.name))).collect()
}
fn matrices(s: &str) -> String {
    s.replace(
        "PROJECTION_MATRIX * MODELVIEW_MATRIX * vec4(VERTEX, 1.0)",
        "mul(UNITY_MATRIX_VP, mul(unity_ObjectToWorld, float4(VERTEX, 1.0)))",
    )
    .replace("MODEL_MATRIX * vec4(VERTEX, 1.0)", "mul(unity_ObjectToWorld, float4(VERTEX, 1.0))")
    .replace("mat3(MODEL_MATRIX) * NORMAL", "mul((float3x3)unity_ObjectToWorld, NORMAL)")
}

pub fn spatial(src: &str, name: &str, pipe: Pipeline) -> String {
    let p = parse(&matrices(src));
    let has = |m: &str| p.modes.iter().any(|x| x == m);
    let unshaded = has("unshaded");
    let frag = translate(&p.fragment);
    let vert = translate(&p.vertex);
    let cutout = frag.contains("ALPHA_SCISSOR_THRESHOLD");
    let add = has("blend_add");
    let blended = !cutout && (add || frag.contains("ALPHA ="));
    let fog = !has("fog_disabled");
    let urp = pipe == Pipeline::Urp;
    let v_fields: String =
        p.varyings.iter().enumerate().map(|(k, (t, n))| format!("    {} v_{}: TEXCOORD{};\n", translate(t), n, k + 6)).collect();
    let v_decl: String = p.varyings.iter().map(|(t, n)| format!("    {} {} = ({})0;\n", translate(t), n, translate(t))).collect();
    let v_out: String = p.varyings.iter().map(|(_, n)| format!("    kiln_o.v_{n} = {n};\n")).collect();
    let v_in: String = p.varyings.iter().map(|(t, n)| format!("    {} {} = kiln_i.v_{};\n", translate(t), n, n)).collect();
    let position =
        if vert.contains("POSITION =") { "POSITION" } else { "mul(UNITY_MATRIX_VP, mul(unity_ObjectToWorld, float4(VERTEX, 1.0)))" };
    let toon = if p.light { "    { float st = (float)toon_steps; nl = min(floor(nl * st) / (st - 1.0), 1.0); }\n" } else { "" };
    let light = if unshaded {
        "    float3 kiln_c = ALBEDO + EMISSION;\n".to_string()
    } else if urp {
        format!(
            "    float3 kiln_n = normalize(kiln_i.wn); Light kiln_l = GetMainLight(); float nl = saturate(dot(kiln_n, kiln_l.direction));\n{toon}    float3 kiln_c = ALBEDO * (SampleSH(kiln_n) + kiln_l.color * nl) + EMISSION;\n"
        )
    } else {
        format!(
            "    float3 kiln_n = normalize(kiln_i.wn); float nl = saturate(dot(kiln_n, normalize(_WorldSpaceLightPos0.xyz)));\n{toon}    float3 kiln_c = ALBEDO * (ShadeSH9(float4(kiln_n, 1.0)) + _LightColor0.rgb * nl) + EMISSION;\n"
        )
    };
    let (includes, fog_field, fog_vert, fog_frag) = if urp {
        (
            "#include \"Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl\"\n#include \"Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl\"\n",
            "    float fogf : TEXCOORD5;\n",
            "    kiln_o.fogf = ComputeFogFactor(kiln_o.pos.z);\n",
            "    kiln_c = MixFog(kiln_c, kiln_i.fogf);\n",
        )
    } else {
        (
            "#include \"UnityCG.cginc\"\n#include \"UnityLightingCommon.cginc\"\n",
            "    UNITY_FOG_COORDS(5)\n",
            "    UNITY_TRANSFER_FOG(kiln_o, kiln_o.pos);\n",
            "    UNITY_APPLY_FOG(kiln_i.fogCoord, kiln_c);\n",
        )
    };
    let (fog_field, fog_vert, fog_frag, fog_pragma) =
        if fog { (fog_field, fog_vert, fog_frag, "#pragma multi_compile_fog\n") } else { ("", "", "", "") };
    let queue = if blended {
        "Transparent"
    } else if cutout {
        "AlphaTest"
    } else {
        "Geometry"
    };
    let state = format!(
        "        Cull {}\n{}",
        if has("cull_disabled") { "Off" } else { "Back" },
        if blended {
            format!("        ZWrite Off\n        Blend SrcAlpha {}\n", if add { "One" } else { "OneMinusSrcAlpha" })
        } else {
            String::new()
        }
    );
    let tags = if urp {
        format!(
            "\"RenderPipeline\"=\"UniversalPipeline\" \"Queue\"=\"{queue}\" \"RenderType\"=\"{}\"",
            if blended { "Transparent" } else { "Opaque" }
        )
    } else {
        format!("\"Queue\"=\"{queue}\" \"RenderType\"=\"{}\"", if blended { "Transparent" } else { "Opaque" })
    };
    let (lightmode, open, close) = if urp { ("UniversalForward", "HLSLPROGRAM", "ENDHLSL") } else { ("ForwardBase", "CGPROGRAM", "ENDCG") };
    let clip = if cutout { "    clip(ALPHA - ALPHA_SCISSOR_THRESHOLD);\n" } else { "" };
    let shadow = if blended {
        String::new()
    } else if urp {
        "        UsePass \"Universal Render Pipeline/Lit/ShadowCaster\"\n".to_string()
    } else {
        String::new()
    };
    let fallback = if !urp && !blended { "    Fallback \"Legacy Shaders/VertexLit\"\n" } else { "" };
    format!(
        r#"// Generated by Kiln for Unity ({pl}): {name}
Shader "Kiln/{name}"
{{
    Properties
    {{
{props}    }}
    SubShader
    {{
        Tags {{ {tags} }}
{state}        Pass
        {{
            Tags {{ "LightMode"="{lightmode}" }}
            {open}
            #pragma vertex kiln_vert
            #pragma fragment kiln_frag
            #pragma target 4.5
{fog_pragma}{includes}{helpers}{tex_helpers}{decls}{globals}
struct kiln_appdata {{ float4 vertex : POSITION; float3 normal : NORMAL; float2 uv : TEXCOORD0; float4 color : COLOR; }};
struct kiln_v2f {{
    float4 pos : SV_POSITION;
    float2 uv : TEXCOORD0;
    float4 color : TEXCOORD1;
    float3 nrm : TEXCOORD2;
    float3 view : TEXCOORD3;
    float3 wn : TEXCOORD4;
{fog_field}{v_fields}}};
kiln_v2f kiln_vert(kiln_appdata kiln_a)
{{
    kiln_v2f kiln_o;
    float3 VERTEX = kiln_a.vertex.xyz; float3 NORMAL = kiln_a.normal; float2 UV = float2(kiln_a.uv.x, 1.0 - kiln_a.uv.y); float4 COLOR = kiln_a.color; float4 POSITION = float4(0.0, 0.0, 0.0, 1.0);
{v_decl}{vert}
    kiln_o.pos = {position};
    kiln_o.uv = UV; kiln_o.color = COLOR;
    float3 kiln_w = mul(unity_ObjectToWorld, float4(VERTEX, 1.0)).xyz; float3 kiln_vp = mul(UNITY_MATRIX_V, float4(kiln_w, 1.0)).xyz;
    kiln_o.wn = normalize(mul(NORMAL, (float3x3)unity_WorldToObject)); kiln_o.nrm = mul((float3x3)UNITY_MATRIX_V, kiln_o.wn); kiln_o.view = -kiln_vp;
{fog_vert}{v_out}    return kiln_o;
}}
float4 kiln_frag(kiln_v2f kiln_i) : SV_Target
{{
    float2 UV = kiln_i.uv; float4 COLOR = kiln_i.color; float3 NORMAL = normalize(kiln_i.nrm); float3 VIEW = normalize(kiln_i.view); float4 FRAGCOORD = kiln_i.pos;
    float3 ALBEDO = float3(1.0, 1.0, 1.0); float3 EMISSION = float3(0.0, 0.0, 0.0); float ALPHA = 1.0; float ALPHA_SCISSOR_THRESHOLD = 0.0; float ROUGHNESS = 1.0; float METALLIC = 0.0; float SPECULAR = 0.5;
{v_in}{frag}
{clip}{light}{fog_frag}    return float4(kiln_c, ALPHA);
}}
            {close}
        }}
{shadow}    }}
{fallback}}}
"#,
        pl = pipe.label(),
        props = properties(&p.uniforms),
        helpers = HELPERS,
        tex_helpers = TEX_HELPERS,
        decls = declarations(&p.uniforms),
        globals = translate(&p.globals)
    )
}

pub fn screen_fx(src: &str, name: &str, pipe: Pipeline) -> String {
    let src =
        src.replace("vec2 fx_res() { return vec2(textureSize(fx_screen, 0)); }", "vec2 fx_res() { return _ScreenParams.xy; }").replace(
            "vec4 tex(vec2 uv) { vec4 c = textureLod(fx_screen, uv, 0.0); return vec4(c.rgb * c.a, c.a); }",
            "vec4 tex(vec2 uv) { vec4 c = kiln_screen(uv); return vec4(c.rgb * c.a, c.a); }",
        );
    let mut p = parse(&src);
    p.uniforms.retain(|u| u.ty != "sampler2D");
    let urp = pipe == Pipeline::Urp;
    let frag = translate(&p.fragment);
    let (includes, open, close, extra_prop, sample, vertex, input, uv) = if urp {
        (
            "#include \"Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl\"\n#include \"Packages/com.unity.render-pipelines.core/Runtime/Utilities/Blit.hlsl\"\n",
            "HLSLPROGRAM",
            "ENDHLSL",
            "",
            "float4 kiln_screen(float2 uv) { return SAMPLE_TEXTURE2D_X_LOD(_BlitTexture, sampler_LinearClamp, float2(uv.x, 1.0 - uv.y), 0.0); }\n",
            "Vert",
            "Varyings",
            "kiln_i.texcoord",
        )
    } else {
        (
            "#include \"UnityCG.cginc\"\n",
            "CGPROGRAM",
            "ENDCG",
            "        _MainTex (\"Screen\", 2D) = \"black\" {}\n",
            "sampler2D _MainTex;\nfloat4 kiln_screen(float2 uv) { return tex2Dlod(_MainTex, float4(uv.x, 1.0 - uv.y, 0.0, 0.0)); }\n",
            "vert_img",
            "v2f_img",
            "kiln_i.uv",
        )
    };
    let tags = if urp { "\"RenderPipeline\"=\"UniversalPipeline\" \"RenderType\"=\"Opaque\"" } else { "\"RenderType\"=\"Opaque\"" };
    format!(
        r#"// Generated by Kiln for Unity ({pl}): {name}
Shader "Kiln/{name}"
{{
    Properties
    {{
{extra_prop}{props}    }}
    SubShader
    {{
        Tags {{ {tags} }}
        Cull Off ZWrite Off ZTest Always
        Pass
        {{
            {open}
            #pragma vertex {vertex}
            #pragma fragment kiln_frag
            #pragma target 4.5
{includes}{helpers}{sample}{decls}{globals}
float4 kiln_frag({input} kiln_i) : SV_Target
{{
    float2 SCREEN_UV = float2({uv}.x, 1.0 - {uv}.y); float4 COLOR = float4(0.0, 0.0, 0.0, 1.0);
{frag}
    return COLOR;
}}
            {close}
        }}
    }}
}}
"#,
        pl = pipe.label(),
        props = properties(&p.uniforms),
        helpers = HELPERS,
        decls = declarations(&p.uniforms),
        globals = translate(&p.globals)
    )
}

#[cfg(test)]
#[path = "../../../tests/unit/services/unity/shader/tests.rs"]
mod tests;
