use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    None,
    Scroll,
    Water,
    Pulse,
    Flicker,
    Flipbook,
    Spin,
    Blink,
    Breathe,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct QuickAnim {
    pub kind: Kind,
    pub speed: f32,
    pub strength: f32,
    pub dir_x: i32,
    pub dir_y: i32,
    pub cols: u32,
    pub rows: u32,
    pub fps: f32,
    pub spin: i32,
}
impl Default for QuickAnim {
    fn default() -> Self {
        Self { kind: Kind::None, speed: 1.0, strength: 0.5, dir_x: 1, dir_y: 0, cols: 4, rows: 4, fps: 8.0, spin: 1 }
    }
}

impl QuickAnim {
    pub fn graph_json(&self) -> Option<Value> {
        let mut nodes: Vec<Value> = vec![];
        let mut out = serde_json::Map::new();
        let mut n = 0;
        let mut add = |ty: &str, x: i32, y: i32, p: Value, inp: Value| -> String {
            n += 1;
            let id = format!("n{n}");
            nodes.push(json!({"id": id, "type": ty, "x": x, "y": y, "p": p, "in": inp}));
            id
        };
        let (sp, st) = (self.speed, self.strength);
        let wv =
            |add: &mut dyn FnMut(&str, i32, i32, Value, Value) -> String, x, y, kind: &str, freq: f32, amp: f32, phase: f32, bias: f32| {
                add("wave", x, y, json!({"kind": kind, "freq": freq, "amp": amp, "phase": phase, "bias": bias}), json!({}))
            };
        let (mut cols, mut rows) = (1, 1);
        match self.kind {
            Kind::None => return None,
            Kind::Scroll => {
                let t = add("time", 40, 60, json!({"speed": 0.25 * sp}), json!({}));
                if self.dir_x != 0 {
                    out.insert("offX".into(), json!(add("math", 250, 20, json!({"op": "mul", "a": 0, "b": -self.dir_x}), json!({"a": t}))));
                }
                if self.dir_y != 0 {
                    out.insert(
                        "offY".into(),
                        json!(add("math", 250, 190, json!({"op": "mul", "a": 0, "b": -self.dir_y}), json!({"a": t}))),
                    );
                }
            }
            Kind::Water => {
                out.insert("offX".into(), json!(wv(&mut add, 200, 10, "sine", 0.3 * sp, 0.04 * st, 0.0, 0.0)));
                out.insert("offY".into(), json!(wv(&mut add, 200, 280, "sine", 0.23 * sp, 0.04 * st, 0.25, 0.0)));
                out.insert("scale".into(), json!(wv(&mut add, 200, 550, "sine", 0.15 * sp, 0.16 * st, 0.0, 1.0)));
            }
            Kind::Pulse => {
                out.insert("glow".into(), json!(wv(&mut add, 210, 60, "sine", 0.5 * sp, st, 0.0, st)));
            }
            Kind::Flicker => {
                out.insert("bright".into(), json!(wv(&mut add, 210, 60, "noise", 12.0 * sp, 0.3 * st, 0.0, 1.0 - 0.3 * st)));
            }
            Kind::Flipbook => {
                let t = add("time", 40, 80, json!({"speed": self.fps}), json!({}));
                out.insert("frame".into(), json!(add("floor", 270, 90, json!({}), json!({"in": t}))));
                cols = self.cols.max(1);
                rows = self.rows.max(1);
            }
            Kind::Spin => {
                out.insert(
                    "rotate".into(),
                    json!(add("time", 40, 60, json!({"speed": 0.1 * sp * if self.spin >= 0 { 1.0 } else { -1.0 }}), json!({}))),
                );
            }
            Kind::Blink => {
                out.insert("alpha".into(), json!(wv(&mut add, 210, 60, "square", sp, 0.5 * st, 0.0, 1.0 - 0.5 * st)));
            }
            Kind::Breathe => {
                out.insert("scale".into(), json!(wv(&mut add, 210, 60, "sine", 0.25 * sp, 0.3 * st, 0.0, 1.0)));
            }
        }
        nodes.push(json!({"id": "out", "type": "out", "x": 560, "y": 40, "p": {}, "in": Value::Object(out)}));
        Some(json!({"nodes": nodes, "out": {"cols": cols, "rows": rows, "glow": "#ffcf6a"}, "quick": self}))
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/anim/tests.rs"]
mod tests;
