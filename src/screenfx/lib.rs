//! The effect template catalogue. Each template = metadata + parameters + one dialect `effect()` function (see `lang.rs`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PKind { Float, Color, Choice(&'static [&'static str]), Toggle }
pub struct PDef { pub key: &'static str, pub label: &'static str, pub min: f32, pub max: f32, pub def: f32, pub kind: PKind, pub color: [f32; 3] }
pub struct Template { pub id: &'static str, pub label: &'static str, pub group: &'static str, pub desc: &'static str, pub params: &'static [PDef], pub uses_light: bool, pub light: [f32; 2], pub code: &'static str }

const fn fp(key: &'static str, label: &'static str, min: f32, max: f32, def: f32) -> PDef { PDef { key, label, min, max, def, kind: PKind::Float, color: [0.0; 3] } }
const fn cp(key: &'static str, label: &'static str, color: [f32; 3]) -> PDef { PDef { key, label, min: 0.0, max: 1.0, def: 0.0, kind: PKind::Color, color } }
const fn ch(key: &'static str, label: &'static str, opts: &'static [&'static str], def: f32) -> PDef { PDef { key, label, min: 0.0, max: opts.len() as f32 - 1.0, def, kind: PKind::Choice(opts), color: [0.0; 3] } }
const fn tg(key: &'static str, label: &'static str, def: f32) -> PDef { PDef { key, label, min: 0.0, max: 1.0, def, kind: PKind::Toggle, color: [0.0; 3] } }

pub const GROUPS: [&str; 7] = ["Light", "Weather", "Atmosphere", "Lens & camera", "Retro & glitch", "Color", "Layer"];

pub fn find(id: &str) -> Option<&'static Template> { TEMPLATES.iter().find(|t| t.id == id) }

