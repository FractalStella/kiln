//! "Animate this texture": a handful of friendly effects (scroll / ripple / pulse / flicker / flipbook / spin / blink / breathe).
//! Settings are stored per texture in the project (`paint/anims.json`) together with the equivalent node graph in the web NODES-tab
//! format (`{nodes:[{id,type,x,y,p,in}], out:{cols,rows,glow}}`), so any other tab can consume either form.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const TAU: f64 = std::f64::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind { None, Scroll, Water, Pulse, Flicker, Flipbook, Spin, Blink, Breathe }
pub const KINDS: [(Kind, &str, &str); 9] = [
    (Kind::None, "None", "Static texture."),
    (Kind::Scroll, "Scroll", "Slides in a direction - conveyor belts, flowing water, clouds."),
    (Kind::Water, "Ripple", "Gentle wobbling and breathing - water, lava, heat haze."),
    (Kind::Pulse, "Pulse glow", "Glows brighter and dimmer - crystals, runes, screens."),
    (Kind::Flicker, "Flicker", "Random brightness jitter - fire, torches, faulty lights."),
    (Kind::Flipbook, "Flipbook", "Plays a grid of frames like a sprite sheet (set columns x rows)."),
    (Kind::Spin, "Spin", "Rotates the texture - fans, portals, radar."),
    (Kind::Blink, "Blink", "Fades in and out - warning lights, ghosts."),
    (Kind::Breathe, "Breathe", "Zooms in and out slowly - pulsing organic surfaces."),
];

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct QuickAnim { pub kind: Kind, pub speed: f32, pub strength: f32, pub dir_x: i32, pub dir_y: i32, pub cols: u32, pub rows: u32, pub fps: f32, pub spin: i32 }
impl Default for QuickAnim { fn default() -> Self { Self { kind: Kind::None, speed: 1.0, strength: 0.5, dir_x: 1, dir_y: 0, cols: 4, rows: 4, fps: 8.0, spin: 1 } } }

/// Output ports of the animation (same names as the OUTPUT node in the web NODES tab).
#[derive(Clone, Copy, Debug)]
pub struct Vals { pub off_x: f32, pub off_y: f32, pub scale: f32, pub rotate: f32, pub bright: f32, pub glow: f32, pub alpha: f32, pub frame: f32 }
impl Default for Vals { fn default() -> Self { Self { off_x: 0.0, off_y: 0.0, scale: 1.0, rotate: 0.0, bright: 1.0, glow: 0.0, alpha: 1.0, frame: 0.0 } } }

fn fract(x: f64) -> f64 { x - x.floor() }
fn hash(v: f64) -> f64 { fract((v * 127.1).sin() * 43758.5453) }
fn vnoise(x: f64) -> f64 { let i = x.floor(); let mut f = fract(x); f = f * f * (3.0 - 2.0 * f); hash(i) + (hash(i + 1.0) - hash(i)) * f }
#[derive(Clone, Copy)] enum Wave { Sine, Square, Noise }
fn wave(kind: Wave, x: f64) -> f64 { match kind { Wave::Square => if fract(x) < 0.5 { 1.0 } else { -1.0 }, Wave::Noise => vnoise(x) * 2.0 - 1.0, Wave::Sine => (TAU * x).sin() } }
/// Wave node: `wave(t * freq + phase) * amp + bias`.
fn w(kind: Wave, t: f64, freq: f64, amp: f64, phase: f64, bias: f64) -> f32 { (wave(kind, t * freq + phase) * amp + bias) as f32 }

impl QuickAnim {
    pub fn eval(&self, t: f64) -> Vals {
        let (sp, st) = (self.speed as f64, self.strength as f64); let mut v = Vals::default();
        match self.kind {
            Kind::None => {}
            Kind::Scroll => { let tn = t * 0.25 * sp; if self.dir_x != 0 { v.off_x = (tn * -(self.dir_x as f64)) as f32; } if self.dir_y != 0 { v.off_y = (tn * -(self.dir_y as f64)) as f32; } }
            Kind::Water => { v.off_x = w(Wave::Sine, t, 0.3 * sp, 0.04 * st, 0.0, 0.0); v.off_y = w(Wave::Sine, t, 0.23 * sp, 0.04 * st, 0.25, 0.0); v.scale = w(Wave::Sine, t, 0.15 * sp, 0.16 * st, 0.0, 1.0); }
            Kind::Pulse => v.glow = w(Wave::Sine, t, 0.5 * sp, st, 0.0, st),
            Kind::Flicker => v.bright = w(Wave::Noise, t, 12.0 * sp, 0.3 * st, 0.0, 1.0 - 0.3 * st),
            Kind::Flipbook => v.frame = (t * self.fps as f64).floor() as f32,
            Kind::Spin => v.rotate = (t * 0.1 * sp * if self.spin >= 0 { 1.0 } else { -1.0 }) as f32,
            Kind::Blink => v.alpha = w(Wave::Square, t, sp, 0.5 * st, 0.0, 1.0 - 0.5 * st),
            Kind::Breathe => v.scale = w(Wave::Sine, t, 0.25 * sp, 0.3 * st, 0.0, 1.0),
        }
        v
    }
    pub fn grid(&self) -> (u32, u32) { if self.kind == Kind::Flipbook { (self.cols.max(1), self.rows.max(1)) } else { (1, 1) } }

