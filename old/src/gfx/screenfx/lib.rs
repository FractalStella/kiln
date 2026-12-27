#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PKind {
    Float,
    Color,
    Choice(&'static [&'static str]),
    Toggle,
}
pub struct PDef {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub kind: PKind,
    pub color: [f32; 3],
}
pub struct Template {
    pub id: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub desc: &'static str,
    pub params: &'static [PDef],
    pub uses_light: bool,
    pub light: [f32; 2],
    pub code: &'static str,
}

const fn fp(key: &'static str, label: &'static str, min: f32, max: f32, def: f32) -> PDef {
    PDef { key, label, min, max, def, kind: PKind::Float, color: [0.0; 3] }
}
const fn cp(key: &'static str, label: &'static str, color: [f32; 3]) -> PDef {
    PDef { key, label, min: 0.0, max: 1.0, def: 0.0, kind: PKind::Color, color }
}
const fn ch(key: &'static str, label: &'static str, opts: &'static [&'static str], def: f32) -> PDef {
    PDef { key, label, min: 0.0, max: opts.len() as f32 - 1.0, def, kind: PKind::Choice(opts), color: [0.0; 3] }
}
const fn tg(key: &'static str, label: &'static str, def: f32) -> PDef {
    PDef { key, label, min: 0.0, max: 1.0, def, kind: PKind::Toggle, color: [0.0; 3] }
}

impl Template {
    /// Whether the picture changes as time passes: the code reads the clock, itself or through the prelude's `framei`.
    pub fn uses_time(&self) -> bool {
        self.code.contains("TIME") || self.code.contains("framei(")
    }
}

pub const GROUPS: [&str; 8] = ["Light", "Weather", "Atmosphere", "Lens & camera", "Retro & glitch", "Colour", "Stylise", "Layer"];

pub fn find(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.id == id)
}

