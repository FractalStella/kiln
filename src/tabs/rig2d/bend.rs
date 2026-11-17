//! Spline bend + portal: a general deformer that makes a layer / group follow an editable path (its long axis is mapped onto the curve), with insertion depth,
//! stretch / squash compensation, ribbon twist, a travelling swelling and a pulse, plus an optional portal (aperture) that hides the part of the object beyond
//! the opening and pushes / dimples / ripples a surrounding body layer. Everything is a pure function of the parameters and the time (preview and exporters share it).
use crate::rig::{apply, inv, sample_keys, Aff, Anim, Pose, V2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Portal {
    pub c: V2, pub rx: f32, pub ry: f32, pub rot: f32, pub feather: f32,
    /// hide the object beyond the opening (maintained as a runtime mask on the object)
    pub hide: bool,
    /// layer / group around the opening that is pushed, dimpled and rippled as the object enters
    pub body: Option<usize>,
    pub push: f32, pub push_r: f32, pub dimple: f32, pub ripple: f32, pub ripple_freq: f32,
    /// insertion distance (px past the opening) at which the body deformation is complete
    pub depth_scale: f32,
    /// attract holes: the node the hole is pinned to (it moves with it); `lc` / `ln` = centre and unit "into" direction in that node's
    /// frame (world when there is no anchor)
    pub anchor: Option<usize>, pub lc: V2, pub ln: V2,
    /// the hole rides a bone instead (takes precedence over `anchor`); `lc` / `ln` are then in the bone's frame
    pub anchor_bone: Option<u32>,
}
impl Default for Portal { fn default() -> Self { Portal { c: [0.0; 2], rx: 60.0, ry: 24.0, rot: 0.0, feather: 6.0, hide: true, body: None, push: 14.0, push_r: 120.0, dimple: 18.0, ripple: 4.0, ripple_freq: 0.12, depth_scale: 120.0, anchor: None, lc: [0.0; 2], ln: [0.0, 1.0], anchor_bone: None } } }

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Bend {
    pub id: u32, pub name: String, pub enabled: bool, pub target: usize,
    /// control points of the path (world, y up); `smooth` runs a Catmull-Rom spline through them, otherwise it is a polyline
    pub path: Vec<V2>, pub smooth: bool,
    /// the object's long axis in the world rest frame: a point on it, the unit direction, and the object's extent along it
    pub origin: V2, pub dir: V2, pub s0: f32, pub s1: f32,
    /// the tip is at `s0` instead of `s1`
    pub flip: bool,
    /// path distance (px) of the object's tip; 0 puts the tail end at the start of the path when `length` is the object length
    pub insertion: f32,
    /// path length (px) the object is squeezed / stretched onto; 0 = the object's own length
    pub length: f32,
    /// 0..1: keep volume (thickness follows 1/sqrt of the stretch)
    pub preserve: f32,
    /// ribbon twist, degrees per 100 px of path (flattens the object periodically)
    pub twist: f32,
    pub bulge: f32, pub bulge_w: f32, pub bulge_pos: f32, pub bulge_speed: f32,
    /// narrowing right at the portal
    pub squeeze: f32, pub squeeze_w: f32,
    /// sinusoidal insertion pulse: amplitude px, cycles per second
    pub pulse_amp: f32, pub pulse_hz: f32,
    pub portal: Option<Portal>, pub mask_id: Option<u32>,
    /// attract mode (DPS / SPS style): no path. The object keeps its own pose; when its tip comes within `range` of the hole it bends
    /// toward it, enters along the hole's direction and narrows to fit (`fit`); what passes the rim folds away inside.
    /// `lo` / `ld` = the object's axis in the target node's frame (`s0` / `s1` measured along `ld` in that frame), `thick` = half thickness.
    pub attract: bool, pub lo: V2, pub ld: V2, pub range: f32, pub fit: f32, pub thick: f32,
}
impl Default for Bend {
    fn default() -> Self { Bend { id: 0, name: "Bend path".into(), enabled: true, target: 0, path: vec![[0.0, 0.0], [100.0, 0.0]], smooth: true, origin: [0.0; 2], dir: [1.0, 0.0], s0: 0.0, s1: 100.0, flip: false,
        insertion: 100.0, length: 0.0, preserve: 0.5, twist: 0.0, bulge: 0.0, bulge_w: 60.0, bulge_pos: 0.0, bulge_speed: 0.0, squeeze: 0.0, squeeze_w: 40.0, pulse_amp: 0.0, pulse_hz: 1.0, portal: None, mask_id: None,
        attract: false, lo: [0.0; 2], ld: [1.0, 0.0], range: 120.0, fit: 1.0, thick: 20.0 } }
}

/// Dense arc-length table of a path with linear extrapolation past both ends.
pub struct Curve { pts: Vec<V2>, cum: Vec<f32> }
impl Curve {
    pub fn new(ctrl: &[V2], smooth: bool) -> Curve {
        let mut pts: Vec<V2> = vec![];
        if ctrl.len() < 2 { pts = vec![ctrl.first().copied().unwrap_or([0.0; 2]), ctrl.first().map_or([1.0, 0.0], |p| [p[0] + 1.0, p[1]])]; }
        else if !smooth || ctrl.len() == 2 { pts = ctrl.to_vec(); }
        else {
            for i in 0..ctrl.len() - 1 {
                let (p0, p1, p2, p3) = (ctrl[i.saturating_sub(1)], ctrl[i], ctrl[i + 1], ctrl[(i + 2).min(ctrl.len() - 1)]);
                for k in 0..24 { let t = k as f32 / 24.0; let (t2, t3) = (t * t, t * t * t);
                    pts.push([0, 1].map(|c| 0.5 * (2.0 * p1[c] + (-p0[c] + p2[c]) * t + (2.0 * p0[c] - 5.0 * p1[c] + 4.0 * p2[c] - p3[c]) * t2 + (-p0[c] + 3.0 * p1[c] - 3.0 * p2[c] + p3[c]) * t3))); }
            }
            pts.push(*ctrl.last().unwrap());
        }
        let mut cum = vec![0.0f32]; for w in pts.windows(2) { cum.push(cum.last().unwrap() + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])); }
        Curve { pts, cum }
    }
    pub fn len(&self) -> f32 { *self.cum.last().unwrap() }
    fn seg_dir(&self, i: usize) -> V2 { let (a, b) = (self.pts[i], self.pts[i + 1]); let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6); [(b[0] - a[0]) / l, (b[1] - a[1]) / l] }
    /// Position and unit tangent at arc length `a`.
    pub fn at(&self, a: f32) -> (V2, V2) {
        let n = self.pts.len();
        if a <= 0.0 { let d = self.seg_dir(0); return ([self.pts[0][0] + d[0] * a, self.pts[0][1] + d[1] * a], d); }
        if a >= self.len() { let d = self.seg_dir(n - 2); let e = self.pts[n - 1]; let x = a - self.len(); return ([e[0] + d[0] * x, e[1] + d[1] * x], d); }
        let i = self.cum.partition_point(|c| *c < a).clamp(1, n - 1); let seg = (self.cum[i] - self.cum[i - 1]).max(1e-6); let u = (a - self.cum[i - 1]) / seg;
        let (p, q) = (self.pts[i - 1], self.pts[i]); ([p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u], self.seg_dir(i - 1))
    }
    /// Arc length of the path point nearest to `p`.
    pub fn nearest(&self, p: V2) -> f32 {
        let (mut best, mut bd) = (0.0, f32::MAX);
        for i in 0..self.pts.len() - 1 { let (a, b) = (self.pts[i], self.pts[i + 1]); let (dx, dy) = (b[0] - a[0], b[1] - a[1]); let l2 = (dx * dx + dy * dy).max(1e-9);
            let u = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0); let d = (a[0] + dx * u - p[0]).hypot(a[1] + dy * u - p[1]); if d < bd { bd = d; best = self.cum[i] + u * l2.sqrt(); } }
        best
    }
}
fn gauss(x: f32) -> f32 { (-x * x).exp() }
fn smooth(x: f32) -> f32 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }

