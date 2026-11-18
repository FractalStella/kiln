//! Pure keyframe operations on an `Anim` (selection, move, delete, copy/paste, time scale, loop keys). No UI; unit tested.
use super::Target;
use crate::rig::{curve::reverse_ease, *};

/// Stable identity of a key: target, channel (None = deform keys) and its time in 1/10000 s.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct KSel { pub target: Target, pub ch: Option<Chan>, pub t: i64 }
impl std::hash::Hash for Target { fn hash<H: std::hash::Hasher>(&self, h: &mut H) { match self { Target::Node(i) => { 0u8.hash(h); i.hash(h) } Target::Bone(b) => { 1u8.hash(h); b.hash(h) } } } }
impl Eq for Target {}
impl std::hash::Hash for Chan { fn hash<H: std::hash::Hasher>(&self, h: &mut H) { (*self as u8).hash(h) } }
pub fn tq(t: f32) -> i64 { (t * 10000.0).round() as i64 }
pub fn track_of(a: &Anim, t: Target) -> Option<&Track> { match t { Target::Node(i) => a.nodes.get(&i), Target::Bone(b) => a.bones.get(&b) } }
pub fn track_mut(a: &mut Anim, t: Target) -> Option<&mut Track> { match t { Target::Node(i) => a.nodes.get_mut(&i), Target::Bone(b) => a.bones.get_mut(&b) } }
fn track_entry(a: &mut Anim, t: Target) -> &mut Track { match t { Target::Node(i) => a.nodes.entry(i).or_default(), Target::Bone(b) => a.bones.entry(b).or_default() } }
pub fn all_targets(a: &Anim) -> Vec<Target> { let mut b: Vec<u32> = a.bones.iter().filter(|(_, t)| !t.is_empty()).map(|(k, _)| *k).collect(); b.sort(); let mut n: Vec<usize> = a.nodes.iter().filter(|(_, t)| !t.is_empty()).map(|(k, _)| *k).collect(); n.sort(); b.into_iter().map(Target::Bone).chain(n.into_iter().map(Target::Node)).collect() }
const CH: [Option<Chan>; 7] = [Some(Chan::X), Some(Chan::Y), Some(Chan::Rot), Some(Chan::Sx), Some(Chan::Sy), Some(Chan::Alpha), None];

pub fn select_all(a: &Anim, targets: &[Target]) -> Vec<KSel> {
    let mut out = vec![];
    for &tg in targets { let Some(tr) = track_of(a, tg) else { continue }; for ch in CH { match ch { Some(c) => out.extend(tr.chan(c).iter().map(|k| KSel { target: tg, ch, t: tq(k.t) })), None => out.extend(tr.ffd.iter().map(|k| KSel { target: tg, ch: None, t: tq(k.t) })) } } }
    out
}
/// Keys grouped by time (the dope sheet's summary diamonds): one entry per distinct time, in order.
pub fn key_groups(v: Vec<KSel>, extra: &[i64]) -> Vec<(i64, Vec<KSel>)> { let mut m: std::collections::BTreeMap<i64, Vec<KSel>> = Default::default(); for k in v { m.entry(k.t).or_default().push(k); } for t in extra { m.entry(*t).or_default(); } m.into_iter().collect() }

