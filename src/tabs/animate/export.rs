//! Turn the scene's clips into neutral glTF animation channels (sampled times + values). `build/glb.rs` packs them into the GLB.
//!
//! glTF only interpolates linearly (or STEP per sampler), but our keys carry per-segment easing, so eased / stepped segments are
//! baked: extra samples are inserted every frame (eased) or a hold sample just before the next key (step). The result plays back identically in Godot.
use super::clip::*;
use crate::tabs::build::model::*;

pub struct ChanOut { pub obj: ObjId, pub path: &'static str, pub times: Vec<f32>, pub values: Vec<f32>, /// values per time (3 / 4 / number of shape keys)
    pub stride: usize }
pub struct ClipOut { pub name: String, pub channels: Vec<ChanOut> }

/// Sample times for one channel: its key times, in-between frames for eased segments, hold samples for step segments, and the clip's 0 / length ends.
pub fn sample_times(keys: &[Key], fps: f32, length: f32) -> Vec<f32> {
    let mut t: Vec<f32> = vec![]; if keys.is_empty() { return t; }
    let dt = 1.0 / fps.max(1.0);
    if keys[0].t > 1e-4 { t.push(0.0); }
    for (i, k) in keys.iter().enumerate() {
        t.push(k.t);
        if let Some(n) = keys.get(i + 1) {
            match k.e { Ease::Linear => {}, Ease::Step => { if n.t - k.t > 2e-3 { t.push(n.t - 1e-3); } },
                _ => { let mut x = k.t + dt; while x < n.t - 1e-4 { t.push(x); x += dt; } } }
        }
    }
    if keys.last().unwrap().t < length - 1e-4 { t.push(length); }
    t.dedup_by(|a, b| (*a - *b).abs() < 1e-5); t
}

fn merged_times(chs: &[&[Key]], fps: f32, length: f32) -> Vec<f32> {
    let mut t: Vec<f32> = chs.iter().flat_map(|k| sample_times(k, fps, length)).collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap()); t.dedup_by(|a, b| (*a - *b).abs() < 1e-5); t
}

/// `morph_names(obj)` lists the shape keys actually exported for the object (in glTF target order) with their static weights; objects without any are skipped.
pub fn clips_out(scene: &BuildScene, morph_names: &dyn Fn(&Object) -> Vec<(String, f32)>) -> Vec<ClipOut> {
    let mut out = vec![];
    for a in &scene.anims {
        let mut channels = vec![];
        for (&id, tr) in &a.tracks {
            let Some(o) = scene.obj(id) else { continue };
            for (path, keys, rot) in [("translation", &tr.pos, false), ("rotation", &tr.rot, true), ("scale", &tr.scl, false)] {
                if keys.is_empty() { continue; }
                let times = sample_times(keys, a.fps, a.length); let mut values = Vec::with_capacity(times.len() * if rot { 4 } else { 3 }); let mut prev: Option<Quat4> = None;
                for &t in &times { let v = sample_keys(keys, t, rot).unwrap();
                    if rot { let mut q = quat_of(v); if let Some(p) = prev { if p.dot(q) < 0.0 { q = -q; } } prev = Some(q); values.extend_from_slice(&[q.x, q.y, q.z, q.w]); } else { values.extend_from_slice(&v); } }
                channels.push(ChanOut { obj: id, path, times, values, stride: if rot { 4 } else { 3 } });
            }
            if !tr.morph.is_empty() {
                let names = morph_names(o); if names.is_empty() { continue; }
                let animated: Vec<(usize, &Vec<Key>)> = names.iter().enumerate().filter_map(|(i, (n, _))| tr.morph.get(n).filter(|k| !k.is_empty()).map(|k| (i, k))).collect(); if animated.is_empty() { continue; }
                let slices: Vec<&[Key]> = animated.iter().map(|(_, k)| k.as_slice()).collect(); let times = merged_times(&slices, a.fps, a.length);
                let mut values = Vec::with_capacity(times.len() * names.len());
                for &t in &times { for (i, (_, w0)) in names.iter().enumerate() { values.push(animated.iter().find(|(j, _)| *j == i).and_then(|(_, k)| sample_keys(k, t, false)).map(|v| v[0]).unwrap_or(*w0)); } }
                channels.push(ChanOut { obj: id, path: "weights", times, values, stride: names.len() });
            }
        }
        if !channels.is_empty() { out.push(ClipOut { name: a.export_name(), channels }); }
    }
    // unique names
    let mut seen = std::collections::HashSet::new();
    for c in out.iter_mut() { let base = c.name.clone(); let mut n = base.clone(); let mut i = 1; while !seen.insert(n.clone()) { i += 1; n = format!("{base}_{i}"); } c.name = n; }
    out
}
type Quat4 = glam::Quat;

#[cfg(test)]
mod tests {
    use super::*;
    fn key(t: f32, x: f32, e: Ease) -> Key { Key { t, v: [x, 0.0, 0.0], e } }
    #[test] fn bakes_eased_and_step_segments() {
        let ks = vec![key(0.0, 0.0, Ease::Smooth), key(0.5, 1.0, Ease::Step), key(1.0, 2.0, Ease::Linear)];
        let t = sample_times(&ks, 10.0, 1.0); assert!(t.len() >= 8, "{t:?}"); assert!(t.iter().any(|x| (*x - 0.999).abs() < 1e-3)); assert_eq!(*t.last().unwrap(), 1.0);
        let ks2 = vec![key(0.5, 0.0, Ease::Linear)]; let t2 = sample_times(&ks2, 10.0, 2.0); assert_eq!(t2, vec![0.0, 0.5, 2.0]);
    }
    #[test] fn clip_channels_and_loop_name() {
        let mut s = BuildScene::default(); let id = s.add_object("Arm", ObjKind::Bone); let mut a = Anim::new(1, "Wave"); a.length = 1.0;
        let tr = a.tracks.entry(id).or_default(); set_key(&mut tr.rot, 0.0, [0.0; 3], None); set_key(&mut tr.rot, 1.0, [0.0, 0.0, 1.0], None); set_key(&mut tr.pos, 0.5, [0.0, 1.0, 0.0], None);
        s.anims.push(a); let c = clips_out(&s, &|_| vec![]); assert_eq!(c.len(), 1); assert_eq!(c[0].name, "Wave-loop");
        let rot = c[0].channels.iter().find(|c| c.path == "rotation").unwrap(); assert_eq!(rot.stride, 4); assert_eq!(rot.values.len(), rot.times.len() * 4);
        let pos = c[0].channels.iter().find(|c| c.path == "translation").unwrap(); assert_eq!(pos.times, vec![0.0, 0.5, 1.0]);
    }
}
