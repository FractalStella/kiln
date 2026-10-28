// Object-mode box select by real geometry: every fragment of every object inside the scissor rectangle marks its object in a flag buffer.
// A depth pre-pass makes the second pass see visible fragments only; x-ray skips it and marks everything touched.
@group(1) @binding(0) var<storage, read_write> flags: array<u32>;
struct VIn { @location(0) pos: vec3<f32>, @builtin(instance_index) ii: u32 };
struct VO { @builtin(position) p: vec4<f32>, @location(0) @interpolate(flat) id: u32 };
@vertex fn vs(v: VIn) -> VO { var o: VO; o.p = g.view_proj * (insts[v.ii].model * vec4<f32>(v.pos, 1.0)); o.id = v.ii; return o; }
@fragment fn fs_pre(i: VO) -> @location(0) u32 { return 0u; }
@fragment fn fs_flag(i: VO) -> @location(0) u32 { flags[i.id] = 1u; return 0u; }
