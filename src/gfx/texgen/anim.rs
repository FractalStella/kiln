use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fmt::Write as _,
    sync::{Mutex, OnceLock},
};

pub const TAU: f32 = std::f32::consts::TAU;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Ty {
    Time,
    Const,
    Wave,
    Math,
    Clamp,
    Remap,
    Abs,
    Floor,
    Mix,
    Out,
}
pub const ADDABLE: &[Ty] = &[Ty::Time, Ty::Const, Ty::Wave, Ty::Math, Ty::Mix, Ty::Clamp, Ty::Remap, Ty::Abs, Ty::Floor];

#[derive(Clone, Copy)]
pub enum Dflt {
    Time,
    Param(usize),
    Const(f32),
}
pub struct InDef {
    pub label: &'static str,
    pub d: Dflt,
}
pub struct PDef {
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub def: f32,
}
pub struct NDef {
    pub label: &'static str,
    pub group: &'static str,
    pub color: [u8; 3],
    pub inputs: &'static [InDef],
    pub params: &'static [PDef],
    pub sels: &'static [&'static str],
    pub sel_label: &'static str,
}
const fn pd(label: &'static str, min: f32, max: f32, step: f32, def: f32) -> PDef {
    PDef { label, min, max, step, def }
}
const fn ind(label: &'static str, d: Dflt) -> InDef {
    InDef { label, d }
}
const BLUE: [u8; 3] = [31, 95, 214];
const ORANGE: [u8; 3] = [232, 64, 12];
const PURPLE: [u8; 3] = [109, 74, 168];
const DARK: [u8; 3] = [60, 52, 42];
pub const OUT_PORTS: [&str; 8] = ["offset X", "offset Y", "scale", "rotate (turns)", "brightness", "glow", "alpha", "frame"];
pub const OUT_DEF: [f32; 8] = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0];
pub const WAVE_KINDS: &[&str] = &["sine", "triangle", "saw", "square", "noise"];
pub const MATH_OPS: &[&str] = &["add", "sub", "mul", "div", "min", "max", "pow", "mod"];