/// Animated values of a bend at one time.
#[derive(Clone, Debug)]
pub struct State { pub path: Vec<V2>, pub insertion: f32, pub bulge: f32 }
pub fn key(id: u32, what: &str) -> String { format!("bend{id}.{what}") }

impl Bend {
    pub fn object_len(&self) -> f32 { (self.s1 - self.s0).max(1e-3) }
    pub fn path_len(&self) -> f32 { Curve::new(&self.path, self.smooth).len() }
    /// Parameters at time `t`: keyed insertion / swelling / control points (anim.params "bend<id>.insertion" ...) plus the pulse.
    pub fn state(&self, anim: Option<&Anim>, t: f32) -> State {
        let get = |n: String, d: f32| anim.and_then(|a| a.params.get(&n)).map_or(d, |k| sample_keys(k, t, d));
        let path = self.path.iter().enumerate().map(|(i, p)| [get(key(self.id, &format!("p{i}x")), p[0]), get(key(self.id, &format!("p{i}y")), p[1])]).collect();
        let ins = get(key(self.id, "insertion"), self.insertion) + self.pulse_amp * (std::f32::consts::TAU * self.pulse_hz * t).sin();
        State { path, insertion: ins, bulge: get(key(self.id, "swell"), self.bulge) }
    }
    pub fn affects_object(&self, doc: &crate::doc::Doc, id: usize) -> bool { self.enabled && in_subtree(doc, id, self.target) }
    pub fn affects_body(&self, doc: &crate::doc::Doc, id: usize) -> bool { self.enabled && self.portal.as_ref().and_then(|p| p.body).is_some_and(|b| if self.attract { b == id && !in_subtree(doc, id, self.target) } else { in_subtree(doc, id, b) }) }
    /// Portal position along the path (arc length).
    pub fn portal_arc(&self, curve: &Curve) -> Option<f32> { self.portal.as_ref().map(|p| curve.nearest(p.c)) }