    /// Equivalent node graph in the web NODES-tab JSON format (None -> no graph).
    pub fn graph_json(&self) -> Option<Value> {
        let mut nodes: Vec<Value> = vec![]; let mut out = serde_json::Map::new(); let mut n = 0;
        let mut add = |ty: &str, x: i32, y: i32, p: Value, inp: Value| -> String { n += 1; let id = format!("n{n}"); nodes.push(json!({"id": id, "type": ty, "x": x, "y": y, "p": p, "in": inp})); id };
        let (sp, st) = (self.speed, self.strength);
        let wv = |add: &mut dyn FnMut(&str, i32, i32, Value, Value) -> String, x, y, kind: &str, freq: f32, amp: f32, phase: f32, bias: f32| add("wave", x, y, json!({"kind": kind, "freq": freq, "amp": amp, "phase": phase, "bias": bias}), json!({}));
        let (mut cols, mut rows) = (1, 1);
        match self.kind {
            Kind::None => return None,
            Kind::Scroll => { let t = add("time", 40, 60, json!({"speed": 0.25 * sp}), json!({}));
                if self.dir_x != 0 { out.insert("offX".into(), json!(add("math", 250, 20, json!({"op": "mul", "a": 0, "b": -self.dir_x}), json!({"a": t})))); }
                if self.dir_y != 0 { out.insert("offY".into(), json!(add("math", 250, 190, json!({"op": "mul", "a": 0, "b": -self.dir_y}), json!({"a": t})))); } }
            Kind::Water => { out.insert("offX".into(), json!(wv(&mut add, 200, 10, "sine", 0.3 * sp, 0.04 * st, 0.0, 0.0))); out.insert("offY".into(), json!(wv(&mut add, 200, 280, "sine", 0.23 * sp, 0.04 * st, 0.25, 0.0))); out.insert("scale".into(), json!(wv(&mut add, 200, 550, "sine", 0.15 * sp, 0.16 * st, 0.0, 1.0))); }
            Kind::Pulse => { out.insert("glow".into(), json!(wv(&mut add, 210, 60, "sine", 0.5 * sp, st, 0.0, st))); }
            Kind::Flicker => { out.insert("bright".into(), json!(wv(&mut add, 210, 60, "noise", 12.0 * sp, 0.3 * st, 0.0, 1.0 - 0.3 * st))); }
            Kind::Flipbook => { let t = add("time", 40, 80, json!({"speed": self.fps}), json!({})); out.insert("frame".into(), json!(add("floor", 270, 90, json!({}), json!({"in": t})))); cols = self.cols.max(1); rows = self.rows.max(1); }
            Kind::Spin => { out.insert("rotate".into(), json!(add("time", 40, 60, json!({"speed": 0.1 * sp * if self.spin >= 0 { 1.0 } else { -1.0 }}), json!({})))); }
            Kind::Blink => { out.insert("alpha".into(), json!(wv(&mut add, 210, 60, "square", sp, 0.5 * st, 0.0, 1.0 - 0.5 * st))); }
            Kind::Breathe => { out.insert("scale".into(), json!(wv(&mut add, 210, 60, "sine", 0.25 * sp, 0.3 * st, 0.0, 1.0))); }
        }
        nodes.push(json!({"id": "out", "type": "out", "x": 560, "y": 40, "p": {}, "in": Value::Object(out)}));
        Some(json!({"nodes": nodes, "out": {"cols": cols, "rows": rows, "glow": "#ffcf6a"}, "quick": self}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn scroll_moves_opposite_direction() { let a = QuickAnim { kind: Kind::Scroll, dir_x: 1, ..Default::default() }; assert!((a.eval(4.0).off_x + 1.0).abs() < 1e-6); assert_eq!(a.eval(4.0).off_y, 0.0); }
    #[test] fn flipbook_steps() { let a = QuickAnim { kind: Kind::Flipbook, fps: 8.0, ..Default::default() }; assert_eq!(a.eval(0.5).frame, 4.0); assert_eq!(a.grid(), (4, 4)); }
    #[test] fn graph_has_output_node() { for (k, ..) in KINDS { let a = QuickAnim { kind: k, ..Default::default() }; match a.graph_json() { None => assert_eq!(k, Kind::None), Some(g) => assert!(g["nodes"].as_array().unwrap().iter().any(|n| n["id"] == "out")) } } }
    #[test] fn blink_stays_in_range() { let a = QuickAnim { kind: Kind::Blink, ..Default::default() }; for i in 0..50 { let v = a.eval(i as f64 * 0.13).alpha; assert!((0.0..=1.0).contains(&v)); } }
}