pub fn ndef(t: Ty) -> &'static NDef {
    static TIME: NDef = NDef {
        label: "Time",
        group: "Inputs",
        color: BLUE,
        inputs: &[],
        params: &[pd("speed", -16.0, 16.0, 0.05, 1.0)],
        sels: &[],
        sel_label: "",
    };
    static CONST: NDef = NDef {
        label: "Value",
        group: "Inputs",
        color: BLUE,
        inputs: &[],
        params: &[pd("value", -1000.0, 1000.0, 0.05, 0.0)],
        sels: &[],
        sel_label: "",
    };
    static WAVE: NDef = NDef {
        label: "Wave",
        group: "Waves",
        color: ORANGE,
        inputs: &[ind("in (time)", Dflt::Time)],
        params: &[
            pd("freq", -64.0, 64.0, 0.05, 1.0),
            pd("amp", -100.0, 100.0, 0.05, 1.0),
            pd("phase", -8.0, 8.0, 0.05, 0.0),
            pd("bias", -100.0, 100.0, 0.05, 0.0),
        ],
        sels: WAVE_KINDS,
        sel_label: "shape",
    };
    static MATH: NDef = NDef {
        label: "Math",
        group: "Math",
        color: PURPLE,
        inputs: &[ind("A", Dflt::Param(0)), ind("B", Dflt::Param(1))],
        params: &[pd("A", -1000.0, 1000.0, 0.05, 0.0), pd("B", -1000.0, 1000.0, 0.05, 1.0)],
        sels: MATH_OPS,
        sel_label: "op",
    };
    static CLAMP: NDef = NDef {
        label: "Clamp",
        group: "Math",
        color: PURPLE,
        inputs: &[ind("in", Dflt::Const(0.0))],
        params: &[pd("min", -1000.0, 1000.0, 0.05, 0.0), pd("max", -1000.0, 1000.0, 0.05, 1.0)],
        sels: &[],
        sel_label: "",
    };
    static REMAP: NDef = NDef {
        label: "Remap",
        group: "Math",
        color: PURPLE,
        inputs: &[ind("in", Dflt::Const(0.0))],
        params: &[
            pd("in min", -1000.0, 1000.0, 0.05, -1.0),
            pd("in max", -1000.0, 1000.0, 0.05, 1.0),
            pd("out min", -1000.0, 1000.0, 0.05, 0.0),
            pd("out max", -1000.0, 1000.0, 0.05, 1.0),
        ],
        sels: &[],
        sel_label: "",
    };
    static ABS: NDef =
        NDef { label: "Abs", group: "Math", color: PURPLE, inputs: &[ind("in", Dflt::Const(0.0))], params: &[], sels: &[], sel_label: "" };
    static FLOOR: NDef = NDef {
        label: "Floor",
        group: "Math",
        color: PURPLE,
        inputs: &[ind("in", Dflt::Const(0.0))],
        params: &[],
        sels: &[],
        sel_label: "",
    };
    static MIX: NDef = NDef {
        label: "Mix",
        group: "Math",
        color: PURPLE,
        inputs: &[ind("A", Dflt::Param(0)), ind("B", Dflt::Param(1)), ind("T", Dflt::Param(2))],
        params: &[pd("A", -1000.0, 1000.0, 0.05, 0.0), pd("B", -1000.0, 1000.0, 0.05, 1.0), pd("T", -1000.0, 1000.0, 0.05, 0.5)],
        sels: &[],
        sel_label: "",
    };
    static OUT: NDef = NDef {
        label: "Output",
        group: "Output",
        color: DARK,
        inputs: &[
            ind("offset X", Dflt::Const(0.0)),
            ind("offset Y", Dflt::Const(0.0)),
            ind("scale", Dflt::Const(1.0)),
            ind("rotate (turns)", Dflt::Const(0.0)),
            ind("brightness", Dflt::Const(1.0)),
            ind("glow", Dflt::Const(0.0)),
            ind("alpha", Dflt::Const(1.0)),
            ind("frame", Dflt::Const(0.0)),
        ],
        params: &[],
        sels: &[],
        sel_label: "",
    };
    match t {
        Ty::Time => &TIME,
        Ty::Const => &CONST,
        Ty::Wave => &WAVE,
        Ty::Math => &MATH,
        Ty::Clamp => &CLAMP,
        Ty::Remap => &REMAP,
        Ty::Abs => &ABS,
        Ty::Floor => &FLOOR,
        Ty::Mix => &MIX,
        Ty::Out => &OUT,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Node {
    pub id: u32,
    pub ty: Ty,
    pub x: f32,
    pub y: f32,
    pub p: [f32; 5],
    pub sel: u8,
    pub inp: [Option<u32>; 8],
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub next_id: u32,
    pub cols: u32,
    pub rows: u32,
    pub glow: [u8; 3],
    #[serde(default)]
    pub quick: Option<QuickOpts>,
    #[serde(default)]
    pub layout: crate::ui::nodekit::Layout,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Outs {
    pub off_x: f32,
    pub off_y: f32,
    pub scale: f32,
    pub rotate: f32,
    pub bright: f32,
    pub glow: f32,
    pub alpha: f32,
    pub frame: f32,
}
impl Outs {
    pub fn idle() -> Self {
        Outs { off_x: 0.0, off_y: 0.0, scale: 1.0, rotate: 0.0, bright: 1.0, glow: 0.0, alpha: 1.0, frame: 0.0 }
    }
    pub fn as_array(&self) -> [f32; 8] {
        [self.off_x, self.off_y, self.scale, self.rotate, self.bright, self.glow, self.alpha, self.frame]
    }
    fn from_array(a: [f32; 8]) -> Self {
        Outs { off_x: a[0], off_y: a[1], scale: a[2], rotate: a[3], bright: a[4], glow: a[5], alpha: a[6], frame: a[7] }
    }
}

pub const OUT_ID: u32 = 0;
#[derive(Clone, Debug, Default)]
pub struct GodotLook {
    pub cull_off: bool,
    pub unshaded: bool,
    pub alpha: u8,
}
impl Graph {
    pub fn new_empty() -> Graph {
        let mut g = Graph { nodes: vec![], next_id: 1, cols: 1, rows: 1, glow: [255, 207, 106], quick: None, layout: Default::default() };
        g.nodes.push(Node { id: OUT_ID, ty: Ty::Out, x: 560.0, y: 40.0, p: [0.0; 5], sel: 0, inp: [None; 8] });
        g
    }
    pub fn add(&mut self, ty: Ty, x: f32, y: f32) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let mut p = [0.0; 5];
        for (i, d) in ndef(ty).params.iter().enumerate() {
            p[i] = d.def;
        }
        self.nodes.push(Node { id, ty, x, y, p, sel: 0, inp: [None; 8] });
        id
    }
    fn add_with(&mut self, ty: Ty, x: f32, y: f32, p: &[(usize, f32)], sel: u8, inp: &[(usize, u32)]) -> u32 {
        let id = self.add(ty, x, y);
        let n = self.node_mut(id).unwrap();
        for (i, v) in p {
            n.p[*i] = *v;
        }
        n.sel = sel;
        for (i, s) in inp {
            n.inp[*i] = Some(*s);
        }
        id
    }
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn node_mut(&mut self, id: u32) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }
    pub fn set_out(&mut self, port: usize, src: u32) {
        if let Some(o) = self.node_mut(OUT_ID) {
            o.inp[port] = Some(src);
        }
    }
    pub fn remove(&mut self, id: u32) {
        if id == OUT_ID {
            return;
        }
        self.nodes.retain(|n| n.id != id);
        self.layout.forget(id);
        for n in &mut self.nodes {
            for s in n.inp.iter_mut() {
                if *s == Some(id) {
                    *s = None;
                }
            }
        }
    }
    pub fn flipbook_on(&self) -> bool {
        self.cols * self.rows > 1
    }
    pub fn upstream(&self, id: u32, seen: &mut Vec<u32>) {
        if seen.contains(&id) {
            return;
        }
        seen.push(id);
        if let Some(n) = self.node(id) {
            for s in n.inp.iter().flatten() {
                self.upstream(*s, seen);
            }
        }
    }
    pub fn would_cycle(&self, from: u32, to: u32) -> bool {
        if from == to {
            return true;
        }
        let mut s = vec![];
        self.upstream(from, &mut s);
        s.contains(&to)
    }

    pub fn preset(key: &str) -> Graph {
        let mut g = Graph::new_empty();
        match key {
            "scroll" => {
                let t = g.add_with(Ty::Time, 60.0, 60.0, &[(0, 0.25)], 0, &[]);
                g.set_out(0, t);
            }
            "diagonal" => {
                let t = g.add_with(Ty::Time, 60.0, 90.0, &[(0, 0.2)], 0, &[]);
                g.set_out(0, t);
                g.set_out(1, t);
            }
            "water" => {
                let a = g.add_with(Ty::Wave, 200.0, 10.0, &[(0, 0.3), (1, 0.02)], 0, &[]);
                let b = g.add_with(Ty::Wave, 200.0, 280.0, &[(0, 0.23), (2, 0.25), (1, 0.02)], 0, &[]);
                let c = g.add_with(Ty::Wave, 200.0, 550.0, &[(0, 0.15), (1, 0.08), (3, 1.0)], 0, &[]);
                g.set_out(0, a);
                g.set_out(1, b);
                g.set_out(2, c);
            }
            "pulse" => {
                let w = g.add_with(Ty::Wave, 210.0, 60.0, &[(0, 0.5), (1, 0.5), (3, 0.5)], 0, &[]);
                g.set_out(5, w);
            }
            "flicker" => {
                let w = g.add_with(Ty::Wave, 210.0, 60.0, &[(0, 12.0), (1, 0.15), (3, 0.85)], 4, &[]);
                g.set_out(4, w);
            }
            "flipbook" => {
                let t = g.add_with(Ty::Time, 40.0, 80.0, &[(0, 8.0)], 0, &[]);
                let f = g.add_with(Ty::Floor, 270.0, 90.0, &[], 0, &[(0, t)]);
                g.set_out(7, f);
                g.cols = 4;
                g.rows = 4;
            }
            "spin" => {
                let t = g.add_with(Ty::Time, 60.0, 60.0, &[(0, 0.1)], 0, &[]);
                g.set_out(3, t);
            }
            "blink" => {
                let w = g.add_with(Ty::Wave, 210.0, 60.0, &[(0, 1.0), (1, 0.5), (3, 0.5)], 3, &[]);
                g.set_out(6, w);
            }
            _ => {}
        }
        g
    }

    fn input(&self, n: &Node, port: usize, t: f32, memo: &mut HashMap<u32, f32>, stack: &mut Vec<u32>) -> f32 {
        let d = &ndef(n.ty).inputs[port];
        if let Some(src) = n.inp[port] {
            if self.node(src).is_some() {
                return self.val(src, t, memo, stack);
            }
        }
        match d.d {
            Dflt::Time => t,
            Dflt::Param(i) => n.p[i],
            Dflt::Const(c) => c,
        }
    }
    fn val(&self, id: u32, t: f32, memo: &mut HashMap<u32, f32>, stack: &mut Vec<u32>) -> f32 {
        if let Some(v) = memo.get(&id) {
            return *v;
        }
        let Some(n) = self.node(id) else { return 0.0 };
        if stack.contains(&id) {
            return 0.0;
        }
        stack.push(id);
        let p = n.p;
        let v = match n.ty {
            Ty::Time => t * p[0],
            Ty::Const => p[0],
            Ty::Wave => {
                let x = self.input(n, 0, t, memo, stack) * p[0] + p[2];
                wave_value(n.sel, x) * p[1] + p[3]
            }
            Ty::Math => {
                let a = self.input(n, 0, t, memo, stack);
                let b = self.input(n, 1, t, memo, stack);
                math_op(n.sel, a, b)
            }
            Ty::Clamp => self.input(n, 0, t, memo, stack).max(p[0]).min(p[1]),
            Ty::Remap => {
                let d = if p[1] - p[0] == 0.0 { 1.0 } else { p[1] - p[0] };
                p[2] + (self.input(n, 0, t, memo, stack) - p[0]) / d * (p[3] - p[2])
            }
            Ty::Abs => self.input(n, 0, t, memo, stack).abs(),
            Ty::Floor => self.input(n, 0, t, memo, stack).floor(),
            Ty::Mix => {
                let a = self.input(n, 0, t, memo, stack);
                let b = self.input(n, 1, t, memo, stack);
                let m = self.input(n, 2, t, memo, stack);
                a + (b - a) * m
            }
            Ty::Out => 0.0,
        };
        stack.pop();
        memo.insert(id, v);
        v
    }
    pub fn eval_node(&self, id: u32, t: f32) -> f32 {
        self.val(id, t, &mut HashMap::new(), &mut vec![])
    }
    pub fn eval(&self, t: f32) -> Outs {
        let mut memo = HashMap::new();
        let mut stack = vec![];
        let mut r = OUT_DEF;
        if let Some(o) = self.node(OUT_ID) {
            for k in 0..8 {
                if let Some(s) = o.inp[k] {
                    if self.node(s).is_some() {
                        r[k] = self.val(s, t, &mut memo, &mut stack);
                    }
                }
            }
        }
        Outs::from_array(r)
    }

    pub fn topo(&self) -> Option<Vec<u32>> {
        let mut order = vec![];
        let mut st: HashMap<u32, u8> = HashMap::new();
        fn dfs(g: &Graph, id: u32, st: &mut HashMap<u32, u8>, order: &mut Vec<u32>) -> bool {
            match st.get(&id) {
                Some(2) => return true,
                Some(1) => return false,
                _ => {}
            }
            st.insert(id, 1);
            if let Some(n) = g.node(id) {
                for s in n.inp.iter().flatten() {
                    if g.node(*s).is_some() && !dfs(g, *s, st, order) {
                        return false;
                    }
                }
            }
            st.insert(id, 2);
            if id != OUT_ID {
                order.push(id);
            }
            true
        }
        if let Some(o) = self.node(OUT_ID) {
            for s in o.inp.iter().flatten() {
                if self.node(*s).is_some() && !dfs(self, *s, &mut st, &mut order) {
                    return None;
                }
            }
        }
        Some(order)
    }
    pub fn compile(&self) -> Option<(String, Vec<f32>)> {
        let order = self.topo()?;
        if order.len() > 60 {
            return None;
        }
        let idx: HashMap<u32, usize> = order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let mut params = vec![0.0f32; 256];
        let mut s = String::new();
        let pp = |i: usize, j: usize| format!("A.p[{}u].{}", i * 2 + j / 4, ["x", "y", "z", "w"][j % 4]);
        s.push_str("fn eval_graph(t: f32) -> Outs {\n");
        for (i, id) in order.iter().enumerate() {
            let n = self.node(*id)?;
            for j in 0..5 {
                params[i * 8 + j] = n.p[j];
            }
            let inp = |port: usize| -> String {
                if let Some(src) = n.inp[port] {
                    if let Some(k) = idx.get(&src) {
                        return format!("n{k}");
                    }
                }
                match ndef(n.ty).inputs[port].d {
                    Dflt::Time => "t".into(),
                    Dflt::Param(j) => pp(i, j),
                    Dflt::Const(c) => fl(c),
                }
            };
            let e = match n.ty {
                Ty::Time => format!("t * {}", pp(i, 0)),
                Ty::Const => pp(i, 0),
                Ty::Wave => {
                    let x = format!("({} * {} + {})", inp(0), pp(i, 0), pp(i, 2));
                    let b = match n.sel {
                        1 => format!("(abs(fract({x} + 0.75) - 0.5) * 4.0 - 1.0)"),
                        2 => format!("(fract({x}) * 2.0 - 1.0)"),
                        3 => format!("select(-1.0, 1.0, fract({x}) < 0.5)"),
                        4 => format!("(k_noise({x}) * 2.0 - 1.0)"),
                        _ => format!("sin(6.28318530718 * {x})"),
                    };
                    format!("{b} * {} + {}", pp(i, 1), pp(i, 3))
                }
                Ty::Math => {
                    let (a, b) = (inp(0), inp(1));
                    match n.sel {
                        1 => format!("{a} - {b}"),
                        2 => format!("{a} * {b}"),
                        3 => format!("select({a} / {b}, 0.0, abs({b}) < 0.000001)"),
                        4 => format!("min({a}, {b})"),
                        5 => format!("max({a}, {b})"),
                        6 => format!("pow(max({a}, 0.0), {b})"),
                        7 => format!("select({a} - {b} * floor({a} / {b}), 0.0, abs({b}) < 0.000001)"),
                        _ => format!("{a} + {b}"),
                    }
                }
                Ty::Clamp => format!("min(max({}, {}), {})", inp(0), pp(i, 0), pp(i, 1)),
                Ty::Remap => format!(
                    "{} + ({} - {}) / select({} - {}, 1.0, {} == {}) * ({} - {})",
                    pp(i, 2),
                    inp(0),
                    pp(i, 0),
                    pp(i, 1),
                    pp(i, 0),
                    pp(i, 1),
                    pp(i, 0),
                    pp(i, 3),
                    pp(i, 2)
                ),
                Ty::Abs => format!("abs({})", inp(0)),
                Ty::Floor => format!("floor({})", inp(0)),
                Ty::Mix => format!("mix({}, {}, {})", inp(0), inp(1), inp(2)),
                Ty::Out => "0.0".into(),
            };
            let _ = writeln!(s, "    let n{i}: f32 = {e};");
        }
        let o = self.node(OUT_ID)?;
        let mut outs = vec![];
        for k in 0..8 {
            outs.push(match o.inp[k].and_then(|x| idx.get(&x)) {
                Some(i) => format!("n{i}"),
                None => fl(OUT_DEF[k]),
            });
        }
        let _ = writeln!(s, "    return Outs({});\n}}", outs.join(", "));
        Some((s, params))
    }

    pub fn godot_shader(&self, name: &str) -> Option<String> {
        self.godot_shader_look(name, None)
    }
    pub fn godot_shader_look(&self, name: &str, look: Option<&GodotLook>) -> Option<String> {
        let order = self.topo()?;
        let o = self.node(OUT_ID)?;
        let nm = |id: u32| format!("n_{id}");
        let r = |n: &Node, port: usize| -> String {
            if let Some(src) = n.inp[port] {
                if self.node(src).is_some() {
                    return nm(src);
                }
            }
            match ndef(n.ty).inputs[port].d {
                Dflt::Time => "TIME".into(),
                Dflt::Param(j) => fl(n.p[j]),
                Dflt::Const(c) => fl(c),
            }
        };
        let mut l = vec![format!("// Generated by KILN: animated texture \"{name}\""), "shader_type spatial;".into(), String::new(),
            "uniform sampler2D albedo_tex : source_color, filter_nearest, repeat_enable;".into(), "uniform vec4 albedo : source_color = vec4(1.0);".into(), "uniform vec3 glow_color : source_color = vec3(1.0);".into(),
            format!("uniform float flip_cols = {};", fl(self.cols.max(1) as f32)), format!("uniform float flip_rows = {};", fl(self.rows.max(1) as f32)), String::new(),
            "float k_hash(float v) { return fract(sin(v * 127.1) * 43758.5453); }".into(),
            "float k_noise(float x) { float i = floor(x); float fr = fract(x); fr = fr * fr * (3.0 - 2.0 * fr); return mix(k_hash(i), k_hash(i + 1.0), fr); }".into(), String::new(), "void fragment() {".into()];
        for id in &order {
            let n = self.node(*id)?;
            let p = n.p;
            let e = match n.ty {
                Ty::Time => format!("TIME * {}", fl(p[0])),
                Ty::Const => fl(p[0]),
                Ty::Wave => {
                    let x = format!("({} * {} + {})", r(n, 0), fl(p[0]), fl(p[2]));
                    let b = match n.sel {
                        1 => format!("(abs(fract({x} + 0.75) - 0.5) * 4.0 - 1.0)"),
                        2 => format!("(fract({x}) * 2.0 - 1.0)"),
                        3 => format!("(fract({x}) < 0.5 ? 1.0 : -1.0)"),
                        4 => format!("(k_noise({x}) * 2.0 - 1.0)"),
                        _ => format!("sin(6.28318530718 * {x})"),
                    };
                    format!("{b} * {} + {}", fl(p[1]), fl(p[3]))
                }
                Ty::Math => {
                    let (a, b) = (r(n, 0), r(n, 1));
                    match n.sel {
                        1 => format!("{a} - {b}"),
                        2 => format!("{a} * {b}"),
                        3 => format!("(abs({b}) < 0.000001 ? 0.0 : {a} / {b})"),
                        4 => format!("min({a}, {b})"),
                        5 => format!("max({a}, {b})"),
                        6 => format!("pow(max({a}, 0.0), {b})"),
                        7 => format!("(abs({b}) < 0.000001 ? 0.0 : {a} - {b} * floor({a} / {b}))"),
                        _ => format!("{a} + {b}"),
                    }
                }
                Ty::Clamp => format!("clamp({}, {}, {})", r(n, 0), fl(p[0]), fl(p[1])),
                Ty::Remap => format!(
                    "{} + ({} - {}) / {} * {}",
                    fl(p[2]),
                    r(n, 0),
                    fl(p[0]),
                    fl(if p[1] - p[0] == 0.0 { 1.0 } else { p[1] - p[0] }),
                    fl(p[3] - p[2])
                ),
                Ty::Abs => format!("abs({})", r(n, 0)),
                Ty::Floor => format!("floor({})", r(n, 0)),
                Ty::Mix => format!("mix({}, {}, {})", r(n, 0), r(n, 1), r(n, 2)),
                Ty::Out => "0.0".into(),
            };
            l.push(format!("\tfloat {} = {};", nm(*id), e));
        }
        let port = |k: usize| -> String {
            match o.inp[k] {
                Some(s) if self.node(s).is_some() => nm(s),
                _ => fl(OUT_DEF[k]),
            }
        };
        let alpha_on = o.inp[6].is_some_and(|s| self.node(s).is_some());
        for (v, k) in
            [("o_offx", 0), ("o_offy", 1), ("o_scale", 2), ("o_rotate", 3), ("o_bright", 4), ("o_glow", 5), ("o_alpha", 6), ("o_frame", 7)]
        {
            l.push(format!("\tfloat {v} = {};", port(k)));
        }
        if self.flipbook_on() {
            l.extend([
                "\tfloat fcount = flip_cols * flip_rows;".to_string(),
                "\tfloat fidx = mod(mod(floor(o_frame), fcount) + fcount, fcount);".into(),
                "\tvec2 uv = (UV + vec2(floor(mod(fidx, flip_cols)), floor(fidx / flip_cols))) / vec2(flip_cols, flip_rows);".into(),
            ]);
        } else {
            l.extend([
                "\tfloat ang = o_rotate * 6.28318530718;".to_string(),
                "\tvec2 p = (UV - 0.5) / max(o_scale, 0.0001);".into(),
                "\tvec2 uv = vec2(cos(ang) * p.x - sin(ang) * p.y, sin(ang) * p.x + cos(ang) * p.y) + 0.5 + vec2(o_offx, o_offy);".into(),
            ]);
        }
        l.extend([
            "\tvec4 tex = texture(albedo_tex, uv);".to_string(),
            "\tvec3 col = tex.rgb * albedo.rgb * COLOR.rgb * o_bright;".into(),
            "\tALBEDO = col;".into(),
        ]);
        let a = if alpha_on { "tex.a * albedo.a * clamp(o_alpha, 0.0, 1.0)" } else { "tex.a * albedo.a" };
        match look {
            None => {
                l.push("\tEMISSION = glow_color * o_glow;".into());
                if alpha_on {
                    l.push(format!("\tALPHA = {a};"));
                }
            }
            Some(lk) => {
                l.push("\tEMISSION = glow_color * o_glow + emission_color * emission_energy;".into());
                l.push("\tROUGHNESS = roughness;".into());
                l.push("\tMETALLIC = metallic;".into());
                match lk.alpha {
                    1 => {
                        l.push(format!("\tALPHA = {a};"));
                        l.push("\tALPHA_SCISSOR_THRESHOLD = alpha_cutoff;".into());
                    }
                    2 => l.push(format!("\tALPHA = {a};")),
                    _ => {
                        if alpha_on {
                            l.push(format!("\tALPHA = {a};"));
                        }
                    }
                }
                let mut modes = vec![];
                if lk.cull_off {
                    modes.push("cull_disabled");
                }
                if lk.unshaded {
                    modes.push("unshaded");
                }
                if lk.alpha == 2 {
                    modes.push("depth_prepass_alpha");
                }
                let at = l.iter().position(|x| x.starts_with("uniform sampler2D albedo_tex")).unwrap_or(3);
                l.insert(at, "uniform float alpha_cutoff = 0.5;\nuniform vec3 emission_color : source_color = vec3(0.0);\nuniform float emission_energy = 1.0;\nuniform float roughness = 1.0;\nuniform float metallic = 0.0;".into());
                if !modes.is_empty() {
                    l.insert(2, format!("render_mode {};", modes.join(", ")));
                }
            }
        }
        l.push("}".into());
        l.push(String::new());
        Some(l.join("\n"))
    }
}
fn fl(v: f32) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let s = format!("{v:?}");
    if s.contains('e') || s.contains('E') { format!("{v:.8}") } else { s }
}
fn fract(x: f32) -> f32 {
    x - x.floor()
}
fn k_hash(v: f32) -> f32 {
    fract((v * 127.1).sin() * 43758.5453)
}
fn k_noise(x: f32) -> f32 {
    let i = x.floor();
    let mut f = fract(x);
    f = f * f * (3.0 - 2.0 * f);
    let a = k_hash(i);
    a + (k_hash(i + 1.0) - a) * f
}
pub fn wave_value(kind: u8, x: f32) -> f32 {
    match kind {
        1 => (fract(x + 0.75) - 0.5).abs() * 4.0 - 1.0,
        2 => fract(x) * 2.0 - 1.0,
        3 => {
            if fract(x) < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        4 => k_noise(x) * 2.0 - 1.0,
        _ => (TAU * x).sin(),
    }
}
pub fn math_op(op: u8, a: f32, b: f32) -> f32 {
    match op {
        1 => a - b,
        2 => a * b,
        3 => {
            if b.abs() < 1e-6 {
                0.0
            } else {
                a / b
            }
        }
        4 => a.min(b),
        5 => a.max(b),
        6 => a.max(0.0).powf(b),
        7 => {
            if b.abs() < 1e-6 {
                0.0
            } else {
                a - b * (a / b).floor()
            }
        }
        _ => a + b,
    }
}

pub const EFFECTS: &[(&str, &str, &str)] = &[
    ("none", "None", "Static texture."),
    ("scroll", "Scroll", "Slides in a direction - conveyor belts, flowing water, clouds."),
    ("water", "Ripple", "Gentle wobbling and breathing - water, lava, heat haze."),
    ("pulse", "Pulse glow", "Glows brighter and dimmer - crystals, runes, screens."),
    ("flicker", "Flicker", "Random brightness jitter - fire, torches, faulty lights."),
    ("flipbook", "Flipbook", "Plays a grid of frames like a sprite sheet (set columns x rows)."),
    ("spin", "Spin", "Rotates the texture - fans, portals, radar."),
    ("blink", "Blink", "Fades in and out - warning lights, ghosts."),
    ("breathe", "Breathe", "Zooms in and out slowly - pulsing organic surfaces."),
];
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct QuickOpts {
    pub kind: String,
    pub speed: f32,
    pub strength: f32,
    pub dir_x: i32,
    pub dir_y: i32,
    pub cols: u32,
    pub rows: u32,
    pub fps: f32,
    pub spin: f32,
}
impl Default for QuickOpts {
    fn default() -> Self {
        QuickOpts { kind: "none".into(), speed: 1.0, strength: 0.5, dir_x: 1, dir_y: 0, cols: 4, rows: 4, fps: 8.0, spin: 1.0 }
    }
}
pub fn build_quick(o: &QuickOpts) -> Option<Graph> {
    let mut g = Graph::new_empty();
    let (sp, st) = (o.speed, o.strength);
    match o.kind.as_str() {
        "scroll" => {
            let t = g.add_with(Ty::Time, 40.0, 60.0, &[(0, 0.25 * sp)], 0, &[]);
            if o.dir_x != 0 {
                let m = g.add_with(Ty::Math, 250.0, 20.0, &[(1, -(o.dir_x as f32))], 2, &[(0, t)]);
                g.set_out(0, m);
            }
            if o.dir_y != 0 {
                let m = g.add_with(Ty::Math, 250.0, 190.0, &[(1, -(o.dir_y as f32))], 2, &[(0, t)]);
                g.set_out(1, m);
            }
        }
        "water" => {
            let a = g.add_with(Ty::Wave, 200.0, 10.0, &[(0, 0.3 * sp), (1, 0.04 * st)], 0, &[]);
            let b = g.add_with(Ty::Wave, 200.0, 280.0, &[(0, 0.23 * sp), (2, 0.25), (1, 0.04 * st)], 0, &[]);
            let c = g.add_with(Ty::Wave, 200.0, 550.0, &[(0, 0.15 * sp), (1, 0.16 * st), (3, 1.0)], 0, &[]);
            g.set_out(0, a);
            g.set_out(1, b);
            g.set_out(2, c);
        }
        "pulse" => {
            let w = g.add_with(Ty::Wave, 210.0, 60.0, &[(0, 0.5 * sp), (1, st), (3, st)], 0, &[]);
            g.set_out(5, w);
        }
        "flicker" => {
            let w = g.add_with(Ty::Wave, 210.0, 60.0, &[(0, 12.0 * sp), (1, 0.3 * st), (3, 1.0 - 0.3 * st)], 4, &[]);
            g.set_out(4, w);
        }
        "flipbook" => {
            let t = g.add_with(Ty::Time, 40.0, 60.0, &[(0, o.fps)], 0, &[]);
            let f = g.add_with(Ty::Floor, 270.0, 90.0, &[], 0, &[(0, t)]);
            g.set_out(7, f);
            g.cols = o.cols.max(1);
            g.rows = o.rows.max(1);
        }
        "spin" => {
            let t = g.add_with(Ty::Time, 40.0, 60.0, &[(0, 0.1 * sp * if o.spin >= 0.0 { 1.0 } else { -1.0 })], 0, &[]);
            g.set_out(3, t);
        }
        "blink" => {
            let w = g.add_with(Ty::Wave, 210.0, 60.0, &[(0, sp), (1, 0.5 * st), (3, 1.0 - 0.5 * st)], 3, &[]);
            g.set_out(6, w);
        }
        "breathe" => {
            let w = g.add_with(Ty::Wave, 210.0, 60.0, &[(0, 0.25 * sp), (1, 0.3 * st), (3, 1.0)], 0, &[]);
            g.set_out(2, w);
        }
        _ => return None,
    }
    g.quick = Some(o.clone());
    Some(g)
}

fn store() -> &'static Mutex<HashMap<u32, Graph>> {
    static S: OnceLock<Mutex<HashMap<u32, Graph>>> = OnceLock::new();
    S.get_or_init(Default::default)
}
pub fn store_has(id: u32) -> bool {
    store().lock().is_ok_and(|s| s.contains_key(&id))
}
pub fn store_get(id: u32) -> Option<Graph> {
    store().lock().ok()?.get(&id).cloned()
}
pub fn store_set(id: u32, g: Option<Graph>) {
    if let Ok(mut s) = store().lock() {
        match g {
            Some(g) => {
                s.insert(id, g);
            }
            None => {
                s.remove(&id);
            }
        }
    }
}
pub fn store_all() -> Vec<(u32, Graph)> {
    store()
        .lock()
        .map(|s| {
            let mut v: Vec<_> = s.iter().map(|(k, g)| (*k, g.clone())).collect();
            v.sort_by_key(|x| x.0);
            v
        })
        .unwrap_or_default()
}
pub fn store_replace(v: Vec<(u32, Graph)>) {
    if let Ok(mut s) = store().lock() {
        s.clear();
        for (k, g) in v {
            s.insert(k, g);
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/texgen/anim/tests.rs"]
mod tests;