pub static TEMPLATES: &[Template] = &[
    // ------------------------------------------------------------------ Light
    Template { id: "god_rays", label: "God rays / light shafts", group: "Light", uses_light: true, light: [0.8, 0.12],
        desc: "Radial light shafts from a movable light point. Gaps in the picture (transparent pixels) let light through, bright pixels glow into streaks. Move the light with the handle in the preview.",
        params: &[fp("length", "Ray length", 0.1, 1.5, 0.95), fp("decay", "Decay", 0.85, 1.0, 0.97), fp("weight", "Intensity", 0.0, 4.0, 2.0), fp("threshold", "Bright threshold", 0.0, 1.0, 0.7),
            fp("sky", "Light through gaps", 0.0, 3.0, 0.6), fp("falloff", "Falloff from light", 0.0, 6.0, 1.8), fp("sun", "Light disc size", 0.0, 0.3, 0.05), cp("tint", "Light colour", [1.0, 0.86, 0.55])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y;
  vec2 d = (LIGHT - uv) * (p_length / 48.0);
  vec2 s = uv + d * hash21(uv * RES);
  float dec = 1.0; float acc = 0.0;
  for (int i = 0; i < 48; i++) {
    vec4 t = tex(s);
    vec2 dl = vec2((s.x - LIGHT.x) * asp, s.y - LIGHT.y);
    float rad = exp(-length(dl) * p_falloff);
    float open = 1.0 - t.a;
    float br = max(luma(unprem(t)) - p_threshold, 0.0) * t.a;
    acc += (p_sky * open * rad + br * 5.0) * dec;
    dec *= p_decay;
    s += d;
  }
  acc = acc / 48.0 * p_weight;
  vec2 dp = vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y);
  float disc = (1.0 - smoothstep(0.0, max(p_sun, 0.001), length(dp))) * 1.5 + exp(-length(dp) * 9.0) * 0.5;
  return glow(c, vec3(acc + disc) * c_tint);
}"## },
    Template { id: "bloom", label: "Bloom / glow", group: "Light", uses_light: false, light: [0.5, 0.5],
        desc: "Bright areas bleed soft light around themselves.",
        params: &[fp("threshold", "Threshold", 0.0, 1.0, 0.55), fp("intensity", "Intensity", 0.0, 4.0, 1.4), fp("radius", "Radius (screen height)", 0.002, 0.15, 0.035), cp("tint", "Tint", [1.0, 0.95, 0.9])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec3 acc = vec3(0.0); float ws = 0.0;
  for (int i = 0; i < 40; i++) {
    float fi = float(i); float a = fi * 2.39996; float q = (fi + 0.5) / 40.0; float rr = sqrt(q) * p_radius;
    vec2 o = vec2(cos(a) / asp, sin(a)) * rr;
    vec4 t = tex(uv + o); vec3 b = max(t.rgb - vec3(p_threshold * t.a), vec3(0.0));
    float w = 1.0 - q * 0.6; acc += b * w; ws += w;
  }
  return glow(c, acc / ws * p_intensity * c_tint * 2.0);
}"## },
    Template { id: "lens_flare", label: "Lens flare", group: "Light", uses_light: true, light: [0.78, 0.2],
        desc: "Core glow, anamorphic streak and ghost rings along the line through the screen centre. Position with the light handle.",
        params: &[fp("intensity", "Intensity", 0.0, 3.0, 1.0), fp("glow", "Core glow", 0.0, 3.0, 1.0), fp("streak", "Streak", 0.0, 3.0, 1.0), fp("ghosts", "Ghosts", 0.0, 6.0, 4.0), fp("spacing", "Ghost spacing", 0.2, 2.0, 0.7), cp("tint", "Colour", [1.0, 0.9, 0.75])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 axis = vec2(0.5) - LIGHT; vec3 acc = vec3(0.0);
  vec2 dl = vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y); float r = length(dl);
  acc += c_tint * (0.02 / (r + 0.02)) * 0.5 * p_glow;
  acc += c_tint * exp(-abs(dl.y) * 80.0) * exp(-abs(dl.x) * 2.5) * 0.4 * p_streak;
  for (int i = 1; i < 7; i++) {
    float fi = float(i);
    if (fi <= p_ghosts) {
      vec2 gp = LIGHT + axis * fi * p_spacing;
      vec2 dg = vec2((uv.x - gp.x) * asp, uv.y - gp.y); float rg = length(dg); float sz = 0.025 + 0.014 * fi;
      float g = (1.0 - smoothstep(sz * 0.85, sz, rg)) * 0.12 + exp(-abs(rg - sz) * 110.0) * 0.45;
      vec3 gc = vec3(0.6 + 0.4 * sin(fi * 2.1), 0.6 + 0.4 * sin(fi * 2.1 + 2.0), 0.6 + 0.4 * sin(fi * 2.1 + 4.0));
      float edge = 1.0 - sat(length(gp - vec2(0.5)) * 1.1);
      acc += gc * c_tint * g * edge;
    }
  }
  return glow(c, acc * p_intensity);
}"## },
    Template { id: "sun_beams", label: "Sun beams through windows", group: "Light", uses_light: true, light: [0.85, 0.0],
        desc: "Parallel shafts of sunlight as if cast through window panes, with drifting haze. The light point is the window position.",
        params: &[fp("angle", "Angle", -80.0, 80.0, 28.0), fp("count", "Beam count", 1.0, 16.0, 5.0), fp("width", "Beam width", 0.05, 0.95, 0.45), fp("soft", "Softness", 0.01, 0.8, 0.25), fp("falloff", "Length falloff", 0.0, 4.0, 0.9),
            fp("haze", "Haze", 0.0, 1.0, 0.5), fp("drift", "Drift speed", 0.0, 2.0, 0.3), fp("intensity", "Intensity", 0.0, 3.0, 1.3), cp("tint", "Colour", [1.0, 0.85, 0.55])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 d = vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y);
  float a = p_angle * PI / 180.0; vec2 dir = vec2(sin(a), cos(a)); vec2 perp = vec2(dir.y, -dir.x);
  float along = dot(d, dir); float side = dot(d, perp);
  float fr = abs(fract(side * p_count * 1.5 + TIME * p_drift * 0.03) - 0.5) * 2.0;
  float beam = 1.0 - smoothstep(p_width, p_width + max(p_soft, 0.01), fr);
  float fall = exp(-max(along, 0.0) * p_falloff) * smoothstep(-0.05, 0.1, along);
  float hz = mix(1.0, fbm(vec2(side * 4.0 + TIME * p_drift * 0.1, along * 2.5)) * 1.6, p_haze);
  return glow(c, c_tint * beam * fall * hz * p_intensity * 0.7);
}"## },
    Template { id: "sparkles", label: "Sparkles / twinkle", group: "Light", uses_light: false, light: [0.5, 0.5],
        desc: "Four-point star glints that twinkle in and out, optionally only on bright parts of the image.",
        params: &[fp("density", "Density", 0.0, 1.0, 0.45), fp("size", "Size", 0.005, 0.08, 0.025), fp("speed", "Twinkle speed", 0.1, 6.0, 1.5), fp("gate", "Only on bright parts", 0.0, 1.0, 0.0), fp("thr", "Bright threshold", 0.0, 1.0, 0.6), fp("intensity", "Intensity", 0.0, 3.0, 1.3), cp("tint", "Colour", [1.0, 0.95, 0.75])],
        code: r##"
float spark_layer(vec2 uv, float asp, float sc, float seed) {
  vec2 p = vec2(uv.x * asp, uv.y) * sc; vec2 id = floor(p); vec2 f = fract(p) - vec2(0.5);
  float h = hash21(id + vec2(seed)); float on = step(1.0 - p_density * 0.5, h);
  f = f - (hash22(id + vec2(seed + 3.0)) - vec2(0.5)) * 0.5;
  float tw = pow(max(0.0, sin(TIME * p_speed * (0.5 + h) * 3.0 + h * 40.0)), 3.0);
  float sz = p_size * sc; vec2 a = abs(f) / sz;
  float cr = exp(-a.x * 14.0) * exp(-a.y * 1.6) + exp(-a.y * 14.0) * exp(-a.x * 1.6);
  float core = exp(-length(f) / sz * 4.0);
  return on * tw * (cr * 0.8 + core);
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y;
  float s = spark_layer(uv, asp, 22.0, 1.0) + spark_layer(uv, asp, 40.0, 2.0) * 0.7;
  float m = 1.0;
  if (p_gate > 0.0) { m = mix(1.0, smoothstep(p_thr - 0.25, p_thr, luma(unprem(c))) * c.a, p_gate); }
  return glow(c, c_tint * s * m * p_intensity);
}"## },
    Template { id: "aurora", label: "Aurora", group: "Light", uses_light: false, light: [0.5, 0.5],
        desc: "Slow ribbons of northern lights in the sky, behind the picture's content.",
        params: &[fp("speed", "Speed", 0.0, 1.0, 0.12), fp("height", "Sky height", 0.1, 1.0, 0.6), fp("intensity", "Intensity", 0.0, 3.0, 1.3), cp("a", "Colour A", [0.2, 1.0, 0.5]), cp("b", "Colour B", [0.6, 0.3, 1.0])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float t = TIME * p_speed; vec3 acc = vec3(0.0);
  for (int i = 0; i < 3; i++) {
    float fi = float(i);
    float x = uv.x * asp * (1.2 + fi * 0.6) + t * (0.6 + fi * 0.3) + fi * 4.0;
    float w = vnoise(vec2(x, t * 2.0 + fi * 9.0)) + 0.5 * vnoise(vec2(x * 2.3, t * 3.0));
    float base = p_height * (0.45 + 0.35 * w);
    float prof = exp(-max(base - uv.y, 0.0) * 5.0) * (1.0 - smoothstep(base, base + 0.05, uv.y));
    float rays = 0.35 + vnoise(vec2(x * 16.0, fi * 5.0 + t * 0.4));
    vec3 col = mix(c_a, c_b, sat((base - uv.y) * 2.5 + fi * 0.15));
    acc += col * prof * rays * 0.45;
  }
  return glow(c, acc * p_intensity * (1.0 - c.a * 0.9));
}"## },
    // ------------------------------------------------------------------ Weather
    Template { id: "rain", label: "Rain", group: "Weather", uses_light: false, light: [0.5, 0.5],
        desc: "Falling rain streaks in up to three depth layers, computed analytically in the shader.",
        params: &[fp("density", "Density", 0.0, 1.0, 0.55), fp("speed", "Speed", 0.1, 5.0, 1.6), fp("angle", "Slant (deg)", -45.0, 45.0, 10.0), fp("length", "Streak length", 0.05, 1.0, 0.4), fp("thick", "Thickness", 0.05, 1.0, 0.3),
            fp("layers", "Depth layers", 1.0, 3.0, 3.0), fp("intensity", "Opacity", 0.0, 1.0, 0.55), cp("tint", "Colour", [0.75, 0.82, 1.0])],
        code: r##"
float rain_layer(vec2 uv, float asp, float sc, float spd, float ang, float seed) {
  vec2 p = rot2(vec2(uv.x * asp, uv.y), ang);
  float colx = p.x * sc; float id = floor(colx); float fx = fract(colx);
  float h = hash11(id * 7.31 + seed);
  float y = p.y * sc * 0.18 - TIME * spd * (0.6 + 0.8 * h) + h * 10.0;
  float cell = floor(y); float fy = fract(y);
  float on = step(1.0 - p_density, hash21(vec2(id + seed, cell)));
  float hp = 0.35 + 0.6 * hash21(vec2(cell, id * 3.7));
  float dd = hp - fy; float s = 0.0;
  if (dd >= 0.0) { s = clamp(1.0 - dd / max(p_length, 0.01), 0.0, 1.0); } else { s = clamp(1.0 + dd * 40.0, 0.0, 1.0); }
  float w = 1.0 - smoothstep(0.0, p_thick * 0.5, abs(fx - 0.5));
  return on * s * s * w;
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float a = p_angle * PI / 180.0; float acc = 0.0;
  for (int i = 0; i < 3; i++) {
    float fi = float(i);
    if (fi < p_layers) { acc += rain_layer(uv, asp, 38.0 + fi * 26.0, p_speed * (1.0 + fi * 0.5), a, fi * 13.7) * (1.0 - fi * 0.25); }
  }
  float al = sat(acc * p_intensity);
  return over(vec4(c_tint * al, al), c);
}"## },
    Template { id: "snow", label: "Snow", group: "Weather", uses_light: false, light: [0.5, 0.5],
        desc: "Drifting snowflakes in several depth layers.",
        params: &[fp("density", "Density", 0.0, 1.0, 0.6), fp("size", "Flake size", 0.005, 0.08, 0.03), fp("speed", "Fall speed", 0.0, 3.0, 0.5), fp("sway", "Sway", 0.0, 2.0, 0.6), fp("layers", "Depth layers", 1.0, 3.0, 3.0), fp("intensity", "Opacity", 0.0, 1.0, 0.9), cp("tint", "Colour", [1.0, 1.0, 1.0])],
        code: r##"
float snow_layer(vec2 uv, float asp, float sc, float spd, float seed) {
  vec2 p = vec2(uv.x * asp, uv.y) * sc;
  p.y = p.y - TIME * spd * sc * 0.3;
  vec2 id = floor(p); vec2 f = fract(p) - vec2(0.5);
  float h = hash21(id + vec2(seed, seed * 2.0));
  vec2 j = (hash22(id + vec2(seed)) - vec2(0.5)) * 0.6;
  f.x = f.x + sin(TIME * (0.6 + h) + h * 6.28) * 0.18 * p_sway;
  f = f - j;
  float r = p_size * sc * (0.5 + 0.6 * h);
  float on = step(1.0 - p_density, hash21(id + vec2(31.0 + seed)));
  return on * (1.0 - smoothstep(r * 0.4, r, length(f)));
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float acc = 0.0;
  for (int i = 0; i < 3; i++) {
    float fi = float(i);
    if (fi < p_layers) { acc += snow_layer(uv, asp, 9.0 + fi * 8.0, p_speed * (1.0 + fi * 0.4), fi * 5.3 + 1.0) * (1.0 - fi * 0.2); }
  }
  float al = sat(acc * p_intensity);
  return over(vec4(c_tint * al, al), c);
}"## },
    Template { id: "petals", label: "Falling petals / leaves", group: "Weather", uses_light: false, light: [0.5, 0.5],
        desc: "Tumbling petals or leaves drifting down on the wind. Pick two colours for the palette (sakura, autumn leaves...).",
        params: &[fp("density", "Density", 0.0, 1.0, 0.45), fp("size", "Size", 0.01, 0.12, 0.05), fp("speed", "Fall speed", 0.0, 2.0, 0.3), fp("wind", "Wind", -1.5, 1.5, 0.25), fp("sway", "Sway", 0.0, 2.0, 0.8), fp("spin", "Spin", 0.0, 6.0, 1.6),
            fp("flutter", "3D flutter", 0.0, 1.0, 0.7), fp("layers", "Depth layers", 1.0, 3.0, 2.0), cp("a", "Colour A", [1.0, 0.62, 0.74]), cp("b", "Colour B", [1.0, 0.88, 0.92])],
        code: r##"
vec4 petal_layer(vec2 uv, float asp, float sc, float seed) {
  vec2 p = vec2(uv.x * asp, uv.y) * sc;
  p.y = p.y - TIME * p_speed * sc * 0.25; p.x = p.x - TIME * p_wind * sc * 0.25;
  vec2 id = floor(p); vec2 f = fract(p) - vec2(0.5);
  float h = hash21(id + vec2(seed)); float h2 = hash21(id + vec2(seed + 7.7, 3.3));
  float on = step(1.0 - p_density, hash21(id + vec2(seed * 3.0 + 1.0)));
  f = f - (hash22(id + vec2(seed + 2.0)) - vec2(0.5)) * 0.5;
  f.x = f.x + sin(TIME * (0.7 + h) * 1.3 + h * 6.28) * 0.25 * p_sway;
  f = rot2(f, h2 * 6.28 + TIME * p_spin * (0.5 + h));
  float flip = mix(1.0, abs(cos(TIME * (0.8 + h2) + h * 6.28)), p_flutter);
  float sz = p_size * sc * (0.6 + 0.8 * h);
  vec2 e = vec2(f.x / sz, f.y / (sz * 0.55 * max(flip, 0.15)));
  e.y = e.y * (1.0 + 0.45 * e.x);
  float shape = 1.0 - smoothstep(0.8, 1.0, length(e));
  vec3 col = mix(c_a, c_b, h2) * (0.8 + 0.2 * e.x);
  float al = shape * on;
  return vec4(col * al, al);
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec4 acc = vec4(0.0);
  for (int i = 0; i < 3; i++) {
    float fi = float(i);
    if (fi < p_layers) { acc = over(petal_layer(uv, asp, 6.0 + fi * 3.5, fi * 4.1 + 1.0), acc); }
  }
  return over(acc, c);
}"## },
    Template { id: "dust", label: "Dust motes", group: "Weather", uses_light: true, light: [0.8, 0.1],
        desc: "Soft floating particles that twinkle and glow brighter near the light point.",
        params: &[fp("density", "Density", 0.0, 1.0, 0.5), fp("size", "Size", 0.004, 0.05, 0.014), fp("speed", "Drift speed", 0.0, 1.0, 0.08), fp("twinkle", "Twinkle", 0.0, 1.0, 0.7), fp("beam", "Brighter near light", 0.0, 3.0, 1.2), fp("intensity", "Intensity", 0.0, 3.0, 1.2), cp("tint", "Colour", [1.0, 0.9, 0.7])],
        code: r##"
float mote_layer(vec2 uv, float asp, float sc, float seed) {
  vec2 p = vec2(uv.x * asp, uv.y) * sc;
  p.y = p.y - TIME * p_speed * sc * 0.4; p.x = p.x + TIME * p_speed * sc * 0.15;
  vec2 id = floor(p); vec2 f = fract(p) - vec2(0.5);
  float h = hash21(id + vec2(seed));
  float on = step(1.0 - p_density, hash21(id + vec2(seed * 2.0 + 9.0)));
  f = f - (hash22(id + vec2(seed + 5.0)) - vec2(0.5)) * 0.6;
  f.x = f.x + sin(TIME * 0.7 * (0.5 + h) + h * 20.0) * 0.2;
  float r = p_size * sc * (0.5 + h);
  float tw = 1.0 - p_twinkle + p_twinkle * (0.5 + 0.5 * sin(TIME * (1.0 + h * 3.0) + h * 50.0));
  return on * tw * exp(-length(f) / r * 2.5);
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y;
  float s = mote_layer(uv, asp, 8.0, 1.0) + mote_layer(uv, asp, 15.0, 2.0) * 0.8 + mote_layer(uv, asp, 27.0, 3.0) * 0.6;
  float near = 1.0 + p_beam * exp(-length(vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y)) * 2.0);
  return glow(c, c_tint * s * near * p_intensity * 0.8);
}"## },
    // ------------------------------------------------------------------ Atmosphere
    Template { id: "fog", label: "Drifting fog / mist", group: "Atmosphere", uses_light: false, light: [0.5, 0.5],
        desc: "Animated noise fog that rolls across the scene; optionally hugging the ground.",
        params: &[fp("density", "Density", 0.0, 1.5, 0.6), fp("scale", "Scale", 0.5, 8.0, 2.4), fp("speed", "Drift speed", 0.0, 1.0, 0.06), fp("ground", "Ground fog", 0.0, 1.0, 0.0), fp("height", "Ground height", 0.05, 1.0, 0.5), cp("tint", "Colour", [0.78, 0.82, 0.9])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 q = vec2(uv.x * asp, uv.y) * p_scale; float t = TIME * p_speed;
  float n = fbm(q + vec2(t, t * 0.4));
  float n2 = fbm(q * 1.7 - vec2(t * 1.3, t * 0.2) + vec2(n * 2.0));
  float f = smoothstep(0.25, 0.85, mix(n, n2, 0.5));
  float hb = mix(1.0, smoothstep(0.0, 1.0, (uv.y - (1.0 - p_height)) / max(p_height, 0.05)), p_ground);
  float al = sat(f * p_density * hb);
  return over(vec4(c_tint * al, al), c);
}"## },
    Template { id: "haze", label: "Heat haze / water ripple", group: "Atmosphere", uses_light: true, light: [0.5, 0.5],
        desc: "Wobbling refraction. Haze = rising heat shimmer; Ripple = concentric water rings spreading from the light point.",
        params: &[ch("mode", "Mode", &["Heat haze", "Water ripple"], 0.0), fp("strength", "Strength", 0.0, 0.05, 0.006), fp("scale", "Scale", 1.0, 40.0, 8.0), fp("speed", "Speed", 0.0, 4.0, 1.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 off = vec2(0.0);
  if (p_mode < 0.5) {
    vec2 q = vec2(uv.x * asp, uv.y) * p_scale;
    off = vec2(vnoise(q + vec2(0.0, TIME * p_speed * 2.0)) - 0.5, vnoise(q + vec2(7.3, TIME * p_speed * 1.7)) - 0.5) * p_strength * 2.0;
  } else {
    vec2 dl = vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y); float r = length(dl);
    float w = sin(r * p_scale * 6.0 - TIME * p_speed * 4.0) * exp(-r * 2.0);
    vec2 dir = dl / max(r, 0.0001);
    off = vec2(dir.x / asp, dir.y) * w * p_strength;
  }
  return tex(uv + off);
}"## },
    Template { id: "wave_warp", label: "Wave warp", group: "Atmosphere", uses_light: false, light: [0.5, 0.5],
        desc: "Sine wobble of the picture (flags, water reflections, dream sequences).",
        params: &[fp("amp", "Amount", 0.0, 0.1, 0.012), fp("freq", "Frequency", 0.5, 40.0, 7.0), fp("speed", "Speed", 0.0, 8.0, 1.5), ch("axis", "Direction", &["Vertical offset", "Horizontal offset"], 1.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 o = vec2(0.0);
  if (p_axis < 0.5) { o.y = sin(uv.x * asp * p_freq + TIME * p_speed) * p_amp; } else { o.x = sin(uv.y * p_freq + TIME * p_speed) * p_amp / asp; }
  return tex(uv + o);
}"## },
    Template { id: "uv_scroll", label: "Tile / scroll", group: "Atmosphere", uses_light: false, light: [0.5, 0.5],
        desc: "Tiles the image and scrolls it over time (conveyor, water, parallax sky).",
        params: &[fp("tx", "Tile X", 0.25, 16.0, 1.0), fp("ty", "Tile Y", 0.25, 16.0, 1.0), fp("sx", "Scroll X", -2.0, 2.0, 0.1), fp("sy", "Scroll Y", -2.0, 2.0, 0.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 q = fract(uv * vec2(p_tx, p_ty) + vec2(p_sx, p_sy) * TIME);
  return tex(q);
}"## },
    // ------------------------------------------------------------------ Lens & camera
    Template { id: "vignette", label: "Vignette", group: "Lens & camera", uses_light: false, light: [0.5, 0.5],
        desc: "Darkens (or tints) the edges of the frame.",
        params: &[fp("amount", "Amount", 0.0, 1.0, 0.6), fp("size", "Size", 0.0, 1.2, 0.55), fp("soft", "Softness", 0.01, 1.0, 0.5), fp("round", "Roundness", 0.0, 1.0, 1.0), cp("tint", "Colour", [0.0, 0.0, 0.0])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 q = (uv - vec2(0.5)) * 2.0; q.x = q.x * mix(1.0, asp, p_round);
  float d = length(q) * 0.7071;
  float v = smoothstep(p_size, p_size + max(p_soft, 0.001), d) * p_amount;
  return c * (1.0 - v) + vec4(c_tint * v, v);
}"## },
    Template { id: "chroma", label: "Chromatic aberration", group: "Lens & camera", uses_light: false, light: [0.5, 0.5],
        desc: "Splits the colour channels apart towards the edges, like a cheap lens.",
        params: &[fp("amount", "Amount", 0.0, 0.05, 0.008), ch("mode", "Direction", &["Radial", "Horizontal"], 0.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 o = (uv - vec2(0.5)) * p_amount * 2.0;
  if (p_mode > 0.5) { o = vec2(p_amount, 0.0); }
  vec4 a = tex(uv + o); vec4 b = tex(uv); vec4 e = tex(uv - o);
  return vec4(a.r, b.g, e.b, max(a.a, max(b.a, e.a)));
}"## },
    Template { id: "dof", label: "Depth-of-field blur", group: "Lens & camera", uses_light: true, light: [0.5, 0.5],
        desc: "Blurs everything away from a focus band (tilt-shift) or a focus circle around the light point.",
        params: &[ch("mode", "Focus", &["Horizontal band", "Circle at light point"], 0.0), fp("focus", "Focus line (y)", 0.0, 1.0, 0.55), fp("range", "In-focus range", 0.0, 0.8, 0.12), fp("fall", "Falloff", 0.01, 1.0, 0.3), fp("blur", "Max blur (screen height)", 0.0, 0.08, 0.02)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float dist = abs(uv.y - p_focus);
  if (p_mode > 0.5) { dist = length(vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y)); }
  float rad = smoothstep(p_range, p_range + max(p_fall, 0.01), dist) * p_blur;
  vec4 acc = vec4(0.0);
  for (int i = 0; i < 32; i++) {
    float fi = float(i); float a = fi * 2.39996; float rr = sqrt((fi + 0.5) / 32.0) * rad;
    acc += tex(uv + vec2(cos(a) / asp, sin(a)) * rr);
  }
  return acc / 32.0;
}"## },
    Template { id: "motion_blur", label: "Motion blur", group: "Lens & camera", uses_light: true, light: [0.5, 0.5],
        desc: "Directional smear, zoom blur towards the light point, or a spin blur around it.",
        params: &[ch("mode", "Type", &["Directional", "Zoom", "Spin"], 0.0), fp("length", "Length", 0.0, 0.2, 0.025), fp("angle", "Angle (deg)", -180.0, 180.0, 0.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec4 acc = vec4(0.0);
  float a = p_angle * PI / 180.0; vec2 dir = vec2(cos(a) / asp, sin(a)) * p_length;
  vec2 dl = vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y);
  for (int i = 0; i < 16; i++) {
    float k = float(i) / 15.0 - 0.5; vec2 o = dir * k;
    if (p_mode > 0.5 && p_mode < 1.5) { o = (LIGHT - uv) * (k * p_length * 6.0); }
    if (p_mode > 1.5) { vec2 rr = rot2(dl, k * p_length * 8.0) - dl; o = vec2(rr.x / asp, rr.y); }
    acc += tex(uv + o);
  }
  return acc / 16.0;
}"## },
    Template { id: "pixelate", label: "Pixelate", group: "Lens & camera", uses_light: false, light: [0.5, 0.5],
        desc: "Chunky mosaic pixels.",
        params: &[fp("size", "Pixel size (px)", 1.0, 96.0, 6.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 cell = vec2(max(p_size, 1.0)) / RES;
  vec2 q = (floor(uv / cell) + vec2(0.5)) * cell;
  return tex(q);
}"## },
    // ------------------------------------------------------------------ Retro & glitch
    Template { id: "grain", label: "Film grain", group: "Retro & glitch", uses_light: false, light: [0.5, 0.5],
        desc: "Animated film grain, stronger in the shadows.",
        params: &[fp("amount", "Amount", 0.0, 0.6, 0.12), fp("size", "Grain size (px)", 0.5, 8.0, 1.5), fp("speed", "Flicker rate", 1.0, 60.0, 24.0), fp("lumaw", "Shadows only", 0.0, 1.0, 0.5), tg("colored", "Coloured grain", 0.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 cell = floor(uv * RES / max(p_size, 0.5)); float ph = floor(TIME * p_speed);
  float n = hash21(cell + vec2(ph * 37.1, ph * 11.3)) - 0.5;
  vec3 nn = vec3(n);
  if (p_colored > 0.5) { nn = vec3(n, hash21(cell + vec2(5.0 + ph, 9.0)) - 0.5, hash21(cell + vec2(13.0, 2.0 + ph)) - 0.5); }
  float w = 1.0 - p_lumaw * luma(unprem(c));
  return vec4(max(c.rgb + nn * p_amount * w * c.a, vec3(0.0)), c.a);
}"## },
    Template { id: "crt", label: "Scanlines / CRT", group: "Retro & glitch", uses_light: false, light: [0.5, 0.5],
        desc: "Curved CRT tube with scanlines, RGB phosphor mask and a little flicker.",
        params: &[fp("curve", "Curvature", 0.0, 0.4, 0.12), fp("scan", "Scanline depth", 0.0, 1.0, 0.35), fp("lines", "Scanlines (per screen)", 60.0, 1080.0, 240.0), fp("mask", "Phosphor mask", 0.0, 1.0, 0.25), fp("flicker", "Flicker", 0.0, 0.2, 0.03), fp("bright", "Brightness", 0.5, 2.0, 1.15)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 q = uv * 2.0 - vec2(1.0);
  vec2 w = q * (vec2(1.0) + vec2(q.y * q.y, q.x * q.x) * p_curve);
  vec2 u2 = w * 0.5 + vec2(0.5);
  vec4 t = tex(u2);
  float inside = 1.0;
  if (u2.x < 0.0 || u2.x > 1.0 || u2.y < 0.0 || u2.y > 1.0) { inside = 0.0; }
  float sl = 0.5 + 0.5 * sin(u2.y * p_lines * TAU);
  float scan = 1.0 - p_scan * (1.0 - sl);
  float tri = fmodf(floor(uv.x * RES.x), 3.0);
  vec3 mk = vec3(1.0 - p_mask);
  if (tri < 1.0) { mk.r = 1.0; } else { if (tri < 2.0) { mk.g = 1.0; } else { mk.b = 1.0; } }
  float fl = 1.0 + p_flicker * sin(TIME * 60.0);
  vec4 r = vec4(t.rgb * scan * mk * fl * p_bright, t.a);
  return r * inside + vec4(0.0, 0.0, 0.0, 1.0) * (1.0 - inside);
}"## },
    Template { id: "glitch", label: "Glitch / RGB split", group: "Retro & glitch", uses_light: false, light: [0.5, 0.5],
        desc: "Random horizontal slices jump sideways and the colour channels tear apart.",
        params: &[fp("amount", "Amount", 0.0, 1.0, 0.45), fp("blocks", "Slices", 4.0, 60.0, 16.0), fp("speed", "Changes per second", 1.0, 30.0, 8.0), fp("split", "RGB split", 0.0, 0.05, 0.008)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float t = floor(TIME * p_speed); float row = floor(uv.y * p_blocks);
  float h = hash21(vec2(row, t));
  float on = step(1.0 - p_amount * 0.5, h);
  float shift = (hash21(vec2(row + 7.0, t)) - 0.5) * 0.4 * on * p_amount;
  vec2 q = vec2(uv.x + shift, uv.y);
  float sp = p_split * (0.3 + on * 2.0);
  vec4 a = tex(q + vec2(sp, 0.0)); vec4 b = tex(q); vec4 e = tex(q - vec2(sp, 0.0));
  vec4 r = vec4(a.r, b.g, e.b, max(a.a, max(b.a, e.a)));
  float n = hash21(vec2(floor(uv.x * RES.x * 0.25), row + t)) * on;
  return r + vec4(vec3(n * 0.25 * p_amount), n * 0.25 * p_amount * 0.5);
}"## },
    Template { id: "vhs", label: "VHS tape", group: "Retro & glitch", uses_light: false, light: [0.5, 0.5],
        desc: "Tape wobble, rolling tracking error, colour bleed, noise and scanlines.",
        params: &[fp("wobble", "Wobble", 0.0, 0.02, 0.004), fp("track", "Tracking error", 0.0, 1.0, 0.5), fp("chroma", "Colour bleed", 0.0, 0.02, 0.005), fp("noise", "Tape noise", 0.0, 1.0, 0.35), fp("scan", "Scanlines", 0.0, 1.0, 0.25)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float t = TIME;
  float wob = sin(uv.y * 40.0 + t * 3.0) * p_wobble * 0.5 + (hash21(vec2(floor(uv.y * 240.0), floor(t * 20.0))) - 0.5) * p_wobble;
  float band = fract(uv.y * 0.6 - t * 0.12);
  float tr = smoothstep(0.9, 1.0, band) * p_track;
  float dx = wob + tr * (hash11(floor(uv.y * 120.0) + floor(t * 15.0)) - 0.3) * 0.08;
  vec2 q = vec2(uv.x + dx, uv.y);
  vec4 a = tex(q + vec2(p_chroma, 0.0)); vec4 b = tex(q); vec4 e = tex(q - vec2(p_chroma, 0.0));
  vec4 s = tex(q - vec2(0.004, 0.0)) * 0.5 + tex(q - vec2(0.009, 0.0)) * 0.25;
  vec4 r = vec4(a.r, b.g, e.b, max(a.a, max(b.a, e.a)));
  r = mix(r, r * 0.65 + s * 0.45, 0.5);
  float n = hash21(vec2(floor(uv.x * RES.x * 0.5), floor(uv.y * RES.y * 0.5) + floor(t * 30.0))) - 0.5;
  float sl = 1.0 - p_scan * 0.5 * (0.5 + 0.5 * sin(uv.y * RES.y * PI));
  float nz = n * p_noise * 0.3 * r.a + tr * hash21(vec2(floor(uv.x * RES.x * 0.3), floor(t * 30.0))) * 0.4 * r.a;
  return vec4(max(r.rgb * sl + vec3(nz), vec3(0.0)), r.a);
}"## },
    Template { id: "posterize", label: "Posterize", group: "Retro & glitch", uses_light: false, light: [0.5, 0.5],
        desc: "Reduces the number of colour levels, with optional ordered dithering.",
        params: &[fp("levels", "Levels", 2.0, 32.0, 5.0), fp("dither", "Dither", 0.0, 1.0, 0.4), ch("mode", "Apply to", &["Each channel", "Brightness only"], 0.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec3 col = unprem(c); float lv = max(p_levels, 2.0) - 1.0;
  vec2 pp = floor(uv * RES); float dth = fract(pp.x * 0.5 + pp.y * pp.y * 0.75) - 0.5;
  if (p_mode < 0.5) {
    col = floor(col * lv + vec3(0.5 + dth * p_dither)) / lv;
  } else {
    float l = luma(col); float lq = floor(l * lv + 0.5 + dth * p_dither) / lv;
    col = col * (lq / max(l, 0.001));
  }
  return vec4(sat3(col) * c.a, c.a);
}"## },
    // ------------------------------------------------------------------ Color
    Template { id: "grade", label: "Colour grade / tone map", group: "Color", uses_light: false, light: [0.5, 0.5],
        desc: "Exposure, contrast, saturation, white balance, split toning and a choice of tone-mapping curves.",
        params: &[fp("exposure", "Exposure (EV)", -3.0, 3.0, 0.0), fp("contrast", "Contrast", 0.0, 2.0, 1.1), fp("sat", "Saturation", 0.0, 2.0, 1.1), fp("temp", "Temperature", -1.0, 1.0, 0.0), fp("tint", "Tint", -1.0, 1.0, 0.0), fp("gamma", "Gamma", 0.4, 2.5, 1.0),
            ch("tone", "Tone map", &["None", "Reinhard", "ACES", "Filmic"], 0.0), fp("split", "Split toning", 0.0, 1.0, 0.0), cp("shadow", "Shadow tint", [0.55, 0.7, 1.0]), cp("high", "Highlight tint", [1.0, 0.8, 0.55])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec3 col = unprem(c) * pow(2.0, p_exposure);
  col = col * vec3(1.0 + p_temp * 0.25, 1.0, 1.0 - p_temp * 0.25) * vec3(1.0 + p_tint * 0.1, 1.0 - p_tint * 0.2, 1.0 + p_tint * 0.1);
  float l = luma(col);
  col = mix(vec3(l), col, p_sat);
  col = (col - vec3(0.5)) * p_contrast + vec3(0.5);
  col = max(col, vec3(0.0));
  if (p_tone > 0.5 && p_tone < 1.5) { col = col / (vec3(1.0) + col); }
  if (p_tone > 1.5 && p_tone < 2.5) { col = (col * (2.51 * col + vec3(0.03))) / (col * (2.43 * col + vec3(0.59)) + vec3(0.14)); }
  if (p_tone > 2.5) { vec3 x = max(vec3(0.0), col - vec3(0.004)); col = pow(max((x * (6.2 * x + vec3(0.5))) / (x * (6.2 * x + vec3(1.7)) + vec3(0.06)), vec3(0.0)), vec3(2.2)); }
  col = pow(sat3(col), vec3(1.0 / max(p_gamma, 0.1)));
  float sl = smoothstep(0.0, 1.0, luma(col));
  col = col * mix(mix(vec3(1.0), c_shadow * 1.6, p_split), mix(vec3(1.0), c_high * 1.6, p_split), sl);
  return vec4(sat3(col) * c.a, c.a);
}"## },
    Template { id: "tint_emit", label: "Tint / emission pulse", group: "Color", uses_light: false, light: [0.5, 0.5],
        desc: "Multiplies the picture by a colour or adds a pulsing emissive glow (2D take on a shader's emission).",
        params: &[ch("mode", "Mode", &["Multiply", "Add (emission)"], 1.0), fp("energy", "Energy", 0.0, 8.0, 1.0), fp("pulse", "Pulse", 0.0, 1.0, 0.0), fp("speed", "Pulse speed", 0.0, 20.0, 3.0), cp("tint", "Colour", [1.0, 0.42, 0.1])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float pu = 1.0 - p_pulse + p_pulse * (0.5 + 0.5 * sin(TIME * p_speed));
  if (p_mode > 0.5) { return vec4(c.rgb + c_tint * p_energy * pu * c.a, c.a); }
  return vec4(c.rgb * c_tint * p_energy * pu, c.a);
}"## },
    // ------------------------------------------------------------------ Layer
    Template { id: "outline", label: "Outline / edge glow", group: "Layer", uses_light: false, light: [0.5, 0.5],
        desc: "Draws a coloured outline around the opaque shapes. Best on an effect layer, or on a layer with transparent margins.",
        params: &[fp("width", "Width (screen height)", 0.0005, 0.03, 0.004), fp("opacity", "Opacity", 0.0, 1.0, 1.0), cp("tint", "Colour", [1.0, 0.45, 0.15])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float mx = 0.0;
  for (int i = 0; i < 16; i++) {
    float a = float(i) * 0.392699; vec2 o = vec2(cos(a) / asp, sin(a)) * p_width;
    mx = max(mx, tex(uv + o).a); mx = max(mx, tex(uv + o * 0.5).a);
  }
  float edge = sat(mx - c.a) * p_opacity;
  return over(c, vec4(c_tint * edge, edge));
}"## },
    Template { id: "drop_shadow", label: "Drop shadow", group: "Layer", uses_light: false, light: [0.5, 0.5],
        desc: "A soft shadow offset behind the shapes. Best on an effect layer, or on a layer with transparent margins.",
        params: &[fp("ox", "Offset X (screen height)", -0.1, 0.1, 0.012), fp("oy", "Offset Y", -0.1, 0.1, 0.02), fp("blur", "Blur", 0.0, 0.08, 0.012), fp("spread", "Spread", 0.0, 2.0, 0.3), fp("opacity", "Opacity", 0.0, 1.0, 0.6), cp("tint", "Colour", [0.0, 0.0, 0.0])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float acc = 0.0;
  for (int i = 0; i < 24; i++) {
    float fi = float(i); float a = fi * 2.39996; float rr = sqrt((fi + 0.5) / 24.0) * p_blur;
    acc += tex(uv - vec2(p_ox / asp, p_oy) + vec2(cos(a) / asp, sin(a)) * rr).a;
  }
  float sh = sat(acc / 24.0 * (1.0 + p_spread)) * p_opacity;
  return over(c, vec4(c_tint * sh, sh));
}"## },
    Template { id: "outer_glow", label: "Outer glow", group: "Layer", uses_light: false, light: [0.5, 0.5],
        desc: "A soft coloured halo around the shapes. Best on an effect layer, or on a layer with transparent margins.",
        params: &[fp("radius", "Radius (screen height)", 0.002, 0.12, 0.025), fp("intensity", "Intensity", 0.0, 4.0, 1.5), cp("tint", "Colour", [0.4, 0.8, 1.0])],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float acc = 0.0;
  for (int i = 0; i < 32; i++) {
    float fi = float(i); float a = fi * 2.39996; float q = (fi + 0.5) / 32.0;
    acc += tex(uv + vec2(cos(a) / asp, sin(a)) * sqrt(q) * p_radius).a * (1.0 - q * 0.5);
  }
  float g = sat(acc / 24.0 * p_intensity);
  return over(c, vec4(c_tint * g, g));
}"## },
];