// ---- "extra" key lists (visibility, switch, drive and effect params) that whole-frame selections from the All keys row carry along
#[derive(Clone, Debug, PartialEq)] pub enum XRef { Vis(usize), Sw(usize), Param(String) }
fn extra_lists(a: &mut Anim) -> Vec<(XRef, &mut Vec<Key>)> { let mut v = vec![]; for (i, t) in a.nodes.iter_mut() { let Track { vis, sw, .. } = t; v.push((XRef::Vis(*i), vis)); v.push((XRef::Sw(*i), sw)); } for (n, k) in a.params.iter_mut() { v.push((XRef::Param(n.clone()), k)); } v }
fn extra_lists_ref(a: &Anim) -> Vec<(XRef, &Vec<Key>)> { let mut v = vec![]; for (i, t) in &a.nodes { v.push((XRef::Vis(*i), &t.vis)); v.push((XRef::Sw(*i), &t.sw)); } for (n, k) in &a.params { v.push((XRef::Param(n.clone()), k)); } v }
fn extra_entry<'a>(a: &'a mut Anim, r: &XRef) -> &'a mut Vec<Key> { match r { XRef::Vis(i) => &mut a.nodes.entry(*i).or_default().vis, XRef::Sw(i) => &mut a.nodes.entry(*i).or_default().sw, XRef::Param(n) => a.params.entry(n.clone()).or_default() } }
/// times of every extra key
pub fn extra_times(a: &Anim) -> Vec<i64> { let mut v: Vec<i64> = extra_lists_ref(a).into_iter().flat_map(|(_, k)| k.iter().map(|k| tq(k.t))).collect(); v.sort(); v.dedup(); v }
pub fn shift_extras(a: &mut Anim, frames: &[i64], dq: i64) { if dq == 0 { return; } for (_, k) in extra_lists(a) { shift(k, frames, dq, |k| k.t, |k, t| k.t = t); } }
pub fn delete_extras(a: &mut Anim, frames: &[i64]) -> usize { let mut n = 0; for (_, k) in extra_lists(a) { let b = k.len(); k.retain(|k| !frames.contains(&tq(k.t))); n += b - k.len(); } n }
pub fn copy_extras(a: &Anim, frames: &[i64], t0: i64) -> Vec<(XRef, f32, Key)> { let mut out = vec![]; for (r, k) in extra_lists_ref(a) { for k in k { if frames.contains(&tq(k.t)) { out.push((r.clone(), (tq(k.t) - t0) as f32 / 10000.0, k.clone())); } } } out }
/// paste extra keys at `at`; returns the times they landed on
pub fn paste_extras(a: &mut Anim, clip: &[(XRef, f32, Key)], at: f32) -> Vec<i64> { let mut out = vec![];
    for (r, dt, k) in clip { let t = at + dt; let keys = extra_entry(a, r); keys.retain(|x| (x.t - t).abs() > 1e-4); let mut nk = k.clone(); nk.t = t; keys.push(nk); keys.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); out.push(tq(t)); }
    let mx = out.iter().copied().max().unwrap_or(0) as f32 / 10000.0; if mx > a.length { a.length = mx; } out.sort(); out.dedup(); out }
/// loop every extra key list (ping-pong, or the first key copied to `at`)
pub fn loop_extras(a: &mut Anim, pingpong: bool, at: f32) -> usize { let mut added = 0; let mut maxt = a.length;
    for (_, k) in extra_lists(a) { if pingpong { added += pingpong_keys(k); if let Some(l) = k.last() { maxt = maxt.max(l.t); } }
        else if let Some(f) = k.first().cloned() { if at > f.t + 1e-4 { let mut nk = f; nk.t = at; k.retain(|x| (x.t - at).abs() > 1e-4); k.push(nk); k.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); added += 1; maxt = maxt.max(at); } } }
    if maxt > a.length { a.length = maxt; } added }
#[cfg(test)] pub fn has_key(a: &Anim, s: &KSel) -> bool { track_of(a, s.target).is_some_and(|tr| match s.ch { Some(c) => tr.chan(c).iter().any(|k| tq(k.t) == s.t), None => tr.ffd.iter().any(|k| tq(k.t) == s.t) }) }
#[cfg(test)] pub fn count_keys(a: &Anim) -> usize { a.bones.values().chain(a.nodes.values()).map(|t| Chan::ALL.iter().map(|c| t.chan(*c).len()).sum::<usize>() + t.ffd.len()).sum() }

