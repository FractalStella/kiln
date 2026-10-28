//! Spline bend + portal: a general deformer that makes a layer / group follow an editable path (its long axis is mapped onto the curve), with insertion depth,
//! stretch / squash compensation, ribbon twist, a travelling swelling and a pulse, plus an optional portal (aperture) that hides the part of the object beyond
//! the opening and pushes / dimples / ripples a surrounding body layer. Everything is a pure function of the parameters and the time (preview and exporters share it).
use crate::rig::{sample_keys, Anim, V2};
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
}
impl Default for Portal { fn default() -> Self { Portal { c: [0.0; 2], rx: 60.0, ry: 24.0, rot: 0.0, feather: 6.0, hide: true, body: None, push: 14.0, push_r: 120.0, dimple: 18.0, ripple: 4.0, ripple_freq: 0.12, depth_scale: 120.0 } } }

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
}
impl Default for Bend {
    fn default() -> Self { Bend { id: 0, name: "Bend path".into(), enabled: true, target: 0, path: vec![[0.0, 0.0], [100.0, 0.0]], smooth: true, origin: [0.0; 2], dir: [1.0, 0.0], s0: 0.0, s1: 100.0, flip: false,
        insertion: 100.0, length: 0.0, preserve: 0.5, twist: 0.0, bulge: 0.0, bulge_w: 60.0, bulge_pos: 0.0, bulge_speed: 0.0, squeeze: 0.0, squeeze_w: 40.0, pulse_amp: 0.0, pulse_hz: 1.0, portal: None, mask_id: None } }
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
    pub fn affects_body(&self, doc: &crate::doc::Doc, id: usize) -> bool { self.enabled && self.portal.as_ref().and_then(|p| p.body).is_some_and(|b| in_subtree(doc, id, b)) }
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
        let p = self.portal.as_ref()?; let curve = Curve::new(&self.path, self.smooth); let pa = curve.nearest(p.c); let (pos, tg) = curve.at(pa); let nrm = [-tg[1], tg[0]]; const B: f32 = 8000.0;
        Some(vec![[pos[0] + nrm[0] * B, pos[1] + nrm[1] * B], [pos[0] + nrm[0] * B + tg[0] * B, pos[1] + nrm[1] * B + tg[1] * B], [pos[0] - nrm[0] * B + tg[0] * B, pos[1] - nrm[1] * B + tg[1] * B], [pos[0] - nrm[0] * B, pos[1] - nrm[1] * B]])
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
