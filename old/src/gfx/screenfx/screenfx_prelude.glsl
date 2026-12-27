
float sat(float v) { return clamp(v, 0.0, 1.0); }
vec3 sat3(vec3 v) { return clamp(v, vec3(0.0), vec3(1.0)); }
uint pcg(uint v) { uint s = v * 747796405u + 2891336453u; uint w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
uint hash_u(int x, int y, int z) { return pcg(uint(x) + pcg(uint(y) + pcg(uint(z) + 1013904223u))); }
float u2f(uint h) { return float(h >> 8u) * (1.0 / 16777216.0); }
float hash31(vec3 p) { return u2f(hash_u(int(floor(p.x)), int(floor(p.y)), int(floor(p.z)))); }
float hash21(vec2 p) { return u2f(hash_u(int(floor(p.x)), int(floor(p.y)), 0)); }
float hash11(float n) { return u2f(hash_u(int(floor(n)), 0, 7)); }
vec2 hash22(vec2 p) { uint h = hash_u(int(floor(p.x)), int(floor(p.y)), 1); return vec2(u2f(h), u2f(pcg(h ^ 2654435769u))); }
float sinr(float x) { return sin(TAU * fract(x * 0.15915494)); }
float cosr(float x) { return cos(TAU * fract(x * 0.15915494)); }
vec4 gridp(vec2 p, vec2 t) { vec2 ti = floor(t); vec2 tf = t - ti; vec2 q = p - tf; vec2 c = floor(q); return vec4(c - ti, q - c); }
float fitk(float rmax) { return min(1.0, 1.0 / max(rmax, 0.0001)); }
float framei(float rate) { float f = floor(TIME * rate); if (LOOP > 0.0) { f = fmodf(f, max(floor(LOOP * rate + 0.5), 1.0)); } return f; }
float reach(float rcells) { if (rcells > 0.45) { return 2.0; } return 1.0; }
float vnoise(vec2 p) {
  vec2 i = floor(p); vec2 f = fract(p); vec2 u = f * f * (vec2(3.0) - 2.0 * f);
  float a = hash21(i); float b = hash21(i + vec2(1.0, 0.0)); float cc = hash21(i + vec2(0.0, 1.0)); float d = hash21(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(cc, d, u.x), u.y);
}
float fbm(vec2 p) {
  float s = 0.0; float a = 0.5; vec2 q = p;
  for (int i = 0; i < 5; i++) { s += a * vnoise(q); q = q * 2.03 + vec2(11.7, 3.1); a *= 0.5; }
  return s;
}
float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
vec3 unprem(vec4 c) { if (c.a > 0.0001) { return c.rgb / c.a; } return vec3(0.0); }
vec4 glow(vec4 c, vec3 l) { float a = max(l.r, max(l.g, l.b)); return vec4(c.rgb + l, c.a + (1.0 - c.a) * sat(a)); }
vec4 over(vec4 top, vec4 bottom) { return top + bottom * (1.0 - top.a); }
vec2 rot2(vec2 p, float a) { float s = sin(a); float k = cos(a); return vec2(p.x * k - p.y * s, p.x * s + p.y * k); }
float blend1(float b, float s, int mode) {
  float r = s;
  if (mode == 1) { r = b + s; }
  if (mode == 2) { r = b + s - b * s; }
  if (mode == 3) { r = b * s; }
  if (mode == 4) { if (b < 0.5) { r = 2.0 * b * s; } else { r = 1.0 - 2.0 * (1.0 - b) * (1.0 - s); } }
  if (mode == 5) { r = (1.0 - 2.0 * s) * b * b + 2.0 * s * b; }
  if (mode == 6) { r = max(b, s); }
  if (mode == 7) { r = min(b, s); }
  if (mode == 8) { r = abs(b - s); }
  return clamp(r, 0.0, 1.0);
}
vec4 combine(vec4 c, vec4 r) {
  float m = 1.0;
  if (MASKMODE > 0.5 && MASKMODE < 1.5) { m = c.a; }
  if (MASKMODE > 1.5) { m = 1.0 - c.a; }
  float k = clamp(AMOUNT, 0.0, 1.0) * m;
  int mode = int(BLENDMODE + 0.5);
  vec4 res = r;
  if (mode > 0) {
    vec3 cb = unprem(c); vec3 cs = unprem(r);
    vec3 bl = vec3(blend1(cb.r, cs.r, mode), blend1(cb.g, cs.g, mode), blend1(cb.b, cs.b, mode));
    float ar = r.a; float ab = c.a;
    vec3 col = (1.0 - ar) * c.rgb + ar * ((1.0 - ab) * cs + ab * bl);
    res = vec4(col, ar + ab * (1.0 - ar));
  }
  return mix(c, res, k);
}