/// Move every selected key by `dt` seconds (clamped to the clip). Keys landing on an unselected key replace it. Updates `sel`; returns the shift actually applied.
pub fn move_keys(a: &mut Anim, sel: &mut Vec<KSel>, dt: f32) -> f32 {
    if sel.is_empty() { return 0.0; }
    let (mn, mx) = sel.iter().fold((i64::MAX, i64::MIN), |(lo, hi), s| (lo.min(s.t), hi.max(s.t)));
    let mut dq = tq(dt); dq = dq.max(-mn); dq = dq.min(tq(a.length) - mx).max(-mn); if dq == 0 { return 0.0; }
    let mut groups: Vec<(Target, Option<Chan>)> = sel.iter().map(|s| (s.target, s.ch)).collect(); groups.sort_by_key(|g| format!("{g:?}")); groups.dedup();
    for (tg, ch) in groups { let times: Vec<i64> = sel.iter().filter(|s| s.target == tg && s.ch == ch).map(|s| s.t).collect(); let Some(tr) = track_mut(a, tg) else { continue };
        match ch { Some(c) => shift(tr.chan_mut(c), &times, dq, |k| k.t, |k, t| k.t = t), None => shift(&mut tr.ffd, &times, dq, |k| k.t, |k, t| k.t = t) } }
    for s in sel.iter_mut() { s.t += dq; } dq as f32 / 10000.0
}
fn shift<K>(keys: &mut Vec<K>, times: &[i64], dq: i64, get: impl Fn(&K) -> f32, set: impl Fn(&mut K, f32)) {
    let moved: Vec<bool> = keys.iter().map(|k| times.contains(&tq(get(k)))).collect();
    for (k, m) in keys.iter_mut().zip(&moved) { if *m { let t = tq(get(k)) + dq; set(k, t as f32 / 10000.0); } }
    // drop unselected keys that were overwritten
    let dest: Vec<i64> = keys.iter().zip(&moved).filter(|(_, m)| **m).map(|(k, _)| tq(get(k))).collect();
    let mut i = 0; keys.retain(|k| { let keep = moved[i] || !dest.contains(&tq(get(k))); i += 1; keep });
    keys.sort_by(|a, b| get(a).partial_cmp(&get(b)).unwrap());
}
pub fn delete_keys(a: &mut Anim, sel: &[KSel]) -> usize {
    let mut n = 0;
    for s in sel { let Some(tr) = track_mut(a, s.target) else { continue }; match s.ch { Some(c) => { let k = tr.chan_mut(c); let b = k.len(); k.retain(|k| tq(k.t) != s.t); n += b - k.len(); } None => { let b = tr.ffd.len(); tr.ffd.retain(|k| tq(k.t) != s.t); n += b - tr.ffd.len(); } } }
    n
}
pub fn set_ease(a: &mut Anim, sel: &[KSel], e: Ease) {
    for s in sel { let (Some(tr), Some(c)) = (track_mut(a, s.target), s.ch) else { if let (Some(tr), None) = (track_mut(a, s.target), s.ch) { for k in tr.ffd.iter_mut().filter(|k| tq(k.t) == s.t) { k.e = if e == Ease::Bezier { Ease::Smooth } else { e }; } } continue }; for k in tr.chan_mut(c).iter_mut().filter(|k| tq(k.t) == s.t) { k.e = e; } }
}
/// Scale the selected keys' times about `pivot` seconds.
pub fn scale_keys(a: &mut Anim, sel: &mut Vec<KSel>, factor: f32, pivot: f32) {
    if sel.is_empty() || factor <= 0.01 { return; }
    let mut groups: Vec<(Target, Option<Chan>)> = sel.iter().map(|s| (s.target, s.ch)).collect(); groups.sort_by_key(|g| format!("{g:?}")); groups.dedup();
    let nt = |t: i64| tq((pivot + (t as f32 / 10000.0 - pivot) * factor).clamp(0.0, 600.0));
    for (tg, ch) in groups { let times: Vec<i64> = sel.iter().filter(|s| s.target == tg && s.ch == ch).map(|s| s.t).collect(); let Some(tr) = track_mut(a, tg) else { continue };
        let f = |keys_t: &mut f32| { *keys_t = nt(tq(*keys_t)) as f32 / 10000.0; };
        match ch { Some(c) => { for k in tr.chan_mut(c).iter_mut() { if times.contains(&tq(k.t)) { f(&mut k.t); for h in [&mut k.hl, &mut k.hr] { h[0] *= factor; } } } tr.chan_mut(c).sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); tr.chan_mut(c).dedup_by(|b, a| tq(a.t) == tq(b.t)); }
            None => { for k in tr.ffd.iter_mut() { if times.contains(&tq(k.t)) { f(&mut k.t); } } tr.ffd.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); tr.ffd.dedup_by(|b, a| tq(a.t) == tq(b.t)); } } }
    for s in sel.iter_mut() { s.t = nt(s.t); }
    let mx = sel.iter().map(|s| s.t).max().unwrap_or(0) as f32 / 10000.0; if mx > a.length { a.length = mx; }
}