    /// Where the object's world rest position `q` goes.
    pub fn map(&self, curve: &Curve, st: &State, q: V2, t: f32) -> V2 {
        let rel = [q[0] - self.origin[0], q[1] - self.origin[1]];
        let s = rel[0] * self.dir[0] + rel[1] * self.dir[1]; let mut n = -self.dir[1] * rel[0] + self.dir[0] * rel[1];
        let back = if self.flip { s - self.s0 } else { self.s1 - s }; if self.flip { n = -n; }
        let lp = if self.length > 0.0 { self.length } else { self.object_len() }; let ratio = (lp / self.object_len()).max(0.01);
        let a = st.insertion - back * ratio;
        let (p, tg) = curve.at(a); let nrm = [-tg[1], tg[0]];
        let mut tf = ratio.powf(-0.5 * self.preserve.clamp(0.0, 1.0));
        if st.bulge != 0.0 { tf *= 1.0 + st.bulge * gauss((a - (self.bulge_pos + self.bulge_speed * t)) / self.bulge_w.max(1.0)); }
        if self.squeeze != 0.0 { if let Some(pa) = self.portal_arc(curve) { tf *= (1.0 - self.squeeze * gauss((a - pa) / self.squeeze_w.max(1.0))).max(0.05); } }
        if self.twist != 0.0 { tf *= (self.twist.to_radians() * a / 100.0).cos().abs().max(0.12); }
        [p[0] + nrm[0] * n * tf, p[1] + nrm[1] * n * tf]
    }
    /// Displacement of a vertex of the body layer around the opening (push away, pull inward, ripple), 0 when no portal.
    pub fn body_offset(&self, curve: &Curve, st: &State, q: V2, t: f32) -> V2 {
        let Some(p) = &self.portal else { return [0.0; 2] }; let Some(pa) = self.portal_arc(curve) else { return [0.0; 2] };
        let df = smooth((st.insertion - pa) / p.depth_scale.max(1.0)); if df <= 0.0 { return [0.0; 2] };
        let (_, tg) = curve.at(pa); let (dx, dy) = (q[0] - p.c[0], q[1] - p.c[1]); let r = dx.hypot(dy).max(1e-4);
        let f = gauss(r / p.push_r.max(1.0)) * df; let ripple = p.ripple * (r * p.ripple_freq - t * 6.0).sin();
        let radial = (p.push + ripple) * f;
        [dx / r * radial + tg[0] * p.dimple * f, dy / r * radial + tg[1] * p.dimple * f]
    }
    /// Polygon (world) of the region beyond the opening that the object is hidden in: the half plane past the portal, perpendicular to the path there.
    pub fn hide_polygon(&self) -> Option<Vec<V2>> {
        if self.attract { return None; } let p = self.portal.as_ref()?; let curve = Curve::new(&self.path, self.smooth); let pa = curve.nearest(p.c); let (pos, tg) = curve.at(pa); let nrm = [-tg[1], tg[0]]; const B: f32 = 8000.0;
        Some(vec![[pos[0] + nrm[0] * B, pos[1] + nrm[1] * B], [pos[0] + nrm[0] * B + tg[0] * B, pos[1] + nrm[1] * B + tg[1] * B], [pos[0] - nrm[0] * B + tg[0] * B, pos[1] - nrm[1] * B + tg[1] * B], [pos[0] - nrm[0] * B, pos[1] - nrm[1] * B]])
    }
}
fn unit(v: V2) -> Option<V2> { let l = v[0].hypot(v[1]); if l < 1e-6 { None } else { Some([v[0] / l, v[1] / l]) } }
fn lin(m: &Aff, v: V2) -> V2 { [m[0] * v[0] + m[2] * v[1], m[1] * v[0] + m[3] * v[1]] }
/// Everything an attract hole needs for one frame, from the current pose.
pub struct Live { pub base: V2, pub tip: V2, pub e: V2, pub len: f32, pub c: V2, pub n: V2, pub w: f32, pub entry: f32, curve: Option<Curve> }
impl Bend {
    /// Hole centre and unit "into" direction in world space (follows its anchor node).
    pub fn hole(&self, pose: &Pose) -> Option<(V2, V2)> {
        let p = self.portal.as_ref()?;
        if p.anchor_bone.is_some_and(|b| !pose.bones.contains_key(&b)) { return None; }   // its bone was deleted: the hole stops working instead of jumping
        let m = self.anchor_matrix(pose); if p.anchor_bone.is_some_and(|b| pose.bones.contains_key(&b)) || p.anchor.is_some_and(|a| pose.nodes.get(a).is_some()) { return Some((apply(&m, p.lc[0], p.lc[1]), unit(lin(&m, p.ln)).unwrap_or([0.0, 1.0]))); }
        Some((p.lc, unit(p.ln).unwrap_or([0.0, 1.0])))
    }
    /// Skinned layers under the hole's anchor layer / group (empty: the anchor moves only with its node transform).
    fn anchor_skin(&self, doc: &crate::doc::Doc) -> Vec<usize> {
        let Some(p) = self.portal.as_ref() else { return vec![] }; if p.anchor_bone.is_some() { return vec![]; } let Some(a) = p.anchor.filter(|a| *a < doc.nodes.len()) else { return vec![] };
        let mut ids = vec![]; let mut st = vec![a]; while let Some(x) = st.pop() { st.extend_from_slice(doc.children(x)); if doc.is_bound(x) { ids.push(x); } } ids
    }
    /// `hole`, following the bent surface when the anchor layer is skinned to bones (its node transform alone stays put while the bones move it).
    pub fn hole_in(&self, doc: Option<&crate::doc::Doc>, pose: &Pose) -> Option<(V2, V2)> {
        if let (Some(d), Some(p)) = (doc, self.portal.as_ref()) { let ids = self.anchor_skin(d); if !ids.is_empty() {
            let rest = d.rest_pose(); let m = rest.nodes[p.anchor?].world; let c0 = apply(&m, p.lc[0], p.lc[1]); let n0 = unit(lin(&m, p.ln)).unwrap_or([0.0, 1.0]);
            let c = d.skin_point(&ids, pose, &rest, c0)?; let t = d.skin_point(&ids, pose, &rest, [c0[0] + n0[0] * 8.0, c0[1] + n0[1] * 8.0])?;
            return Some((c, unit([t[0] - c[0], t[1] - c[1]]).unwrap_or(n0))); } }
        self.hole(pose)
    }
    /// `set_hole` for a hole on a skinned layer: finds the rest spot that the bones carry to `c` (so the hole can be moved while the rig is posed).
    pub fn set_hole_in(&mut self, doc: Option<&crate::doc::Doc>, pose: &Pose, c: V2, n: V2) {
        if let Some(d) = doc { let ids = self.anchor_skin(d); if let (false, Some(a)) = (ids.is_empty(), self.portal.as_ref().and_then(|p| p.anchor)) {
            let rest = d.rest_pose(); let m = rest.nodes[a].world; let im = inv(&m);
            let back = |q: V2| { let mut r = q; for _ in 0..8 { let Some(s) = d.skin_point(&ids, pose, &rest, r) else { break }; r = [r[0] + q[0] - s[0], r[1] + q[1] - s[1]]; } r };
            let (rc, rt) = (back(c), back([c[0] + n[0] * 8.0, c[1] + n[1] * 8.0]));
            if let Some(p) = self.portal.as_mut() { p.lc = apply(&im, rc[0], rc[1]); p.ln = unit(lin(&im, [rt[0] - rc[0], rt[1] - rc[1]])).unwrap_or([0.0, 1.0]); p.c = c; p.rot = (-n[0]).atan2(n[1]).to_degrees(); }
            return; } }
        self.set_hole(pose, c, n)
    }
    /// Re-attach the hole to a layer / group, a bone or nothing without moving it in the scene.
    pub fn reattach(&mut self, doc: Option<&crate::doc::Doc>, pose: &Pose, node: Option<usize>, bone: Option<u32>) {
        let Some((c, n)) = self.hole_in(doc, pose) else { return }; if let Some(p) = self.portal.as_mut() { p.anchor = node; p.anchor_bone = bone; } self.set_hole_in(doc, pose, c, n);
    }
    /// World <- anchor frame helpers for editing the hole.
    pub fn anchor_matrix(&self, pose: &Pose) -> Aff { let Some(p) = self.portal.as_ref() else { return crate::rig::IDENT };
        if let Some(b) = p.anchor_bone.and_then(|b| pose.bones.get(&b)) { return b.world; } p.anchor.and_then(|a| pose.nodes.get(a)).map_or(crate::rig::IDENT, |n| n.world) }
    pub fn set_hole(&mut self, pose: &Pose, c: V2, n: V2) {
        let m = self.anchor_matrix(pose); let im = inv(&m);
        if let Some(p) = self.portal.as_mut() { p.lc = apply(&im, c[0], c[1]); p.ln = unit(lin(&im, n)).unwrap_or([0.0, 1.0]); p.c = c; p.rot = (-n[0]).atan2(n[1]).to_degrees(); }
    }
    /// The object's axis (base, tip) in world space: carried by the target node's pose, or by the bones when its layers are skinned
    /// (a bound layer ignores its node transform, so the node world would leave the axis behind).
    fn axis(&self, doc: Option<&crate::doc::Doc>, pose: &Pose) -> Option<(V2, V2)> {
        let m = pose.nodes.get(self.target)?.world; let (st, sp) = if self.flip { (self.s1, self.s0) } else { (self.s0, self.s1) };
        let loc = |s: f32| [self.lo[0] + self.ld[0] * s, self.lo[1] + self.ld[1] * s];
        if let Some(d) = doc.filter(|d| self.target < d.nodes.len()) {
            let mut ids = vec![]; let mut stk = vec![self.target]; while let Some(x) = stk.pop() { stk.extend_from_slice(d.children(x)); if d.is_bound(x) { ids.push(x); } }
            if !ids.is_empty() { let rest = d.rest_pose(); let rm = rest.nodes[self.target].world;
                let sk = |s: f32| { let q = loc(s); let r = apply(&rm, q[0], q[1]); d.skin_point(&ids, pose, &rest, r) };
                if let (Some(a), Some(b)) = (sk(st), sk(sp)) { return Some((a, b)); } }
        }
        let at = |s: f32| { let q = loc(s); apply(&m, q[0], q[1]) }; Some((at(st), at(sp)))
    }
    /// `live_in` without the document (ignores skinning of the target).
    #[cfg(test)] pub fn live(&self, pose: &Pose) -> Option<Live> { let (b, t) = self.axis(None, pose)?; self.live_from(None, pose, b, t) }
    /// Everything an attract hole needs for this frame; follows bone-driven (skinned) targets.
    pub fn live_in(&self, doc: &crate::doc::Doc, pose: &Pose) -> Option<Live> { let (b, t) = self.axis(Some(doc), pose)?; self.live_from(Some(doc), pose, b, t) }
    fn live_from(&self, doc: Option<&crate::doc::Doc>, pose: &Pose, base: V2, tip: V2) -> Option<Live> {
        let len = (tip[0] - base[0]).hypot(tip[1] - base[1]); let e = unit([tip[0] - base[0], tip[1] - base[1]])?;
        let (c, n) = self.hole_in(doc, pose)?; let bc = [c[0] - base[0], c[1] - base[1]]; let dist = bc[0].hypot(bc[1]);
        let gap = dist - len; let mut w = 1.0 - smooth(gap / self.range.max(1.0));
        let facing = unit(bc).map_or(1.0, |u| u[0] * e[0] + u[1] * e[1]); w *= smooth((facing + 0.25) / 0.6);
        if !self.enabled || w <= 1e-3 { return Some(Live { base, tip, e, len, c, n, w: 0.0, entry: dist, curve: None }); }
        let h = dist * 0.45; let (p1, p2) = ([base[0] + e[0] * h, base[1] + e[1] * h], [c[0] - n[0] * h, c[1] - n[1] * h]);
        let mut pts: Vec<V2> = (0..=40).map(|i| { let t = i as f32 / 40.0; let k = 1.0 - t; [0, 1].map(|j| k * k * k * base[j] + 3.0 * k * k * t * p1[j] + 3.0 * k * t * t * p2[j] + t * t * t * c[j]) }).collect();
        let entry = Curve::new(&pts, false).len(); pts.push([c[0] + n[0] * len * 2.0, c[1] + n[1] * len * 2.0]);
        Some(Live { base, tip, e, len, c, n, w, entry, curve: Some(Curve::new(&pts, false)) })
    }
    /// How far the object is in, px past the rim (0 when outside).
    pub fn depth(lv: &Live) -> f32 { if lv.w >= 0.999 { (lv.len - lv.entry).max(0.0) } else { 0.0 } }
    /// Attract-mode position of an object vertex `q` (world).
    pub fn map_attract(&self, lv: &Live, q: V2) -> V2 {
        let Some(curve) = &lv.curve else { return q }; let rel = [q[0] - lv.base[0], q[1] - lv.base[1]];
        let s = rel[0] * lv.e[0] + rel[1] * lv.e[1]; let off = -lv.e[1] * rel[0] + lv.e[0] * rel[1];
        let rx = self.portal.as_ref().map_or(1e9, |p| p.rx); let fit = (rx * 0.9 / self.thick.max(1.0)).min(1.0); let ht = self.thick.max(4.0);
        let k = if s >= lv.entry { 1.0 } else { gauss((lv.entry - s) / (ht * 2.0)) }; let tf = 1.0 + (fit - 1.0) * k * self.fit.clamp(0.0, 1.0);
        let hide = self.portal.as_ref().is_some_and(|p| p.hide);
        let (p, tg) = curve.at(if hide && s > lv.entry { lv.entry } else { s }); let nrm = [-tg[1], tg[0]];
        let a = [p[0] + nrm[0] * off * tf, p[1] + nrm[1] * off * tf];
        [q[0] + (a[0] - q[0]) * lv.w, q[1] + (a[1] - q[1]) * lv.w]
    }
    /// Attract-mode give of the surface around the hole.
    pub fn body_attract(&self, lv: &Live, q: V2, t: f32) -> V2 {
        let Some(p) = &self.portal else { return [0.0; 2] }; let df = smooth(Self::depth(lv) / p.depth_scale.max(1.0)) * lv.w; if df <= 0.0 { return [0.0; 2]; }
        let (dx, dy) = (q[0] - lv.c[0], q[1] - lv.c[1]); let r = dx.hypot(dy).max(1e-4); let f = gauss(r / p.push_r.max(1.0)) * df; let radial = (p.push + p.ripple * (r * p.ripple_freq - t * 6.0).sin()) * f;
        [dx / r * radial + lv.n[0] * p.dimple * f, dy / r * radial + lv.n[1] * p.dimple * f]
    }
}
pub fn in_subtree(doc: &crate::doc::Doc, mut id: usize, root: usize) -> bool {
    let mut guard = 0; loop { if id == root { return true; } match doc.nodes.get(id).and_then(|n| n.parent) { Some(p) if guard < 64 => { id = p; guard += 1; } _ => return false } }
}

