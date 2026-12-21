use super::clip::*;
use crate::gfx::scene3d::model::*;

pub struct ChanOut {
    pub obj: ObjId,
    pub path: &'static str,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
    pub stride: usize,
}
pub struct ClipOut {
    pub name: String,
    pub channels: Vec<ChanOut>,
}

pub fn sample_times(keys: &[Key], fps: f32, length: f32) -> Vec<f32> {
    let mut t: Vec<f32> = vec![];
    if keys.is_empty() {
        return t;
    }
    let dt = 1.0 / fps.max(1.0);
    if keys[0].t > 1e-4 {
        t.push(0.0);
    }
    for (i, k) in keys.iter().enumerate() {
        t.push(k.t);
        if let Some(n) = keys.get(i + 1) {
            match k.e {
                Ease::Linear => {}
                Ease::Step => {
                    if n.t - k.t > 2e-3 {
                        t.push(n.t - 1e-3);
                    }
                }
                _ => {
                    let mut x = k.t + dt;
                    while x < n.t - 1e-4 {
                        t.push(x);
                        x += dt;
                    }
                }
            }
        }
    }
    if keys.last().unwrap().t < length - 1e-4 {
        t.push(length);
    }
    t.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    t
}

fn merged_times(chs: &[&[Key]], fps: f32, length: f32) -> Vec<f32> {
    let mut t: Vec<f32> = chs.iter().flat_map(|k| sample_times(k, fps, length)).collect();
    t.sort_by(|a, b| a.total_cmp(b));
    t.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    t
}

pub fn clips_out(scene: &BuildScene, morph_names: &dyn Fn(&Object) -> Vec<(String, f32)>) -> Vec<ClipOut> {
    let mut out = vec![];
    for a in &scene.anims {
        let mut channels = vec![];
        for (&id, tr) in &a.tracks {
            let Some(o) = scene.obj(id) else { continue };
            for (path, keys, rot) in [("translation", &tr.pos, false), ("rotation", &tr.rot, true), ("scale", &tr.scl, false)] {
                if keys.is_empty() {
                    continue;
                }
                let times = sample_times(keys, a.fps, a.length);
                let mut values = Vec::with_capacity(times.len() * if rot { 4 } else { 3 });
                let mut prev: Option<Quat4> = None;
                for &t in &times {
                    let v = sample_keys(keys, t, rot).unwrap();
                    if rot {
                        let mut q = quat_of(v);
                        if let Some(p) = prev {
                            if p.dot(q) < 0.0 {
                                q = -q;
                            }
                        }
                        prev = Some(q);
                        values.extend_from_slice(&[q.x, q.y, q.z, q.w]);
                    } else {
                        values.extend_from_slice(&v);
                    }
                }
                channels.push(ChanOut { obj: id, path, times, values, stride: if rot { 4 } else { 3 } });
            }
            if !tr.morph.is_empty() {
                let names = morph_names(o);
                if names.is_empty() {
                    continue;
                }
                let animated: Vec<(usize, &Vec<Key>)> =
                    names.iter().enumerate().filter_map(|(i, (n, _))| tr.morph.get(n).filter(|k| !k.is_empty()).map(|k| (i, k))).collect();
                if animated.is_empty() {
                    continue;
                }
                let slices: Vec<&[Key]> = animated.iter().map(|(_, k)| k.as_slice()).collect();
                let times = merged_times(&slices, a.fps, a.length);
                let mut values = Vec::with_capacity(times.len() * names.len());
                for &t in &times {
                    for (i, (_, w0)) in names.iter().enumerate() {
                        values.push(
                            animated.iter().find(|(j, _)| *j == i).and_then(|(_, k)| sample_keys(k, t, false)).map(|v| v[0]).unwrap_or(*w0),
                        );
                    }
                }
                channels.push(ChanOut { obj: id, path: "weights", times, values, stride: names.len() });
            }
        }
        if !channels.is_empty() {
            out.push(ClipOut { name: a.export_name(), channels });
        }
    }
    let mut seen = std::collections::HashSet::new();
    for c in out.iter_mut() {
        let base = c.name.clone();
        let mut n = base.clone();
        let mut i = 1;
        while !seen.insert(n.clone()) {
            i += 1;
            n = format!("{base}_{i}");
        }
        c.name = n;
    }
    out
}
type Quat4 = glam::Quat;

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/scene3d/animate/export/tests.rs"]
mod tests;