#[derive(Clone, Debug)]
pub struct ClipKey { pub target: Target, pub ch: Option<Chan>, pub dt: f32, pub key: Key, pub vkey: Option<VKey> }
pub fn copy_keys(a: &Anim, sel: &[KSel]) -> Vec<ClipKey> {
    let mut out: Vec<ClipKey> = vec![];
    for s in sel { let Some(tr) = track_of(a, s.target) else { continue }; match s.ch { Some(c) => if let Some(k) = tr.chan(c).iter().find(|k| tq(k.t) == s.t) { out.push(ClipKey { target: s.target, ch: s.ch, dt: k.t, key: k.clone(), vkey: None }); },
        None => if let Some(k) = tr.ffd.iter().find(|k| tq(k.t) == s.t) { out.push(ClipKey { target: s.target, ch: None, dt: k.t, key: Key::new(k.t, 0.0, k.e), vkey: Some(k.clone()) }); } } }
    let t0 = out.iter().map(|c| c.dt).fold(f32::MAX, f32::min); for c in &mut out { c.dt -= t0; } out
}
/// Paste at `at`; a clipboard from a single target goes onto `onto` when given. Returns the new selection. Extends the clip when needed.
pub fn paste_keys(a: &mut Anim, clip: &[ClipKey], onto: Option<Target>, at: f32) -> Vec<KSel> {
    let single = clip.windows(2).all(|w| w[0].target == w[1].target); let mut out = vec![];
    for c in clip { let tg = if single { onto.unwrap_or(c.target) } else { c.target }; let t = at + c.dt; let tr = track_entry(a, tg);
        match c.ch { Some(ch) => { if matches!(tg, Target::Bone(_)) && ch == Chan::Alpha { continue; } let mut k = c.key.clone(); k.t = t; let keys = tr.chan_mut(ch); keys.retain(|x| (x.t - t).abs() > 1e-4); keys.push(k); keys.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); out.push(KSel { target: tg, ch: Some(ch), t: tq(t) }); }
            None => { if let Some(vk) = &c.vkey { if single && onto.is_some_and(|o| o != c.target) { continue; } let mut k = vk.clone(); k.t = t; tr.ffd.retain(|x| (x.t - t).abs() > 1e-4); tr.ffd.push(k); tr.ffd.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); out.push(KSel { target: tg, ch: None, t: tq(t) }); } } } }
    let mx = out.iter().map(|s| s.t).max().unwrap_or(0) as f32 / 10000.0; if mx > a.length { a.length = mx; } out
}
/// Mirror copies of `keys` (reverse order) appended after the last key; the last key is not duplicated.
fn pingpong_keys(keys: &mut Vec<Key>) -> usize {
    let n = keys.len(); if n < 2 { return 0; } let tn = keys[n - 1].t; let src = keys.clone();
    for j in (0..n - 1).rev() {
        let s = &src[j]; let (hl, hr) = crate::rig::curve::handles(&src, j);
        let e = reverse_ease(src[j].e); let _ = e;
        // the mirrored copy of key j leaves toward the mirror of key j-1, i.e. it reverses segment j-1 -> j
        let e = if j > 0 { reverse_ease(src[j - 1].e) } else { Ease::Linear };
        keys.push(Key { t: tn + (tn - s.t), v: s.v, e, hl: [-hr[0], hr[1]], hr: [-hl[0], hl[1]], ht: if s.ht == Hnd::Auto && src[j].e != Ease::Bezier { Hnd::Auto } else { Hnd::Free } });
    }
    // the shared last key now also leaves along the reversed final segment
    let last = n - 1; let (hl, _) = crate::rig::curve::handles(&src, last); keys[last].e = reverse_ease(src[n - 2].e); if keys[last].e == Ease::Bezier || src[n - 2].e == Ease::Bezier { keys[last].ht = Hnd::Free; keys[last].hr = [-hl[0], hl[1]]; keys[last].hl = hl; }
    n - 1
}
pub fn loop_pingpong(a: &mut Anim, targets: &[Target]) -> usize {
    let mut added = 0; let mut maxt = a.length;
    for &tg in targets { let Some(tr) = track_mut(a, tg) else { continue };
        for c in Chan::ALL { let k = tr.chan_mut(c); added += pingpong_keys(k); if let Some(l) = k.last() { maxt = maxt.max(l.t); } }
        let n = tr.ffd.len(); if n >= 2 { let tn = tr.ffd[n - 1].t; let src = tr.ffd.clone(); for j in (0..n - 1).rev() { let e = if j > 0 { reverse_ease(src[j - 1].e) } else { Ease::Linear }; tr.ffd.push(VKey { t: tn + (tn - src[j].t), v: src[j].v.clone(), e }); added += 1; } maxt = maxt.max(tr.ffd.last().unwrap().t); } }
    if maxt > a.length { a.length = maxt; } added
}
/// Copy the first key of every channel to time `at` (so a looping clip ends where it started).
pub fn loop_first(a: &mut Anim, targets: &[Target], at: f32) -> usize {
    let mut added = 0;
    for &tg in targets { let Some(tr) = track_mut(a, tg) else { continue };
        for c in Chan::ALL { let k = tr.chan_mut(c); if let Some(f) = k.first().cloned() { if k.last().is_some_and(|l| l.t >= at - 1e-4 && at > f.t + 1e-4 && k.iter().any(|x| (x.t - at).abs() < 1e-4)) { continue; } if at <= f.t + 1e-4 { continue; } let mut nk = f; nk.t = at; k.retain(|x| (x.t - at).abs() > 1e-4); k.push(nk); k.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); added += 1; } }
        if let Some(f) = tr.ffd.first().cloned() { if at > f.t + 1e-4 { let mut nk = f; nk.t = at; tr.ffd.retain(|x| (x.t - at).abs() > 1e-4); tr.ffd.push(nk); tr.ffd.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap()); added += 1; } } }
    if at > a.length { a.length = at; } added
}

