// A booklet of printed pages on a table, lit by one soft lamp. Pages facing the lamp flat keep their true colours.
struct U {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    // Towards the lamp.
    lamp: vec4<f32>,
    // The table's colour, linear.
    table: vec4<f32>,
    // The booklet on the table: the middle across, half the width, half the height, and how glossy the paper is.
    booklet: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

struct V {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) kind: f32,
    @location(4) light: f32,
};

fn encode(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055, x * 12.92, x <= vec3<f32>(0.0031308));
}

@vertex
fn vs(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) kind: f32, @location(4) light: f32) -> V {
    var o: V;
    o.clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.world = pos;
    o.normal = normal;
    o.uv = uv;
    o.kind = kind;
    o.light = light;
    return o;
}

@fragment
fn fs(v: V) -> @location(0) vec4<f32> {
    let printed = textureSample(picture, picture_sampler, v.uv).rgb;
    let n = normalize(v.normal);
    let to_lamp = u.lamp.xyz;
    let to_eye = normalize(u.eye.xyz - v.world);
    if (v.kind > 0.5) {
        // Leaves show as thin lines; seen from far they melt into one tone.
        let line = 0.5 + 0.5 * cos(v.uv.y * 6.2831853);
        let fine = clamp(1.0 - fwidth(v.uv.y) * 1.5, 0.0, 1.0);
        let lit = 0.45 + 0.45 * max(dot(n, to_lamp), 0.0);
        return vec4<f32>(encode(vec3<f32>(0.86, 0.82, 0.76) * lit * (1.0 - 0.35 * line * fine)), 1.0);
    }
    // 1 where the page lies flat, so its colours are the picture's own.
    let facing = max(dot(n, to_lamp), 0.0) / to_lamp.y;
    let lit = min(0.36 + 0.64 * facing, 1.06) * v.light;
    let half_way = normalize(to_lamp + to_eye);
    let gloss = u.booklet.w;
    let shine = gloss * (0.16 * pow(max(dot(n, half_way), 0.0), 90.0) + 0.05 * pow(1.0 - max(dot(n, to_eye), 0.0), 4.0));
    return vec4<f32>(encode(printed * lit + vec3<f32>(shine * v.light)), 1.0);
}

struct T {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
};

@vertex
fn vs_table(@builtin(vertex_index) i: u32) -> T {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let at = corner * 40.0;
    var o: T;
    o.clip = u.view_proj * vec4<f32>(at.x, 0.0, at.y, 1.0);
    o.at = at;
    return o;
}

@fragment
fn fs_table(t: T) -> @location(0) vec4<f32> {
    // The shadow falls away from the lamp and gets soft with the distance from the booklet.
    let away = t.at - vec2<f32>(u.booklet.x, 0.0) + u.lamp.xz * 0.12;
    let out_by = abs(away) - vec2<f32>(u.booklet.y, u.booklet.z);
    let d = length(max(out_by, vec2<f32>(0.0))) + min(max(out_by.x, out_by.y), 0.0);
    let shadow = 0.62 * exp(-max(d, 0.0) * 7.0) + 0.16 * exp(-max(d, 0.0) * 1.6);
    return vec4<f32>(encode(u.table.rgb * (1.0 - min(shadow, 0.8))), 1.0);
}