pub static TEMPLATES: &[Template] = &[
    Template {
        id: "god_rays",
        label: "God rays / light shafts",
        group: "Light",
        uses_light: true,
        light: [0.8, 0.12],
        desc: "Radial light shafts from a movable light point. Gaps in the picture (transparent pixels) let light through, bright pixels glow into streaks. Animated by default: the shafts shimmer, the whole fan sweeps slowly and the light breathes. Move the light with the handle in the preview.",
        params: &[
            fp("length", "Ray length", 0.1, 1.5, 0.95),
            fp("decay", "Decay", 0.85, 1.0, 0.97),
            fp("weight", "Intensity", 0.0, 4.0, 2.0),
            fp("threshold", "Bright threshold", 0.0, 1.0, 0.7),
            fp("sky", "Light through gaps", 0.0, 3.0, 0.6),
            fp("falloff", "Falloff from light", 0.0, 6.0, 1.8),
            fp("sun", "Light disc size", 0.0, 0.3, 0.05),
            fp("shimmer", "Ray shimmer (0 = steady)", 0.0, 1.0, 0.45),
            fp("rays", "Ray count", 3.0, 60.0, 14.0),
            fp("flow", "Shimmer speed (cycles/s)", 0.0, 2.0, 0.15),
            fp("sweep", "Sweep angle (deg)", 0.0, 30.0, 3.0),
            fp("sweep_speed", "Sweep speed (cycles/s)", 0.0, 1.0, 0.06),
            fp("pulse", "Light pulse", 0.0, 0.9, 0.12),
            fp("pulse_speed", "Pulse speed (cycles/s)", 0.0, 2.0, 0.25),
            cp("tint", "Light colour", [1.0, 0.86, 0.55]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y;
  float ang = p_sweep * 0.0174533 * sinr(TIME * p_sweep_speed * TAU);
  vec2 dv = rot2(vec2((LIGHT.x - uv.x) * asp, LIGHT.y - uv.y), ang) * (p_length / 48.0);
  vec2 d = vec2(dv.x / asp, dv.y);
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
  float th = angle2(dp.y, dp.x);
  float n1 = floor(p_rays + 0.5); float n2 = floor(p_rays * 2.3 + 0.5); float n3 = floor(p_rays * 0.55 + 0.5) + 1.0;
  float shim = sin(th * n1 + TAU * fract(TIME * p_flow)) * 0.5 + sin(th * n2 - TAU * fract(TIME * p_flow * 0.73) + 1.3) * 0.3 + sin(th * n3 + TAU * fract(TIME * p_flow * 0.41) + 2.1) * 0.2;
  float pul = 1.0 + p_pulse * sinr(TIME * p_pulse_speed * TAU);
  acc = acc * max(1.0 + p_shimmer * shim, 0.0) * pul;
  float disc = (1.0 - smoothstep(0.0, max(p_sun, 0.001), length(dp))) * 1.5 + exp(-length(dp) * 9.0) * 0.5;
  return glow(c, vec3(acc + disc * pul) * c_tint);
}"##,
    },
    Template {
        id: "bloom",
        label: "Bloom / glow",
        group: "Light",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Bright areas bleed soft light around themselves. Optional pulse makes the glow breathe.",
        params: &[
            fp("threshold", "Threshold", 0.0, 1.0, 0.55),
            fp("intensity", "Intensity", 0.0, 4.0, 1.4),
            fp("radius", "Radius (screen height)", 0.002, 0.15, 0.035),
            fp("pulse", "Pulse", 0.0, 0.9, 0.0),
            fp("pulse_speed", "Pulse speed (cycles/s)", 0.0, 4.0, 0.5),
            cp("tint", "Tint", [1.0, 0.95, 0.9]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec3 acc = vec3(0.0); float ws = 0.0;
  float rad = p_radius * (1.0 + 0.3 * p_pulse * sinr(TIME * p_pulse_speed * TAU));
  for (int i = 0; i < 40; i++) {
    float fi = float(i); float a = fi * 2.39996; float q = (fi + 0.5) / 40.0; float rr = sqrt(q) * rad;
    vec2 o = vec2(cos(a) / asp, sin(a)) * rr;
    vec4 t = tex(uv + o); vec3 b = max(t.rgb - vec3(p_threshold * t.a), vec3(0.0));
    float w = 1.0 - q * 0.6; acc += b * w; ws += w;
  }
  float pul = 1.0 + p_pulse * sinr(TIME * p_pulse_speed * TAU);
  return glow(c, acc / ws * p_intensity * pul * c_tint * 2.0);
}"##,
    },
    Template {
        id: "lens_flare",
        label: "Lens flare",
        group: "Light",
        uses_light: true,
        light: [0.78, 0.2],
        desc: "Core glow, anamorphic streak and ghost rings along the line through the screen centre. Position with the light handle; pulse and wobble make it live.",
        params: &[
            fp("intensity", "Intensity", 0.0, 3.0, 1.0),
            fp("glow", "Core glow", 0.0, 3.0, 1.0),
            fp("streak", "Streak", 0.0, 3.0, 1.0),
            fp("ghosts", "Ghosts", 0.0, 6.0, 4.0),
            fp("spacing", "Ghost spacing", 0.2, 2.0, 0.7),
            fp("pulse", "Pulse", 0.0, 0.9, 0.1),
            fp("wobble", "Ghost wobble", 0.0, 0.3, 0.02),
            fp("pulse_speed", "Pulse speed (cycles/s)", 0.0, 4.0, 0.4),
            cp("tint", "Colour", [1.0, 0.9, 0.75]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 axis = vec2(0.5) - LIGHT; vec3 acc = vec3(0.0);
  float ph = sinr(TIME * p_pulse_speed * TAU);
  vec2 dl = vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y); float r = length(dl);
  acc += c_tint * (0.02 / (r + 0.02)) * 0.5 * p_glow;
  acc += c_tint * exp(-abs(dl.y) * 80.0) * exp(-abs(dl.x) * 2.5) * 0.4 * p_streak * (1.0 + p_pulse * sinr(TIME * p_pulse_speed * TAU * 1.7 + 1.0));
  for (int i = 1; i < 7; i++) {
    float fi = float(i);
    if (fi <= p_ghosts) {
      vec2 gp = LIGHT + axis * fi * (p_spacing + p_wobble * ph);
      vec2 dg = vec2((uv.x - gp.x) * asp, uv.y - gp.y); float rg = length(dg); float sz = 0.025 + 0.014 * fi;
      float g = (1.0 - smoothstep(sz * 0.85, sz, rg)) * 0.12 + exp(-abs(rg - sz) * 110.0) * 0.45;
      vec3 gc = vec3(0.6 + 0.4 * sin(fi * 2.1), 0.6 + 0.4 * sin(fi * 2.1 + 2.0), 0.6 + 0.4 * sin(fi * 2.1 + 4.0));
      float edge = 1.0 - sat(length(gp - vec2(0.5)) * 1.1);
      acc += gc * c_tint * g * edge;
    }
  }
  return glow(c, acc * p_intensity * (1.0 + p_pulse * ph));
}"##,
    },
    Template {
        id: "sun_beams",
        label: "Sun beams through windows",
        group: "Light",
        uses_light: true,
        light: [0.85, 0.0],
        desc: "Parallel shafts of sunlight as if cast through window panes, with drifting haze. The light point is the window position. The beams sway, shimmer and drift.",
        params: &[
            fp("angle", "Angle", -80.0, 80.0, 28.0),
            fp("count", "Beam count", 1.0, 16.0, 5.0),
            fp("width", "Beam width", 0.05, 0.95, 0.45),
            fp("soft", "Softness", 0.01, 0.8, 0.25),
            fp("falloff", "Length falloff", 0.0, 4.0, 0.9),
            fp("haze", "Haze", 0.0, 1.0, 0.5),
            fp("drift", "Drift speed", 0.0, 2.0, 0.3),
            fp("intensity", "Intensity", 0.0, 3.0, 1.3),
            fp("sway", "Sway angle (deg)", 0.0, 30.0, 4.0),
            fp("sway_speed", "Sway speed (cycles/s)", 0.0, 1.0, 0.07),
            fp("shimmer", "Beam shimmer", 0.0, 1.0, 0.25),
            fp("flow", "Shimmer speed (cycles/s)", 0.0, 2.0, 0.3),
            cp("tint", "Colour", [1.0, 0.85, 0.55]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 d = vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y);
  float a = (p_angle + p_sway * sinr(TIME * p_sway_speed * TAU)) * PI / 180.0; vec2 dir = vec2(sin(a), cos(a)); vec2 perp = vec2(dir.y, -dir.x);
  float along = dot(d, dir); float side = dot(d, perp);
  float bx = side * p_count * 1.5 + fract(TIME * p_drift * 0.03);
  float fr = abs(fract(bx) - 0.5) * 2.0;
  float beam = 1.0 - smoothstep(p_width, p_width + max(p_soft, 0.01), fr);
  float bi = floor(bx);
  float bl = 1.0 - p_shimmer * 0.5 + p_shimmer * 0.5 * sinr(TIME * p_flow * TAU * (0.6 + hash11(bi)) + hash11(bi + 9.0) * TAU);
  float fall = exp(-max(along, 0.0) * p_falloff) * smoothstep(-0.05, 0.1, along);
  float hz = mix(1.0, fbm(vec2(side * 4.0 + TIME * p_drift * 0.1, along * 2.5)) * 1.6, p_haze);
  return glow(c, c_tint * beam * bl * fall * hz * p_intensity * 0.7);
}"##,
    },
    Template {
        id: "sparkles",
        label: "Sparkles / twinkle",
        group: "Light",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Four-point star glints that twinkle in and out, optionally only on bright parts of the image. Big glints are never cut off at their cell.",
        params: &[
            fp("density", "Density", 0.0, 1.0, 0.45),
            fp("size", "Size", 0.005, 0.08, 0.025),
            fp("speed", "Twinkle speed", 0.1, 6.0, 1.5),
            fp("gate", "Only on bright parts", 0.0, 1.0, 0.0),
            fp("thr", "Bright threshold", 0.0, 1.0, 0.6),
            fp("intensity", "Intensity", 0.0, 3.0, 1.3),
            fp("sharp", "Twinkle sharpness", 1.0, 8.0, 3.0),
            fp("rot", "Star rotation (deg)", 0.0, 45.0, 0.0),
            cp("tint", "Colour", [1.0, 0.95, 0.75]),
        ],
        code: r##"
float spark_layer(vec2 uv, float asp, float sc, float seed, float kk) {
  float s2 = sc * kk;
  vec2 p = vec2(uv.x * asp, uv.y) * s2; vec2 base = floor(p); vec2 fp0 = p - base - vec2(0.5);
  float sz = p_size * s2; float rch = reach(sz * 1.6);
  float ca = cos(p_rot * 0.0174533); float sa = sin(p_rot * 0.0174533);
  float acc = 0.0;
  for (int jy = -2; jy <= 2; jy++) {
    for (int jx = -2; jx <= 2; jx++) {
      if (abs(float(jx)) <= rch && abs(float(jy)) <= rch) {
        vec2 off = vec2(float(jx), float(jy)); vec2 id = base + off;
        float h = hash21(id + vec2(seed));
        float on = step(1.0 - p_density * 0.5, h);
        vec2 f = fp0 - off - (hash22(id + vec2(seed + 3.0)) - vec2(0.5)) * 0.5;
        f = vec2(f.x * ca + f.y * sa, f.y * ca - f.x * sa);
        float tw = pow(max(0.0, sinr(TIME * p_speed * (0.5 + h) * 3.0 + h * 40.0)), p_sharp);
        vec2 a = abs(f) / sz;
        float cr = exp(-a.x * 14.0) * exp(-a.y * 2.2) + exp(-a.y * 14.0) * exp(-a.x * 2.2);
        float core = exp(-length(f) / sz * 4.0);
        acc += on * tw * (cr * 0.8 + core);
      }
    }
  }
  return acc;
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float kk = fitk(p_size * 40.0);
  float s = spark_layer(uv, asp, 22.0, 1.0, kk) + spark_layer(uv, asp, 40.0, 2.0, kk) * 0.7;
  float m = 1.0;
  if (p_gate > 0.0) { m = mix(1.0, smoothstep(p_thr - 0.25, p_thr, luma(unprem(c))) * c.a, p_gate); }
  return glow(c, c_tint * s * m * p_intensity);
}"##,
    },
    Template {
        id: "aurora",
        label: "Aurora",
        group: "Light",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Slow ribbons of northern lights in the sky, behind the picture's content.",
        params: &[
            fp("speed", "Speed", 0.0, 1.0, 0.12),
            fp("height", "Sky height", 0.1, 1.0, 0.6),
            fp("intensity", "Intensity", 0.0, 3.0, 1.3),
            fp("shimmer", "Ray shimmer speed", 0.0, 3.0, 1.0),
            fp("wave", "Ribbon wave", 0.0, 1.0, 0.5),
            cp("a", "Colour A", [0.2, 1.0, 0.5]),
            cp("b", "Colour B", [0.6, 0.3, 1.0]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float t = TIME * p_speed; vec3 acc = vec3(0.0);
  for (int i = 0; i < 3; i++) {
    float fi = float(i);
    float x = uv.x * asp * (1.2 + fi * 0.6) + t * (0.6 + fi * 0.3) + fi * 4.0;
    float w = vnoise(vec2(x, t * 2.0 + fi * 9.0)) + 0.5 * vnoise(vec2(x * 2.3, t * 3.0));
    float base = p_height * (0.45 + 0.7 * p_wave * w);
    float prof = exp(-max(base - uv.y, 0.0) * 5.0) * (1.0 - smoothstep(base, base + 0.05, uv.y));
    float rays = 0.35 + vnoise(vec2(x * 16.0, fi * 5.0 + TIME * p_shimmer * 0.048));
    vec3 col = mix(c_a, c_b, sat((base - uv.y) * 2.5 + fi * 0.15));
    acc += col * prof * rays * 0.45;
  }
  return glow(c, acc * p_intensity * (1.0 - c.a * 0.9));
}"##,
    },
    Template {
        id: "rain",
        label: "Rain",
        group: "Weather",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Falling rain streaks in up to three depth layers, computed analytically in the shader. Long streaks run through the neighbouring cells so they never cut off.",
        params: &[
            fp("density", "Density", 0.0, 1.0, 0.55),
            fp("speed", "Fall speed", 0.1, 5.0, 1.6),
            fp("angle", "Slant (deg)", -45.0, 45.0, 10.0),
            fp("length", "Streak length", 0.05, 1.0, 0.4),
            fp("thick", "Thickness", 0.05, 1.0, 0.3),
            fp("layers", "Depth layers", 1.0, 3.0, 3.0),
            fp("intensity", "Opacity", 0.0, 1.0, 0.55),
            fp("gust", "Wind gusts (deg)", 0.0, 30.0, 0.0),
            fp("gust_speed", "Gust speed (cycles/s)", 0.0, 1.0, 0.15),
            cp("tint", "Colour", [0.75, 0.82, 1.0]),
        ],
        code: r##"
float rain_layer(vec2 uv, float asp, float sc, float spd, float ang, float seed) {
  vec2 p = rot2(vec2(uv.x * asp, uv.y), ang);
  float colx = p.x * sc; float id = floor(colx); float fx = colx - id;
  float h = hash21(vec2(id, seed));
  vec4 g = gridp(vec2(0.0, p.y * sc * 0.18 + h * 10.0), vec2(0.0, TIME * spd * (0.6 + 0.8 * h)));
  float acc = 0.0;
  for (int k = 0; k < 3; k++) {
    float cell = g.y + float(k);
    float on = step(1.0 - p_density, hash21(vec2(id + seed, cell)));
    float hp = 0.35 + 0.6 * hash21(vec2(cell, id * 3.7));
    float dd = hp + float(k) - g.w; float s = 0.0;
    if (dd >= 0.0) { s = clamp(1.0 - dd / max(p_length, 0.01), 0.0, 1.0); } else { s = clamp(1.0 + dd * 40.0, 0.0, 1.0); }
    float w = 1.0 - smoothstep(0.0, p_thick * 0.5, abs(fx - 0.5));
    acc += on * s * s * w;
  }
  return acc;
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float a = (p_angle + p_gust * sinr(TIME * p_gust_speed * TAU)) * PI / 180.0; float acc = 0.0;
  for (int i = 0; i < 3; i++) {
    float fi = float(i);
    if (fi < p_layers) { acc += rain_layer(uv, asp, 38.0 + fi * 26.0, p_speed * (1.0 + fi * 0.5), a, fi * 13.7) * (1.0 - fi * 0.25); }
  }
  float al = sat(acc * p_intensity);
  return over(vec4(c_tint * al, al), c);
}"##,
    },
    Template {
        id: "snow",
        label: "Snow",
        group: "Weather",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Drifting snowflakes in several depth layers. Flakes are drawn from the neighbouring cells too, so even the biggest flakes are never cut off.",
        params: &[
            fp("density", "Density", 0.0, 1.0, 0.6),
            fp("size", "Flake size", 0.005, 0.08, 0.03),
            fp("speed", "Fall speed", 0.0, 3.0, 0.5),
            fp("sway", "Sway", 0.0, 2.0, 0.6),
            fp("sway_speed", "Sway speed", 0.0, 4.0, 1.0),
            fp("wind", "Wind (+ right)", -2.0, 2.0, 0.1),
            fp("gust", "Wind gusts", 0.0, 1.0, 0.3),
            fp("layers", "Depth layers", 1.0, 3.0, 3.0),
            fp("intensity", "Opacity", 0.0, 1.0, 0.9),
            cp("tint", "Colour", [1.0, 1.0, 1.0]),
        ],
        code: r##"
float snow_layer(vec2 uv, float asp, float sc, float spd, float seed, float kk) {
  float s2 = sc * kk;
  vec2 p = vec2(uv.x * asp, uv.y) * s2;
  float wx = (p_wind * TIME + p_gust * 1.5 * sinr(TIME * 0.5 + seed)) * s2 * 0.2;
  vec4 g = gridp(p, vec2(wx, TIME * spd * s2 * 0.3));
  float rch = reach(p_size * s2 * 1.1);
  float acc = 0.0;
  for (int jy = -2; jy <= 2; jy++) {
    for (int jx = -2; jx <= 2; jx++) {
      if (abs(float(jx)) <= rch && abs(float(jy)) <= rch) {
        vec2 off = vec2(float(jx), float(jy)); vec2 id = g.xy + off; vec2 f = g.zw - off - vec2(0.5);
        float h = hash21(id + vec2(seed, seed * 2.0));
        vec2 j = (hash22(id + vec2(seed)) - vec2(0.5)) * 0.6;
        f.x = f.x + sinr(TIME * p_sway_speed * (0.6 + h) + h * 6.28) * 0.18 * p_sway;
        f = f - j;
        float r = p_size * s2 * (0.5 + 0.6 * h);
        float on = step(1.0 - p_density, hash21(id + vec2(31.0 + seed)));
        acc += on * (1.0 - smoothstep(r * 0.4, r, length(f)));
      }
    }
  }
  return acc;
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float acc = 0.0; float kk = fitk(p_size * 25.0 * 1.1);
  for (int i = 0; i < 3; i++) {
    float fi = float(i);
    if (fi < p_layers) { acc += snow_layer(uv, asp, 9.0 + fi * 8.0, p_speed * (1.0 + fi * 0.4), fi * 5.3 + 1.0, kk) * (1.0 - fi * 0.2); }
  }
  float al = sat(acc * p_intensity);
  return over(vec4(c_tint * al, al), c);
}"##,
    },
    Template {
        id: "petals",
        label: "Falling petals / leaves",
        group: "Weather",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Tumbling petals or leaves drifting down on the wind. Pick two colours for the palette (sakura, autumn leaves...). Big petals overlap neighbouring cells instead of being cut off.",
        params: &[
            fp("density", "Density", 0.0, 1.0, 0.45),
            fp("size", "Size", 0.01, 0.12, 0.05),
            fp("speed", "Fall speed", 0.0, 2.0, 0.3),
            fp("wind", "Wind", -1.5, 1.5, 0.25),
            fp("gust", "Wind gusts", 0.0, 1.0, 0.3),
            fp("sway", "Sway", 0.0, 2.0, 0.8),
            fp("sway_speed", "Sway speed", 0.0, 4.0, 1.0),
            fp("spin", "Spin", 0.0, 6.0, 1.6),
            fp("flutter", "3D flutter", 0.0, 1.0, 0.7),
            fp("layers", "Depth layers", 1.0, 3.0, 2.0),
            cp("a", "Colour A", [1.0, 0.62, 0.74]),
            cp("b", "Colour B", [1.0, 0.88, 0.92]),
        ],
        code: r##"
vec4 petal_layer(vec2 uv, float asp, float sc, float seed, float kk) {
  float s2 = sc * kk;
  vec2 p = vec2(uv.x * asp, uv.y) * s2;
  float wx = (p_wind * TIME + p_gust * 1.2 * sinr(TIME * 0.45 + seed)) * s2 * 0.25;
  vec4 g = gridp(p, vec2(wx, TIME * p_speed * s2 * 0.25));
  float rch = reach(p_size * s2 * 1.4);
  vec4 acc = vec4(0.0);
  for (int jy = -2; jy <= 2; jy++) {
    for (int jx = -2; jx <= 2; jx++) {
      if (abs(float(jx)) <= rch && abs(float(jy)) <= rch) {
        vec2 off = vec2(float(jx), float(jy)); vec2 id = g.xy + off; vec2 f = g.zw - off - vec2(0.5);
        float h = hash21(id + vec2(seed)); float h2 = hash21(id + vec2(seed + 7.7, 3.3));
        float on = step(1.0 - p_density, hash21(id + vec2(seed * 3.0 + 1.0)));
        f = f - (hash22(id + vec2(seed + 2.0)) - vec2(0.5)) * 0.5;
        f.x = f.x + sinr(TIME * p_sway_speed * (0.7 + h) * 1.3 + h * 6.28) * 0.25 * p_sway;
        float aa = TAU * fract((h2 * 6.28 + TIME * p_spin * (0.5 + h)) * 0.15915494);
        f = rot2(f, aa);
        float flip = mix(1.0, abs(cosr(TIME * (0.8 + h2) + h * 6.28)), p_flutter);
        float sz = p_size * s2 * (0.6 + 0.8 * h);
        vec2 e = vec2(f.x / sz, f.y / (sz * 0.55 * max(flip, 0.15)));
        e.y = e.y * (1.0 + 0.45 * e.x);
        float shape = 1.0 - smoothstep(0.8, 1.0, length(e));
        vec3 col = mix(c_a, c_b, h2) * (0.8 + 0.2 * e.x);
        float al = shape * on;
        acc = over(vec4(col * al, al), acc);
      }
    }
  }
  return acc;
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec4 acc = vec4(0.0); float kk = fitk(p_size * 9.5 * 1.4);
  for (int i = 0; i < 3; i++) {
    float fi = float(i);
    if (fi < p_layers) { acc = over(petal_layer(uv, asp, 6.0 + fi * 3.5, fi * 4.1 + 1.0, kk), acc); }
  }
  return over(acc, c);
}"##,
    },
    Template {
        id: "dust",
        label: "Dust motes",
        group: "Weather",
        uses_light: true,
        light: [0.8, 0.1],
        desc: "Soft floating particles that twinkle and glow brighter near the light point. Drift direction, wandering and twinkle are adjustable.",
        params: &[
            fp("density", "Density", 0.0, 1.0, 0.5),
            fp("size", "Size", 0.004, 0.05, 0.014),
            fp("speed", "Drift speed", 0.0, 1.0, 0.08),
            fp("dir", "Drift direction (deg, 90 = down)", -180.0, 180.0, 110.0),
            fp("turb", "Wandering", 0.0, 2.0, 0.4),
            fp("twinkle", "Twinkle", 0.0, 1.0, 0.7),
            fp("twinkle_speed", "Twinkle speed", 0.0, 4.0, 1.0),
            fp("beam", "Brighter near light", 0.0, 3.0, 1.2),
            fp("intensity", "Intensity", 0.0, 3.0, 1.2),
            cp("tint", "Colour", [1.0, 0.9, 0.7]),
        ],
        code: r##"
float mote_layer(vec2 uv, float asp, float sc, float seed, float kk) {
  float s2 = sc * kk;
  vec2 p = vec2(uv.x * asp, uv.y) * s2;
  float da = p_dir * 0.0174533;
  vec4 g = gridp(p, vec2(cos(da), sin(da)) * (TIME * p_speed * s2 * 0.427));
  float rch = reach(p_size * s2 * 1.5);
  float acc = 0.0;
  for (int jy = -2; jy <= 2; jy++) {
    for (int jx = -2; jx <= 2; jx++) {
      if (abs(float(jx)) <= rch && abs(float(jy)) <= rch) {
        vec2 off = vec2(float(jx), float(jy)); vec2 id = g.xy + off; vec2 f = g.zw - off - vec2(0.5);
        float h = hash21(id + vec2(seed));
        float on = step(1.0 - p_density, hash21(id + vec2(seed * 2.0 + 9.0)));
        f = f - (hash22(id + vec2(seed + 5.0)) - vec2(0.5)) * 0.6;
        f.x = f.x + sinr(TIME * 0.7 * (0.5 + h) + h * 20.0) * 0.5 * p_turb;
        f.y = f.y + sinr(TIME * 0.5 * (0.5 + h) + h * 33.0) * 0.3 * p_turb;
        float r = p_size * s2 * (0.5 + h);
        float tw = 1.0 - p_twinkle + p_twinkle * (0.5 + 0.5 * sinr(TIME * p_twinkle_speed * (1.0 + h * 3.0) + h * 50.0));
        acc += on * tw * exp(-length(f) / r * 2.5);
      }
    }
  }
  return acc;
}
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float kk = fitk(p_size * 27.0 * 1.5);
  float s = mote_layer(uv, asp, 8.0, 1.0, kk) + mote_layer(uv, asp, 15.0, 2.0, kk) * 0.8 + mote_layer(uv, asp, 27.0, 3.0, kk) * 0.6;
  float near = 1.0 + p_beam * exp(-length(vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y)) * 2.0);
  return glow(c, c_tint * s * near * p_intensity * 0.8);
}"##,
    },
    Template {
        id: "fog",
        label: "Drifting fog / mist",
        group: "Atmosphere",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Animated noise fog that rolls across the scene; optionally hugging the ground. Pick the drift direction and how much the banks churn.",
        params: &[
            fp("density", "Density", 0.0, 1.5, 0.6),
            fp("scale", "Scale", 0.5, 8.0, 2.4),
            fp("speed", "Drift speed", 0.0, 1.0, 0.06),
            fp("dir", "Drift direction (deg, 90 = down)", -180.0, 180.0, 22.0),
            fp("turb", "Turbulence (churn)", 0.0, 2.0, 1.0),
            fp("ground", "Ground fog", 0.0, 1.0, 0.0),
            fp("height", "Ground height", 0.05, 1.0, 0.5),
            cp("tint", "Colour", [0.78, 0.82, 0.9]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 q = vec2(uv.x * asp, uv.y) * p_scale; float t = TIME * p_speed;
  float da = p_dir * 0.0174533; vec2 dv = vec2(cos(da), sin(da));
  float n = fbm(q + dv * t * 1.08);
  vec2 dv2 = rot2(dv, -0.3);
  float n2 = fbm(q * 1.7 - dv2 * t * 1.3 * p_turb + vec2(n * 2.0));
  float f = smoothstep(0.25, 0.85, mix(n, n2, 0.5));
  float hb = mix(1.0, smoothstep(0.0, 1.0, (uv.y - (1.0 - p_height)) / max(p_height, 0.05)), p_ground);
  float al = sat(f * p_density * hb);
  return over(vec4(c_tint * al, al), c);
}"##,
    },
    Template {
        id: "steam",
        label: "Steam / vapour mist",
        group: "Atmosphere",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Warm, soft wisps of vapour that rise and curl, like body heat or a hot bath. With 'Rise from the picture' up, the mist only forms above the opaque shapes below the effect (a body, a cup, a vent); at 0 it fills the whole frame. Put it on an effect layer above the characters, and draw a mask on that layer (Mask tool, K) to say where the mist appears and where it does not.",
        params: &[
            fp("density", "Density", 0.0, 1.5, 0.7),
            fp("scale", "Wisp size (higher = smaller)", 1.0, 10.0, 3.2),
            fp("stretch", "Height (lower = taller wisps)", 0.2, 3.0, 0.6),
            fp("speed", "Rise speed", 0.0, 1.0, 0.12),
            fp("curl", "Curl / sway", 0.0, 2.0, 1.0),
            fp("cutoff", "Thickness (higher = thinner)", 0.2, 0.8, 0.42),
            fp("soft", "Softness", 0.05, 0.6, 0.3),
            fp("follow", "Rise from the picture", 0.0, 1.0, 0.7),
            fp("reach", "Rise height", 0.5, 4.0, 2.0),
            cp("tint", "Colour", [0.97, 0.93, 0.95]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float t = TIME * p_speed;
  vec2 p = vec2(uv.x * asp, uv.y);
  vec2 q = vec2(p.x * p_scale, p.y * p_scale * p_stretch + t);
  float warp = fbm(q * 0.7 + vec2(4.1, t * 0.5)) - 0.5;
  vec2 q2 = vec2(q.x + warp * p_curl * 2.0 + sinr(t * 0.6 + p.y * 3.0) * 0.15 * p_curl, q.y * 1.3 + 9.0 - t * 0.35);
  float n = fbm(q + vec2(warp * p_curl, 0.0)) * 0.6 + fbm(q2) * 0.4;
  float wisp = smoothstep(p_cutoff, p_cutoff + p_soft, n);
  float emit = 0.0;
  for (int i = 0; i < 8; i++) {
    float fi = float(i);
    float a = tex(uv + vec2(0.0, (fi + 1.0) * 0.025 * p_reach)).a;
    emit = max(emit, a * (1.0 - fi / 8.0));
  }
  float src = mix(1.0, emit, p_follow);
  float al = sat(wisp * src * p_density);
  vec3 col = c_tint * (0.85 + 0.15 * n);
  return over(vec4(col * al, al), c);
}"##,
    },
    Template {
        id: "sweat",
        label: "Sweat / wet skin",
        group: "Layer",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Glossy beads of sweat on the opaque parts of the picture, some of them running down in streaks, plus a soft wet sheen. Each bead magnifies the skin under it and has a dark rim and a bright highlight. Works on an effect layer (everything below) or as a layer shader. Draw a mask on the effect layer (Mask tool, K) to choose which parts of the body get sweat.",
        params: &[
            fp("amount", "Bead amount", 0.0, 1.0, 0.35),
            fp("size", "Bead spacing (px)", 8.0, 90.0, 28.0),
            fp("bead", "Bead size", 0.3, 2.0, 1.0),
            fp("run", "Beads that run", 0.0, 1.0, 0.4),
            fp("run_len", "Run length", 0.2, 1.2, 0.8),
            fp("run_speed", "Run speed", 0.0, 0.6, 0.12),
            fp("shine", "Highlight", 0.0, 2.0, 1.0),
            fp("edge", "Rim darkness", 0.0, 1.0, 0.5),
            fp("refract", "Magnify skin", 0.0, 1.0, 0.4),
            fp("wet", "Bead clarity", 0.0, 1.0, 0.6),
            fp("gloss", "Wet sheen", 0.0, 1.0, 0.25),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float cs = max(p_size, 6.0);
  vec2 px = uv * RES;
  vec2 gi = floor(px / cs);
  vec3 add = vec3(0.0); float dark = 0.0; vec2 off = vec2(0.0); float wet = 0.0;
  for (int j = 0; j < 3; j++) {
    for (int i = 0; i < 3; i++) {
      vec2 cell = gi + vec2(float(i) - 1.0, float(j) - 1.0);
      float h1 = hash21(cell + vec2(11.0, 3.0)); float h2 = hash21(cell + vec2(5.0, 17.0)); float h3 = hash21(cell + vec2(23.0, 9.0)); float h4 = hash21(cell + vec2(31.0, 41.0));
      vec2 cp = (cell + vec2(0.2 + 0.6 * h2, 0.1 + 0.4 * h3)) * cs;
      float on = tex(cp / RES).a;
      if (h1 < p_amount && on > 0.5) {
        float r = cs * (0.1 + 0.14 * h4) * p_bead;
        float run = 0.0;
        if (hash21(cell + vec2(2.0, 71.0)) < p_run) { run = fract(TIME * p_run_speed * (0.5 + h3) + h1 * 7.0) * cs * 0.9 * p_run_len; }
        vec2 pa = px - cp; vec2 ba = vec2(0.0, run);
        float hh = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
        float dist = length(pa - ba * hh);
        float rr = r * (0.55 + 0.45 * hh);
        float cov = 1.0 - smoothstep(rr - 1.0, rr + 1.0, dist);
        if (cov > 0.0) {
          vec2 lp = (pa - ba * hh) / max(rr, 1.0);
          vec2 hv = lp - vec2(-0.35, -0.4);
          float hl = exp(-3.0 * dot(hv, hv));
          float rim = smoothstep(0.5, 1.0, length(lp));
          add = add + vec3(1.0) * hl * cov * p_shine;
          dark = max(dark, cov * rim * p_edge);
          off = off + lp * cov * p_refract * rr;
          wet = max(wet, cov * p_wet);
        }
      }
    }
  }
  vec4 base = mix(c, tex(uv - off / RES), sat(wet));
  float sh = fbm(px / (cs * 2.5) + vec2(TIME * 0.03, 0.0));
  vec3 gloss = vec3(1.0, 0.97, 0.92) * smoothstep(0.55, 0.85, sh) * p_gloss * c.a;
  vec3 rgb = base.rgb * (1.0 - sat(dark) * 0.55) + (add + gloss) * c.a;
  return vec4(rgb, base.a);
}"##,
    },
    Template {
        id: "haze",
        label: "Heat haze / water ripple",
        group: "Atmosphere",
        uses_light: true,
        light: [0.5, 0.5],
        desc: "Wobbling refraction. Haze = rising heat shimmer; Ripple = concentric water rings spreading from the light point.",
        params: &[
            ch("mode", "Mode", &["Heat haze", "Water ripple"], 0.0),
            fp("strength", "Strength", 0.0, 0.05, 0.006),
            fp("scale", "Scale", 1.0, 40.0, 8.0),
            fp("speed", "Speed", 0.0, 4.0, 1.0),
            fp("reach", "Ripple reach", 0.2, 6.0, 2.0),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 off = vec2(0.0);
  if (p_mode < 0.5) {
    vec2 q = vec2(uv.x * asp, uv.y) * p_scale;
    off = vec2(vnoise(q + vec2(0.0, TIME * p_speed * 2.0)) - 0.5, vnoise(q + vec2(7.3, TIME * p_speed * 1.7)) - 0.5) * p_strength * 2.0;
  } else {
    vec2 dl = vec2((uv.x - LIGHT.x) * asp, uv.y - LIGHT.y); float r = length(dl);
    float w = sinr(r * p_scale * 6.0 - TIME * p_speed * 4.0) * exp(-r * p_reach);
    vec2 dir = dl / max(r, 0.0001);
    off = vec2(dir.x / asp, dir.y) * w * p_strength;
  }
  return tex(uv + off);
}"##,
    },
    Template {
        id: "wave_warp",
        label: "Wave warp",
        group: "Atmosphere",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Sine wobble of the picture (flags, water reflections, dream sequences).",
        params: &[
            fp("amp", "Amount", 0.0, 0.1, 0.012),
            fp("freq", "Frequency", 0.5, 40.0, 7.0),
            fp("speed", "Speed", 0.0, 8.0, 1.5),
            fp("phase", "Phase offset (cycles)", 0.0, 1.0, 0.0),
            ch("axis", "Direction", &["Vertical offset", "Horizontal offset"], 1.0),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 o = vec2(0.0); float ph = TIME * p_speed + p_phase * TAU;
  if (p_axis < 0.5) { o.y = sinr(uv.x * asp * p_freq + ph) * p_amp; } else { o.x = sinr(uv.y * p_freq + ph) * p_amp / asp; }
  return tex(uv + o);
}"##,
    },
    Template {
        id: "uv_scroll",
        label: "Tile / scroll",
        group: "Atmosphere",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Tiles the image and scrolls it over time (conveyor, water, parallax sky).",
        params: &[
            fp("tx", "Tile X", 0.25, 16.0, 1.0),
            fp("ty", "Tile Y", 0.25, 16.0, 1.0),
            fp("sx", "Scroll X", -2.0, 2.0, 0.1),
            fp("sy", "Scroll Y", -2.0, 2.0, 0.0),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 q = fract(uv * vec2(p_tx, p_ty) + vec2(p_sx, p_sy) * TIME);
  return tex(q);
}"##,
    },
    Template {
        id: "vignette",
        label: "Vignette",
        group: "Lens & camera",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Darkens (or tints) the edges of the frame.",
        params: &[
            fp("amount", "Amount", 0.0, 1.0, 0.6),
            fp("size", "Size", 0.0, 1.2, 0.55),
            fp("soft", "Softness", 0.01, 1.0, 0.5),
            fp("round", "Roundness", 0.0, 1.0, 1.0),
            cp("tint", "Colour", [0.0, 0.0, 0.0]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; vec2 q = (uv - vec2(0.5)) * 2.0; q.x = q.x * mix(1.0, asp, p_round);
  float d = length(q) * 0.7071;
  float v = smoothstep(p_size, p_size + max(p_soft, 0.001), d) * p_amount;
  return c * (1.0 - v) + vec4(c_tint * v, v);
}"##,
    },
    Template {
        id: "chroma",
        label: "Chromatic aberration",
        group: "Lens & camera",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Splits the colour channels apart towards the edges, like a cheap lens.",
        params: &[fp("amount", "Amount", 0.0, 0.05, 0.008), ch("mode", "Direction", &["Radial", "Horizontal"], 0.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 o = (uv - vec2(0.5)) * p_amount * 2.0;
  if (p_mode > 0.5) { o = vec2(p_amount, 0.0); }
  vec4 a = tex(uv + o); vec4 b = tex(uv); vec4 e = tex(uv - o);
  return vec4(a.r, b.g, e.b, max(a.a, max(b.a, e.a)));
}"##,
    },
    Template {
        id: "dof",
        label: "Depth-of-field blur",
        group: "Lens & camera",
        uses_light: true,
        light: [0.5, 0.5],
        desc: "Blurs everything away from a focus band (tilt-shift) or a focus circle around the light point.",
        params: &[
            ch("mode", "Focus", &["Horizontal band", "Circle at light point"], 0.0),
            fp("focus", "Focus line (y)", 0.0, 1.0, 0.55),
            fp("range", "In-focus range", 0.0, 0.8, 0.12),
            fp("fall", "Falloff", 0.01, 1.0, 0.3),
            fp("blur", "Max blur (screen height)", 0.0, 0.08, 0.02),
        ],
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
}"##,
    },
    Template {
        id: "motion_blur",
        label: "Motion blur",
        group: "Lens & camera",
        uses_light: true,
        light: [0.5, 0.5],
        desc: "Directional smear, zoom blur towards the light point, or a spin blur around it.",
        params: &[
            ch("mode", "Type", &["Directional", "Zoom", "Spin"], 0.0),
            fp("length", "Length", 0.0, 0.2, 0.025),
            fp("angle", "Angle (deg)", -180.0, 180.0, 0.0),
        ],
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
}"##,
    },
    Template {
        id: "pixelate",
        label: "Pixelate",
        group: "Lens & camera",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Chunky mosaic pixels.",
        params: &[fp("size", "Pixel size (px)", 1.0, 96.0, 6.0)],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 cell = vec2(max(p_size, 1.0)) / RES;
  vec2 q = (floor(uv / cell) + vec2(0.5)) * cell;
  return tex(q);
}"##,
    },
    Template {
        id: "grain",
        label: "Film grain",
        group: "Retro & glitch",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Animated film grain, stronger in the shadows. Flicker rate = how many NEW grain patterns appear per second (works at any rate and any playhead time); Frame blend smooths between them.",
        params: &[
            fp("amount", "Amount", 0.0, 0.6, 0.12),
            fp("size", "Grain size (px)", 0.5, 8.0, 1.5),
            fp("speed", "Flicker rate (new patterns/s)", 1.0, 60.0, 24.0),
            fp("soft", "Frame blend (0 = hard flicker)", 0.0, 1.0, 0.0),
            fp("lumaw", "Shadows only", 0.0, 1.0, 0.5),
            tg("colored", "Coloured grain", 0.0),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float ph = framei(p_speed); float nf = max(floor(LOOP * p_speed + 0.5), 1.0);
  float ph2 = ph + 1.0; if (LOOP > 0.0) { ph2 = fmodf(ph2, nf); }
  vec2 cell = floor(uv * RES / max(p_size, 0.5));
  float k = p_soft * fract(TIME * p_speed);
  float n = mix(hash31(vec3(cell, ph)), hash31(vec3(cell, ph2)), k) - 0.5;
  vec3 nn = vec3(n);
  if (p_colored > 0.5) {
    nn = vec3(n, mix(hash31(vec3(cell + vec2(5.0, 9.0), ph + 1000000.0)), hash31(vec3(cell + vec2(5.0, 9.0), ph2 + 1000000.0)), k) - 0.5, mix(hash31(vec3(cell + vec2(13.0, 2.0), ph + 2000000.0)), hash31(vec3(cell + vec2(13.0, 2.0), ph2 + 2000000.0)), k) - 0.5);
  }
  float w = 1.0 - p_lumaw * luma(unprem(c));
  return vec4(max(c.rgb + nn * p_amount * w * c.a, vec3(0.0)), c.a);
}"##,
    },
    Template {
        id: "crt",
        label: "Scanlines / CRT",
        group: "Retro & glitch",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Curved CRT tube with scanlines, RGB phosphor mask, a little flicker and optional rolling scanlines.",
        params: &[
            fp("curve", "Curvature", 0.0, 0.4, 0.12),
            fp("scan", "Scanline depth", 0.0, 1.0, 0.35),
            fp("lines", "Scanlines (per screen)", 60.0, 1080.0, 240.0),
            fp("mask", "Phosphor mask", 0.0, 1.0, 0.25),
            fp("flicker", "Flicker", 0.0, 0.2, 0.03),
            fp("flick_rate", "Flicker rate (Hz)", 0.0, 120.0, 60.0),
            fp("roll", "Scanline roll (lines/s)", -30.0, 30.0, 0.0),
            fp("bright", "Brightness", 0.5, 2.0, 1.15),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 q = uv * 2.0 - vec2(1.0);
  vec2 w = q * (vec2(1.0) + vec2(q.y * q.y, q.x * q.x) * p_curve);
  vec2 u2 = w * 0.5 + vec2(0.5);
  vec4 t = tex(u2);
  float inside = 1.0;
  if (u2.x < 0.0 || u2.x > 1.0 || u2.y < 0.0 || u2.y > 1.0) { inside = 0.0; }
  float sl = 0.5 + 0.5 * sinr((u2.y * p_lines - TIME * p_roll) * TAU);
  float scan = 1.0 - p_scan * (1.0 - sl);
  float tri = fmodf(floor(uv.x * RES.x), 3.0);
  vec3 mk = vec3(1.0 - p_mask);
  if (tri < 1.0) { mk.r = 1.0; } else { if (tri < 2.0) { mk.g = 1.0; } else { mk.b = 1.0; } }
  float fl = 1.0 + p_flicker * sinr(TIME * p_flick_rate * TAU);
  vec4 r = vec4(t.rgb * scan * mk * fl * p_bright, t.a);
  return r * inside + vec4(0.0, 0.0, 0.0, 1.0) * (1.0 - inside);
}"##,
    },
    Template {
        id: "glitch",
        label: "Glitch / RGB split",
        group: "Retro & glitch",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Random horizontal slices jump sideways and the colour channels tear apart. Changes per second = new glitch pattern rate; Bursts make it come in short fits with quiet gaps.",
        params: &[
            fp("amount", "Amount", 0.0, 1.0, 0.45),
            fp("blocks", "Slices", 4.0, 60.0, 16.0),
            fp("speed", "Changes per second", 1.0, 30.0, 8.0),
            fp("split", "RGB split", 0.0, 0.05, 0.008),
            fp("burst", "Quiet gaps (0 = constant)", 0.0, 0.95, 0.0),
            fp("split_sway", "RGB split sway", 0.0, 1.0, 0.0),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float t = framei(p_speed); float row = floor(uv.y * p_blocks);
  float bf = framei(2.0); float gate = step(p_burst, hash31(vec3(bf, 3.0, 11.0)));
  float h = hash31(vec3(row, t * 4.0, 1.0));
  float on = step(1.0 - p_amount * 0.5, h) * gate;
  float shift = (hash31(vec3(row + 7.0, t * 4.0, 2.0)) - 0.5) * 0.4 * on * p_amount;
  vec2 q = vec2(uv.x + shift, uv.y);
  float sp = p_split * (0.3 + on * 2.0) * (1.0 + p_split_sway * sinr(TIME * 3.0));
  vec4 a = tex(q + vec2(sp, 0.0)); vec4 b = tex(q); vec4 e = tex(q - vec2(sp, 0.0));
  vec4 r = vec4(a.r, b.g, e.b, max(a.a, max(b.a, e.a)));
  float n = hash31(vec3(floor(uv.x * RES.x * 0.25), row, t * 4.0 + 3.0)) * on;
  return r + vec4(vec3(n * 0.25 * p_amount), n * 0.25 * p_amount * 0.5);
}"##,
    },
    Template {
        id: "vhs",
        label: "VHS tape",
        group: "Retro & glitch",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Tape wobble, rolling tracking error, colour bleed, noise and scanlines. Roll speed sets how fast the tracking band travels.",
        params: &[
            fp("wobble", "Wobble", 0.0, 0.02, 0.004),
            fp("track", "Tracking error", 0.0, 1.0, 0.5),
            fp("roll", "Tracking roll speed", 0.0, 1.0, 0.12),
            fp("chroma", "Colour bleed", 0.0, 0.02, 0.005),
            fp("noise", "Tape noise", 0.0, 1.0, 0.35),
            fp("scan", "Scanlines", 0.0, 1.0, 0.25),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float t = TIME; float f20 = framei(20.0); float f15 = framei(15.0); float f30 = framei(30.0);
  float wob = sinr(uv.y * 40.0 + t * 3.0) * p_wobble * 0.5 + (hash31(vec3(floor(uv.y * 240.0), f20, 1.0)) - 0.5) * p_wobble;
  float band = fract(uv.y * 0.6 - t * p_roll);
  float tr = smoothstep(0.9, 1.0, band) * p_track;
  float dx = wob + tr * (hash31(vec3(floor(uv.y * 120.0), f15, 2.0)) - 0.3) * 0.08;
  vec2 q = vec2(uv.x + dx, uv.y);
  vec4 a = tex(q + vec2(p_chroma, 0.0)); vec4 b = tex(q); vec4 e = tex(q - vec2(p_chroma, 0.0));
  vec4 s = tex(q - vec2(0.004, 0.0)) * 0.5 + tex(q - vec2(0.009, 0.0)) * 0.25;
  vec4 r = vec4(a.r, b.g, e.b, max(a.a, max(b.a, e.a)));
  r = mix(r, r * 0.65 + s * 0.45, 0.5);
  float n = hash31(vec3(floor(uv.x * RES.x * 0.5), floor(uv.y * RES.y * 0.5), f30)) - 0.5;
  float sl = 1.0 - p_scan * 0.5 * (0.5 + 0.5 * sin(uv.y * RES.y * PI));
  float nz = n * p_noise * 0.3 * r.a + tr * hash31(vec3(floor(uv.x * RES.x * 0.3), f30, 5.0)) * 0.4 * r.a;
  return vec4(max(r.rgb * sl + vec3(nz), vec3(0.0)), r.a);
}"##,
    },
    Template {
        id: "posterize",
        label: "Posterise",
        group: "Retro & glitch",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Reduces the number of colour levels, with optional ordered dithering.",
        params: &[
            fp("levels", "Levels", 2.0, 32.0, 5.0),
            fp("dither", "Dither", 0.0, 1.0, 0.4),
            ch("mode", "Apply to", &["Each channel", "Brightness only"], 0.0),
        ],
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
}"##,
    },
    Template {
        id: "grade",
        label: "Colour grade / tone map",
        group: "Colour",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Exposure, contrast, saturation, white balance, split toning and a choice of tone-mapping curves.",
        params: &[
            fp("exposure", "Exposure (EV)", -3.0, 3.0, 0.0),
            fp("contrast", "Contrast", 0.0, 2.0, 1.1),
            fp("sat", "Saturation", 0.0, 2.0, 1.1),
            fp("temp", "Temperature", -1.0, 1.0, 0.0),
            fp("tint", "Tint", -1.0, 1.0, 0.0),
            fp("gamma", "Gamma", 0.4, 2.5, 1.0),
            ch("tone", "Tone map", &["None", "Reinhard", "ACES", "Filmic"], 0.0),
            fp("split", "Split toning", 0.0, 1.0, 0.0),
            cp("shadow", "Shadow tint", [0.55, 0.7, 1.0]),
            cp("high", "Highlight tint", [1.0, 0.8, 0.55]),
        ],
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
}"##,
    },
    Template {
        id: "tint_emit",
        label: "Tint / emission pulse",
        group: "Colour",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Multiplies the picture by a colour or adds a pulsing emissive glow (2D take on a shader's emission).",
        params: &[
            ch("mode", "Mode", &["Multiply", "Add (emission)"], 1.0),
            fp("energy", "Energy", 0.0, 8.0, 1.0),
            fp("pulse", "Pulse", 0.0, 1.0, 0.0),
            fp("speed", "Pulse speed (rad/s)", 0.0, 20.0, 3.0),
            cp("tint", "Colour", [1.0, 0.42, 0.1]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float pu = 1.0 - p_pulse + p_pulse * (0.5 + 0.5 * sinr(TIME * p_speed));
  if (p_mode > 0.5) { return vec4(c.rgb + c_tint * p_energy * pu * c.a, c.a); }
  return vec4(c.rgb * c_tint * p_energy * pu, c.a);
}"##,
    },
    Template {
        id: "manga",
        label: "Manga / screentone ink",
        group: "Stylise",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Turns everything below into a black-and-white manga panel: inked outlines from the picture's edges, screentone dots for the mid tones, hatching or solid ink for the shadows and a paper grain. Put it on an effect layer above the background layers (characters above it stay in colour).",
        params: &[
            fp("lines", "Ink lines", 0.0, 1.0, 1.0),
            fp("edge", "Line sensitivity (lower = more lines)", 0.02, 0.8, 0.18),
            fp("line", "Line width (px)", 0.5, 4.0, 1.2),
            fp("dot", "Screentone size (px)", 2.0, 24.0, 6.0),
            fp("angle", "Screentone angle", 0.0, 90.0, 45.0),
            fp("white", "Paper above (lightness)", 0.0, 0.8, 0.22),
            fp("black", "Solid shadow below", 0.3, 1.0, 0.78),
            ch("shadow", "Shadows", &["Solid ink", "Hatching", "Cross-hatching"], 1.0),
            fp("hatch_w", "Hatch spacing (px)", 2.0, 16.0, 4.0),
            fp("contrast", "Contrast", 0.3, 3.0, 1.3),
            fp("bright", "Brightness", -0.5, 0.5, 0.05),
            fp("color", "Keep colour", 0.0, 1.0, 0.0),
            fp("grain", "Paper grain", 0.0, 0.3, 0.05),
            cp("paper", "Paper", [0.97, 0.95, 0.9]),
            cp("ink", "Ink", [0.06, 0.06, 0.08]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  vec2 px = vec2(p_line, p_line) / RES;
  vec3 base = unprem(c);
  float l = sat((luma(base) - 0.5) * p_contrast + 0.5 + p_bright);
  float a00 = luma(unprem(tex(uv + vec2(-px.x, -px.y)))); float a10 = luma(unprem(tex(uv + vec2(0.0, -px.y)))); float a20 = luma(unprem(tex(uv + vec2(px.x, -px.y))));
  float a01 = luma(unprem(tex(uv + vec2(-px.x, 0.0)))); float a21 = luma(unprem(tex(uv + vec2(px.x, 0.0))));
  float a02 = luma(unprem(tex(uv + vec2(-px.x, px.y)))); float a12 = luma(unprem(tex(uv + vec2(0.0, px.y)))); float a22 = luma(unprem(tex(uv + vec2(px.x, px.y))));
  float gx = (a20 + 2.0 * a21 + a22) - (a00 + 2.0 * a01 + a02);
  float gy = (a02 + 2.0 * a12 + a22) - (a00 + 2.0 * a10 + a20);
  float ea = abs(tex(uv + vec2(px.x, 0.0)).a - tex(uv - vec2(px.x, 0.0)).a) + abs(tex(uv + vec2(0.0, px.y)).a - tex(uv - vec2(0.0, px.y)).a);
  float e = length(vec2(gx, gy)) * 0.5 + ea;
  float ink = smoothstep(p_edge, p_edge + 0.12, e) * p_lines;
  float tone = 1.0 - l;
  vec2 tp = rot2(uv * RES, p_angle * 0.0174533) / max(p_dot, 1.0);
  vec2 cell = fract(tp) - vec2(0.5);
  float rad = sqrt(sat(tone)) * 0.72;
  float aa = 1.5 / max(p_dot, 1.0);
  float dots = 1.0 - smoothstep(rad - aa, rad + aa, length(cell));
  float mid = smoothstep(p_white - 0.03, p_white + 0.03, tone);
  float dark = smoothstep(1.0 - p_black - 0.03, 1.0 - p_black + 0.03, tone);
  vec2 hp = uv * RES / max(p_hatch_w, 1.0);
  float h1 = 1.0 - smoothstep(0.12, 0.26, abs(fract((hp.x + hp.y) * 0.5) - 0.5));
  float h2 = 1.0 - smoothstep(0.12, 0.26, abs(fract((hp.x - hp.y) * 0.5) - 0.5));
  float sh = 1.0;
  if (p_shadow > 0.5) { sh = max(h1, dots); }
  if (p_shadow > 1.5) { sh = max(max(h1, h2), dots); }
  float amt = max(mid * dots, dark * sh);
  amt = sat(max(amt, ink));
  vec3 col = mix(c_paper, c_ink, amt);
  vec3 hue = sat3(base / max(luma(base), 0.05) * 0.85);
  col = mix(col, col * hue, p_color);
  float g = (hash21(uv * RES) - 0.5) * p_grain + (vnoise(uv * RES * 0.05) - 0.5) * p_grain * 0.6;
  col = sat3(col + vec3(g));
  return vec4(col * c.a, c.a);
}"##,
    },
    Template {
        id: "outline",
        label: "Outline / edge glow",
        group: "Layer",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "Draws a coloured outline around the opaque shapes. Best on an effect layer, or on a layer with transparent margins.",
        params: &[
            fp("width", "Width (screen height)", 0.0005, 0.03, 0.004),
            fp("opacity", "Opacity", 0.0, 1.0, 1.0),
            cp("tint", "Colour", [1.0, 0.45, 0.15]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float mx = 0.0;
  for (int i = 0; i < 16; i++) {
    float a = float(i) * 0.392699; vec2 o = vec2(cos(a) / asp, sin(a)) * p_width;
    mx = max(mx, tex(uv + o).a); mx = max(mx, tex(uv + o * 0.5).a);
  }
  float edge = sat(mx - c.a) * p_opacity;
  return over(c, vec4(c_tint * edge, edge));
}"##,
    },
    Template {
        id: "drop_shadow",
        label: "Drop shadow",
        group: "Layer",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "A soft shadow offset behind the shapes. Best on an effect layer, or on a layer with transparent margins.",
        params: &[
            fp("ox", "Offset X (screen height)", -0.1, 0.1, 0.012),
            fp("oy", "Offset Y", -0.1, 0.1, 0.02),
            fp("blur", "Blur", 0.0, 0.08, 0.012),
            fp("spread", "Spread", 0.0, 2.0, 0.3),
            fp("opacity", "Opacity", 0.0, 1.0, 0.6),
            cp("tint", "Colour", [0.0, 0.0, 0.0]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float acc = 0.0;
  for (int i = 0; i < 24; i++) {
    float fi = float(i); float a = fi * 2.39996; float rr = sqrt((fi + 0.5) / 24.0) * p_blur;
    acc += tex(uv - vec2(p_ox / asp, p_oy) + vec2(cos(a) / asp, sin(a)) * rr).a;
  }
  float sh = sat(acc / 24.0 * (1.0 + p_spread)) * p_opacity;
  return over(c, vec4(c_tint * sh, sh));
}"##,
    },
    Template {
        id: "outer_glow",
        label: "Outer glow",
        group: "Layer",
        uses_light: false,
        light: [0.5, 0.5],
        desc: "A soft coloured halo around the shapes. Best on an effect layer, or on a layer with transparent margins. Pulse makes it breathe.",
        params: &[
            fp("radius", "Radius (screen height)", 0.002, 0.12, 0.025),
            fp("intensity", "Intensity", 0.0, 4.0, 1.5),
            fp("pulse", "Pulse", 0.0, 0.9, 0.0),
            fp("pulse_speed", "Pulse speed (cycles/s)", 0.0, 4.0, 0.5),
            cp("tint", "Colour", [0.4, 0.8, 1.0]),
        ],
        code: r##"
vec4 effect(vec2 uv, vec4 c) {
  float asp = RES.x / RES.y; float acc = 0.0;
  float pul = 1.0 + p_pulse * sinr(TIME * p_pulse_speed * TAU);
  for (int i = 0; i < 32; i++) {
    float fi = float(i); float a = fi * 2.39996; float q = (fi + 0.5) / 32.0;
    acc += tex(uv + vec2(cos(a) / asp, sin(a)) * sqrt(q) * p_radius * pul).a * (1.0 - q * 0.5);
  }
  float g = sat(acc / 24.0 * p_intensity * pul);
  return over(c, vec4(c_tint * g, g));
}"##,
    },
];