#[cfg(test)]
mod tests {
    use super::*;
    fn anim() -> Anim { let mut a = Anim::new(1, "a"); a.length = 3.0; let tr = a.bones.entry(5).or_default(); tr.rot = vec![Key::new(0.0, 0.0, Ease::In), Key::new(1.0, 10.0, Ease::Smooth), Key::new(2.0, 30.0, Ease::Linear)]; tr.x = vec![Key::new(0.5, 1.0, Ease::Linear)]; a }
    #[test] fn select_all_and_move_together() {
        let mut a = anim(); let mut sel = select_all(&a, &[Target::Bone(5)]); assert_eq!(sel.len(), 4);
        let d = move_keys(&mut a, &mut sel, 0.5); assert!((d - 0.5).abs() < 1e-6); assert!(sel.iter().all(|s| has_key(&a, s)));
        let tr = &a.bones[&5]; assert_eq!(tr.rot.iter().map(|k| tq(k.t)).collect::<Vec<_>>(), vec![5000, 15000, 25000]);
        let d2 = move_keys(&mut a, &mut sel, -5.0); assert!((d2 + 0.5).abs() < 1e-3, "clamped at the clip start, got {d2}"); assert!(a.bones[&5].rot[0].t.abs() < 1e-6);
        assert_eq!(delete_keys(&mut a, &sel), 4); assert_eq!(count_keys(&a), 0);
    }
    #[test] fn pingpong_mirrors_without_duplicating_last() {
        let mut a = anim(); let n = loop_pingpong(&mut a, &[Target::Bone(5)]); assert_eq!(n, 2 + 0); // rot adds 2; x has a single key
        let r = &a.bones[&5].rot; assert_eq!(r.len(), 5); assert_eq!(r.iter().map(|k| k.v).collect::<Vec<_>>(), vec![0.0, 10.0, 30.0, 10.0, 0.0]);
        assert_eq!(r.iter().map(|k| tq(k.t)).collect::<Vec<_>>(), vec![0, 10000, 20000, 30000, 40000]); assert!((a.length - 4.0).abs() < 1e-6, "clip grows");
        assert_eq!(r[2].e, Ease::Smooth, "reversed Smooth stays Smooth"); assert_eq!(r[3].e, Ease::Out, "mirrored In segment becomes Out");
    }
    #[test] fn loop_first_appends_copy_at_end_or_playhead() {
        let mut a = anim(); loop_first(&mut a, &[Target::Bone(5)], 3.0); let r = &a.bones[&5].rot; assert_eq!(r.last().unwrap().t, 3.0); assert_eq!(r.last().unwrap().v, 0.0);
        let mut b = anim(); loop_first(&mut b, &[Target::Bone(5)], 2.5); assert_eq!(b.bones[&5].rot.len(), 4); assert_eq!(b.bones[&5].x.len(), 2);
    }
    #[test] fn copy_paste_and_scale() {
        let mut a = anim(); let sel = select_all(&a, &[Target::Bone(5)]); let clip = copy_keys(&a, &sel); assert!(clip.iter().map(|c| c.dt).fold(f32::MAX, f32::min).abs() < 1e-6);
        let new = paste_keys(&mut a, &clip, Some(Target::Bone(9)), 1.0); assert_eq!(new.len(), 4); assert_eq!(a.bones[&9].rot.len(), 3); assert!((a.bones[&9].rot[2].t - 3.0).abs() < 1e-5);
        let mut s2 = select_all(&a, &[Target::Bone(5)]); scale_keys(&mut a, &mut s2, 2.0, 0.0); assert!((a.bones[&5].rot[2].t - 4.0).abs() < 1e-5 && a.length >= 4.0);
    }
}