/// Set up a bend for an object whose rest-pose world vertices are `verts` (long axis found by PCA-free extent test: the wider of x / y, along the principal direction).
pub fn fit_axis(verts: &[V2]) -> (V2, V2, f32, f32) {
    let n = verts.len().max(1) as f32; let (cx, cy) = (verts.iter().map(|p| p[0]).sum::<f32>() / n, verts.iter().map(|p| p[1]).sum::<f32>() / n);
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0); for p in verts { let (dx, dy) = (p[0] - cx, p[1] - cy); sxx += dx * dx; syy += dy * dy; sxy += dx * dy; }
    let ang = 0.5 * (2.0 * sxy).atan2(sxx - syy); let d = [ang.cos(), ang.sin()];
    let (mut lo, mut hi) = (f32::MAX, f32::MIN); for p in verts { let s = (p[0] - cx) * d[0] + (p[1] - cy) * d[1]; lo = lo.min(s); hi = hi.max(s); }
    ([cx, cy], d, lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn straight() -> Bend { let mut b = Bend::default(); b.origin = [0.0, 0.0]; b.dir = [1.0, 0.0]; b.s0 = -50.0; b.s1 = 50.0; b.path = vec![[-50.0, 0.0], [300.0, 0.0]]; b.insertion = 100.0; b }
    #[test] fn straight_path_is_identity() {
        let b = straight(); let c = Curve::new(&b.path, b.smooth); let st = b.state(None, 0.0);
        for q in [[-50.0, 10.0], [0.0, -7.0], [50.0, 3.0], [20.0, 0.0]] { let r = b.map(&c, &st, q, 0.0); assert!((r[0] - q[0]).abs() < 1e-3 && (r[1] - q[1]).abs() < 1e-3, "{q:?} -> {r:?}"); }
    }
    #[test] fn insertion_slides_the_object_along_the_path() {
        let mut b = straight(); let c = Curve::new(&b.path, b.smooth);
        b.insertion = 250.0; let st = b.state(None, 0.0); let tip = b.map(&c, &st, [50.0, 0.0], 0.0); assert!((tip[0] - 200.0).abs() < 1e-3, "{tip:?}");
        let tail = b.map(&c, &st, [-50.0, 0.0], 0.0); assert!((tail[0] - 100.0).abs() < 1e-3);
    }
    #[test] fn bends_around_a_corner_keeping_length() {
        let mut b = straight(); b.smooth = false; b.path = vec![[-50.0, 0.0], [50.0, 0.0], [50.0, 100.0]]; b.insertion = 200.0; b.preserve = 0.0;
        let c = Curve::new(&b.path, false); let st = b.state(None, 0.0);
        let tip = b.map(&c, &st, [50.0, 0.0], 0.0); assert!((tip[0] - 50.0).abs() < 1e-3 && (tip[1] - 100.0).abs() < 1e-3, "{tip:?}");   // 200 px along: 100 + 100 up
        let off = b.map(&c, &st, [50.0, 10.0], 0.0); assert!(off[0] < 50.0, "offset follows the normal (left of the travel direction): {off:?}");
    }
    #[test] fn stretch_and_volume() {
        let mut b = straight(); b.length = 200.0; b.preserve = 1.0; b.insertion = 200.0; let c = Curve::new(&b.path, b.smooth); let st = b.state(None, 0.0);
        let q = b.map(&c, &st, [-50.0, 10.0], 0.0); assert!((q[0] + 50.0).abs() < 1e-3);                      // tail of a 2x stretched object sits at the path start
        assert!((q[1] - 10.0 / 2f32.sqrt()).abs() < 1e-3, "{q:?}");                                          // thinner by 1/sqrt(2)
    }
    #[test] fn swell_travels_and_flip() {
        let mut b = straight(); b.bulge = 1.0; b.bulge_w = 20.0; b.bulge_pos = 100.0; b.bulge_speed = 0.0; let c = Curve::new(&b.path, b.smooth); let st = b.state(None, 0.0);
        let at = b.map(&c, &st, [50.0, 10.0], 0.0)[1]; let away = b.map(&c, &st, [-50.0, 10.0], 0.0)[1]; assert!(at > 19.0 && (away - 10.0).abs() < 0.5, "{at} {away}");
        let mut f = straight(); f.flip = true; let c2 = Curve::new(&f.path, f.smooth); let st2 = f.state(None, 0.0);
        let tip = f.map(&c2, &st2, [-50.0, 0.0], 0.0); assert!((tip[0] - 50.0).abs() < 1e-3, "{tip:?}");
    }
    #[test] fn keyed_insertion_and_serde() {
        let mut b = straight(); b.id = 3; let mut a = Anim::new(1, "a"); crate::rig::set_key(a.params.entry(key(3, "insertion")).or_default(), 0.0, 50.0); crate::rig::set_key(a.params.entry(key(3, "insertion")).or_default(), 2.0, 250.0);
        assert!((b.state(Some(&a), 1.0).insertion - 150.0).abs() < 1e-3);
        let s = serde_json::to_string(&b).unwrap(); assert_eq!(serde_json::from_str::<Bend>(&s).unwrap(), b); assert_eq!(serde_json::from_str::<Bend>("{}").unwrap().name, "Bend path");
    }
    #[test] fn portal_pushes_body_only_when_inserted() {
        let mut b = straight(); b.portal = Some(Portal { c: [150.0, 0.0], ..Default::default() }); let c = Curve::new(&b.path, b.smooth);
        let q = [150.0, 40.0]; b.insertion = 100.0; let st = b.state(None, 0.0); assert_eq!(b.body_offset(&c, &st, q, 0.0), [0.0, 0.0]);
        b.insertion = 300.0; let st2 = b.state(None, 0.0); let o = b.body_offset(&c, &st2, q, 0.0); assert!(o[1] > 1.0, "{o:?}");   // pushed away from the opening
        let poly = b.hide_polygon().unwrap(); assert!(crate::tabs::rig2d::masks::point_in_poly(&poly, [200.0, 5.0]) && !crate::tabs::rig2d::masks::point_in_poly(&poly, [100.0, 5.0]));
    }
    #[test] fn axis_fit() { let v: Vec<V2> = (0..20).flat_map(|i| [[i as f32 * 10.0, 5.0], [i as f32 * 10.0, -5.0]]).collect(); let (_, d, lo, hi) = fit_axis(&v); assert!(d[0].abs() > 0.99 && (hi - lo - 190.0).abs() < 1.0); }
}
