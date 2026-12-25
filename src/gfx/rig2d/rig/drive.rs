use super::*;
use crate::gfx::rig2d::doc::{Doc, Id, Kind};
use serde::{Deserialize, Serialize};
use std::{cell::Cell, collections::HashMap};

thread_local! { static SKIP: Cell<Option<u32>> = const { Cell::new(None) }; }
pub fn set_skip(d: Option<u32>) {
    SKIP.with(|s| s.set(d));
}
pub fn skipped() -> Option<u32> {
    SKIP.with(|s| s.get())
}

pub fn step_value(keys: &[Key], t: f32) -> Option<f32> {
    if keys.is_empty() || t < keys[0].t - 1e-5 {
        return None;
    }
    let mut v = keys[0].v;
    for k in keys {
        if k.t <= t + 1e-5 { v = k.v } else { break }
    }
    Some(v)
}
pub fn set_step_key(keys: &mut Vec<Key>, t: f32, v: f32) {
    set_key(keys, t, v);
    if let Some(k) = keys.iter_mut().find(|k| (k.t - t).abs() < 1e-4) {
        k.e = Ease::Step;
    }
}
pub fn param_name(id: u32, axis: usize) -> String {
    if axis == 0 { format!("drv{id}") } else { format!("drv{id}y") }
}

#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct Switch {
    #[serde(default)]
    pub states: Vec<usize>,
    #[serde(default)]
    pub active: usize,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug, Default)]
pub enum Interp {
    #[default]
    Linear,
    Bezier,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub enum Prop {
    Node { id: usize, ch: Chan },
    Bone { id: u32, ch: Chan },
    Switch(usize),
    Visible(usize),
    Ffd(usize),
    Fx { node: usize, fx: u32, key: String },
    Liquid { node: usize, key: String },
    Effect(String),
}
impl Prop {
    pub fn discrete(&self) -> bool {
        matches!(self, Prop::Switch(_) | Prop::Visible(_))
    }
    pub fn node(&self) -> Option<usize> {
        match self {
            Prop::Node { id, .. }
            | Prop::Switch(id)
            | Prop::Visible(id)
            | Prop::Ffd(id)
            | Prop::Fx { node: id, .. }
            | Prop::Liquid { node: id, .. } => Some(*id),
            _ => None,
        }
    }
    pub fn label(&self, d: &Doc) -> String {
        let nn = |i: usize| d.nodes.get(i).map_or("?".to_string(), |n| n.name.clone());
        match self {
            Prop::Node { id, ch } => format!("{} . {}", nn(*id), ch.label()),
            Prop::Bone { id, ch } => format!("/{} . {}", d.bones.iter().find(|b| b.id == *id).map_or("?", |b| &b.name), ch.label()),
            Prop::Switch(i) => format!("{} . switch", nn(*i)),
            Prop::Visible(i) => format!("{} . visible", nn(*i)),
            Prop::Ffd(i) => format!("{} . mesh deform", nn(*i)),
            Prop::Fx { node, fx, key } => format!("{} . fx{fx} {key}", nn(*node)),
            Prop::Liquid { node, key } => format!("{} . liquid {key}", nn(*node)),
            Prop::Effect(n) => format!("effect {n}"),
        }
    }
}
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct Pt {
    pub i: usize,
    pub j: usize,
    pub v: Vec<f32>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct Binding {
    pub prop: Prop,
    #[serde(default)]
    pub interp: Interp,
    #[serde(default)]
    pub pts: Vec<Pt>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Drive {
    pub id: u32,
    pub name: String,
    pub two_d: bool,
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub def: [f32; 2],
    pub value: [f32; 2],
    pub kx: Vec<f32>,
    pub ky: Vec<f32>,
    pub binds: Vec<Binding>,
    pub anchor: Option<usize>,
    pub pos: [f32; 2],
    pub on_canvas: bool,
    pub size: f32,
}
impl Default for Drive {
    fn default() -> Self {
        Drive {
            id: 0,
            name: "Drive".into(),
            two_d: false,
            min: [0.0; 2],
            max: [1.0; 2],
            def: [0.0; 2],
            value: [0.0; 2],
            kx: vec![0.0, 1.0],
            ky: vec![0.0],
            binds: vec![],
            anchor: None,
            pos: [0.0; 2],
            on_canvas: false,
            size: 90.0,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct RigX {
    #[serde(default)]
    pub drives: Vec<Drive>,
    #[serde(default)]
    pub switches: HashMap<usize, Switch>,
    #[serde(default)]
    pub next_id: u32,
}

pub fn bracket(keys: &[f32], v: f32) -> (usize, usize, f32) {
    let n = keys.len();
    if n <= 1 {
        return (0, 0, 0.0);
    }
    if v <= keys[0] {
        return (0, 0, 0.0);
    }
    if v >= keys[n - 1] {
        return (n - 1, n - 1, 0.0);
    }
    let i = keys.iter().position(|k| *k > v).unwrap_or(n - 1).max(1);
    (i - 1, i, (v - keys[i - 1]) / (keys[i] - keys[i - 1]).max(1e-9))
}
fn shape(i: Interp, u: f32) -> f32 {
    if i == Interp::Bezier { u * u * (3.0 - 2.0 * u) } else { u }
}

impl Drive {
    pub fn new(id: u32, name: &str, two_d: bool, min: f32, def: f32, max: f32) -> Drive {
        let mut d =
            Drive { id, name: name.into(), two_d, min: [min; 2], max: [max; 2], def: [def; 2], value: [def; 2], ..Default::default() };
        d.kx = vec![min, def, max];
        d.kx.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        d.ky = if two_d { d.kx.clone() } else { vec![0.0] };
        d
    }
    pub fn clamp(&self, v: [f32; 2]) -> [f32; 2] {
        [
            v[0].clamp(self.min[0].min(self.max[0]), self.min[0].max(self.max[0])),
            v[1].clamp(self.min[1].min(self.max[1]), self.min[1].max(self.max[1])),
        ]
    }
    pub fn value_at(&self, anim: Option<&Anim>, t: f32) -> [f32; 2] {
        let mut v = self.value;
        if let Some(a) = anim {
            for ax in 0..2 {
                if let Some(k) = a.params.get(&param_name(self.id, ax)).filter(|k| !k.is_empty()) {
                    v[ax] = sample_keys(k, t, v[ax]);
                }
            }
        }
        self.clamp(v)
    }
    pub fn norm(&self, v: f32, ax: usize) -> f32 {
        ((v - self.min[ax]) / (self.max[ax] - self.min[ax]).abs().max(1e-9) * (self.max[ax] - self.min[ax]).signum()).clamp(0.0, 1.0)
    }
    pub fn denorm(&self, n: f32, ax: usize) -> f32 {
        self.min[ax] + (self.max[ax] - self.min[ax]) * n
    }
    pub fn nearest_cell(&self, v: [f32; 2]) -> (usize, usize) {
        let near =
            |keys: &[f32], x: f32| keys.iter().enumerate().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map_or(0, |(i, _)| i);
        (near(&self.kx, v[0]), if self.two_d { near(&self.ky, v[1]) } else { 0 })
    }
    pub fn on_key(&self, v: [f32; 2]) -> bool {
        let (i, j) = self.nearest_cell(v);
        (self.kx[i] - v[0]).abs() < 1e-4 && (!self.two_d || (self.ky[j] - v[1]).abs() < 1e-4)
    }
    pub fn add_key_pos(&mut self, ax: usize, v: f32) -> usize {
        let keys = if ax == 0 { &mut self.kx } else { &mut self.ky };
        if let Some(i) = keys.iter().position(|k| (*k - v).abs() < 1e-4) {
            return i;
        }
        let at = keys.iter().position(|k| *k > v).unwrap_or(keys.len());
        keys.insert(at, v);
        for b in &mut self.binds {
            for p in &mut b.pts {
                if ax == 0 && p.i >= at {
                    p.i += 1
                } else if ax == 1 && p.j >= at {
                    p.j += 1
                }
            }
        }
        at
    }
    pub fn remove_key_pos(&mut self, ax: usize, idx: usize) {
        let n = if ax == 0 { self.kx.len() } else { self.ky.len() };
        if n <= 1 || idx >= n {
            return;
        }
        if ax == 0 {
            self.kx.remove(idx);
        } else {
            self.ky.remove(idx);
        }
        for b in &mut self.binds {
            b.pts.retain(|p| if ax == 0 { p.i != idx } else { p.j != idx });
            for p in &mut b.pts {
                if ax == 0 && p.i > idx {
                    p.i -= 1
                } else if ax == 1 && p.j > idx {
                    p.j -= 1
                }
            }
        }
    }
    pub fn bind_mut(&mut self, prop: &Prop) -> &mut Binding {
        if let Some(i) = self.binds.iter().position(|b| &b.prop == prop) {
            return &mut self.binds[i];
        }
        self.binds.push(Binding { prop: prop.clone(), interp: Interp::Linear, pts: vec![] });
        self.binds.last_mut().unwrap()
    }
    pub fn handle_world(&self, doc: &Doc, pose: &Pose) -> V2 {
        match self.anchor.filter(|a| *a < pose.nodes.len() && *a < doc.nodes.len()) {
            Some(a) => {
                let w = &pose.nodes[a].world;
                [w[4] + self.pos[0], w[5] + self.pos[1]]
            }
            None => self.pos,
        }
    }
}
impl Binding {
    pub fn pt(&self, i: usize, j: usize) -> Option<&Pt> {
        self.pts.iter().find(|p| p.i == i && p.j == j)
    }
    pub fn set_pt(&mut self, i: usize, j: usize, v: Vec<f32>) {
        if let Some(p) = self.pts.iter_mut().find(|p| p.i == i && p.j == j) {
            p.v = v;
        } else {
            self.pts.push(Pt { i, j, v });
            self.pts.sort_by_key(|p| (p.j, p.i));
        }
    }
    pub fn del_pt(&mut self, i: usize, j: usize) {
        self.pts.retain(|p| !(p.i == i && p.j == j));
    }
    pub fn eval(&self, d: &Drive, x: f32, y: f32) -> Option<Vec<f32>> {
        let (i0, i1, u) = bracket(&d.kx, x);
        let (j0, j1, v) = if d.two_d { bracket(&d.ky, y) } else { (0, 0, 0.0) };
        let (u, v) = (shape(self.interp, u), shape(self.interp, v));
        let corners = [(i0, j0, (1.0 - u) * (1.0 - v)), (i1, j0, u * (1.0 - v)), (i0, j1, (1.0 - u) * v), (i1, j1, u * v)];
        if self.prop.discrete() {
            let best = corners
                .iter()
                .filter(|c| c.2 > 1e-6 || (u == 0.0 && v == 0.0))
                .filter_map(|c| self.pt(c.0, c.1).map(|p| (p, c.2)))
                .max_by(|a, b| a.1.total_cmp(&b.1))?;
            return Some(best.0.v.clone());
        }
        let mut out: Option<Vec<f32>> = None;
        for (i, j, w) in corners {
            if w <= 0.0 {
                continue;
            }
            let Some(p) = self.pt(i, j) else { continue };
            let o = out.get_or_insert_with(|| vec![0.0; p.v.len()]);
            if o.len() != p.v.len() {
                continue;
            }
            for (a, b) in o.iter_mut().zip(&p.v) {
                *a += b * w;
            }
        }
        out
    }
}

#[derive(Default, Debug)]
pub struct DriveEval {
    node: HashMap<(usize, u8), f32>,
    bone: HashMap<(u32, u8), f32>,
    pub vis: HashMap<usize, bool>,
    pub sw: HashMap<usize, usize>,
    ffd: HashMap<usize, Vec<f32>>,
    fx: HashMap<(usize, u32, String), f32>,
    liquid: HashMap<(usize, String), f32>,
    effect: HashMap<String, f32>,
}
impl DriveEval {
    pub fn node(&self, id: usize, c: Chan) -> f32 {
        if self.node.is_empty() { 0.0 } else { self.node.get(&(id, c as u8)).copied().unwrap_or(0.0) }
    }
    pub fn bone(&self, id: u32, c: Chan) -> f32 {
        if self.bone.is_empty() { 0.0 } else { self.bone.get(&(id, c as u8)).copied().unwrap_or(0.0) }
    }
    pub fn add_ffd(&self, id: usize, v: &mut [V2]) {
        if let Some(o) = self.ffd.get(&id) {
            if o.len() == v.len() * 2 {
                for (i, p) in v.iter_mut().enumerate() {
                    p[0] += o[i * 2];
                    p[1] += o[i * 2 + 1];
                }
            }
        }
    }
    pub fn fx_mod(&self, node: usize, fx: &Fx) -> Option<Fx> {
        if self.fx.is_empty() {
            return None;
        }
        let mut out: Option<Fx> = None;
        for ((n, id, key), dv) in &self.fx {
            if *n != node || *id != fx.id {
                continue;
            }
            let o = out.get_or_insert_with(|| fx.clone());
            if key == "amount" {
                o.amount += dv;
            } else {
                let cur = o.param(key);
                o.p.insert(key.clone(), cur + dv);
            }
        }
        out
    }
    pub fn liquid_mod(&self, node: usize, lq: &mut crate::gfx::rig2d::liquid::Liquid) -> bool {
        let mut any = false;
        for ((n, key), dv) in &self.liquid {
            if *n != node {
                continue;
            }
            any = true;
            if let Some(v) = liquid_field(lq, key) {
                *v += dv;
            }
        }
        any
    }
    pub fn has_liquid(&self, node: usize) -> bool {
        self.liquid.keys().any(|k| k.0 == node)
    }
    #[cfg(test)]
    pub fn effects(&self) -> &HashMap<String, f32> {
        &self.effect
    }
}
pub const LIQUID_KEYS: [&str; 11] =
    ["opacity", "gloss", "edge_dark", "thickness", "thick_var", "amount", "viscosity", "drip_speed", "gravity", "sag", "wobble"];
/// The setting of a liquid that one of `LIQUID_KEYS` names.
fn liquid_field<'a>(l: &'a mut crate::gfx::rig2d::liquid::Liquid, key: &str) -> Option<&'a mut f32> {
    Some(match key {
        "opacity" => &mut l.opacity,
        "gloss" => &mut l.gloss,
        "edge_dark" => &mut l.edge_dark,
        "thickness" => &mut l.thickness,
        "thick_var" => &mut l.thick_var,
        "amount" => &mut l.amount,
        "viscosity" => &mut l.viscosity,
        "drip_speed" => &mut l.drip_speed,
        "gravity" => &mut l.gravity,
        "sag" => &mut l.sag,
        "wobble" => &mut l.wobble,
        _ => return None,
    })
}

impl RigX {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.drives.is_empty() && self.switches.is_empty()
    }
    pub fn drive(&self, id: u32) -> Option<&Drive> {
        self.drives.iter().find(|d| d.id == id)
    }
    pub fn drive_mut(&mut self, id: u32) -> Option<&mut Drive> {
        self.drives.iter_mut().find(|d| d.id == id)
    }
    pub fn new_id(&mut self) -> u32 {
        let m = self.drives.iter().map(|d| d.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(m) + 1;
        self.next_id
    }
    pub fn eval(&self, anim: Option<&Anim>, t: f32, want: &dyn Fn(&Prop) -> bool) -> DriveEval {
        let mut e = DriveEval::default();
        let skip = skipped();
        for d in &self.drives {
            if Some(d.id) == skip {
                continue;
            }
            let [x, y] = d.value_at(anim, t);
            for b in &d.binds {
                if !want(&b.prop) {
                    continue;
                }
                let Some(v) = b.eval(d, x, y) else { continue };
                let s = v.first().copied().unwrap_or(0.0);
                match &b.prop {
                    Prop::Node { id, ch } => *e.node.entry((*id, *ch as u8)).or_insert(0.0) += s,
                    Prop::Bone { id, ch } => *e.bone.entry((*id, *ch as u8)).or_insert(0.0) += s,
                    Prop::Switch(id) => {
                        e.sw.insert(*id, s.round().max(0.0) as usize);
                    }
                    Prop::Visible(id) => {
                        e.vis.insert(*id, s > 0.5);
                    }
                    Prop::Ffd(id) => {
                        let o = e.ffd.entry(*id).or_insert_with(|| vec![0.0; v.len()]);
                        if o.len() == v.len() {
                            for (a, c) in o.iter_mut().zip(&v) {
                                *a += c;
                            }
                        }
                    }
                    Prop::Fx { node, fx, key } => *e.fx.entry((*node, *fx, key.clone())).or_insert(0.0) += s,
                    Prop::Liquid { node, key } => *e.liquid.entry((*node, key.clone())).or_insert(0.0) += s,
                    Prop::Effect(n) => *e.effect.entry(n.clone()).or_insert(0.0) += s,
                }
            }
        }
        e
    }
    pub fn touches_bone(&self, id: u32) -> bool {
        self.drives.iter().any(|d| d.binds.iter().any(|b| matches!(&b.prop, Prop::Bone { id: i, .. } if *i == id)))
    }
    pub fn touches_node(&self, id: usize) -> bool {
        self.drives.iter().any(|d| d.binds.iter().any(|b| b.prop.node() == Some(id)))
    }
    pub fn touches_deform(&self, id: usize) -> bool {
        self.drives.iter().any(|d| d.binds.iter().any(|b| matches!(&b.prop, Prop::Ffd(i) | Prop::Fx { node: i, .. } if *i == id)))
    }
}

impl Doc {
    pub fn drive_eval(&self, anim: Option<&Anim>, t: f32) -> DriveEval {
        if self.ext.rigx.drives.is_empty() || (anim.is_none() && t == 0.0) {
            return DriveEval::default();
        }
        self.ext.rigx.eval(anim, t, &|_| true)
    }
    pub fn drive_eval_node(&self, id: usize, anim: Option<&Anim>, t: f32) -> DriveEval {
        if self.ext.rigx.drives.is_empty() || (anim.is_none() && t == 0.0) {
            return DriveEval::default();
        }
        self.ext.rigx.eval(anim, t, &|p| p.node() == Some(id) && !matches!(p, Prop::Node { .. } | Prop::Switch(_) | Prop::Visible(_)))
    }
    pub fn drive_effect_anim(&self, anim: &Anim, t: f32) -> Option<Anim> {
        if self.ext.rigx.drives.is_empty() {
            return None;
        }
        let e = self.ext.rigx.eval(Some(anim), t, &|p| matches!(p, Prop::Effect(_)));
        if e.effect.is_empty() {
            return None;
        }
        let mut a = anim.clone();
        for (name, dv) in &e.effect {
            let base = anim
                .params
                .get(name)
                .filter(|k| !k.is_empty())
                .map(|k| sample_keys(k, t, 0.0))
                .or_else(|| self.effect_base(name))
                .unwrap_or(0.0);
            a.params.insert(name.clone(), vec![Key::new(t, base + dv, Ease::Linear)]);
        }
        Some(a)
    }
    pub fn effect_base(&self, name: &str) -> Option<f32> {
        let rest = name.strip_prefix("fx")?;
        let (node, rest) = rest.split_once('.')?;
        let (uid, key) = rest.split_once(':')?;
        let (node, uid): (usize, u32) = (node.parse().ok()?, uid.parse().ok()?);
        let stack = self.fx.effect_layers.get(&node).map(|e| &e.stack).or_else(|| self.fx.layer_stacks.get(&node))?;
        let it = stack.items.iter().find(|i| i.uid == uid)?;
        Some(match key {
            "amount" => it.amount,
            "lx" => it.light_pos()[0],
            "ly" => it.light_pos()[1],
            k => it.param(k),
        })
    }
    pub fn own_hidden(&self, id: Id, anim: Option<&Anim>, t: f32, drv: &DriveEval) -> bool {
        let mut hidden = self.nodes[id].hidden;
        if let Some(v) = anim.and_then(|a| a.nodes.get(&id)).and_then(|tr| step_value(&tr.vis, t)) {
            hidden = v < 0.5;
        }
        if let Some(&v) = drv.vis.get(&id) {
            hidden = !v;
        }
        hidden
    }
    pub fn is_switch(&self, id: Id) -> bool {
        self.ext.rigx.switches.contains_key(&id)
    }
    pub fn switch_active(&self, id: Id, anim: Option<&Anim>, t: f32, drv: &DriveEval) -> usize {
        let Some(sw) = self.ext.rigx.switches.get(&id) else { return 0 };
        let mut a = sw.active;
        if let Some(v) = anim.and_then(|an| an.nodes.get(&id)).and_then(|tr| step_value(&tr.sw, t)) {
            a = v.round().max(0.0) as usize;
        }
        if let Some(&v) = drv.sw.get(&id) {
            a = v
        }
        a.min(sw.states.len().saturating_sub(1))
    }
    pub fn switch_hides(&self, id: Id, anim: Option<&Anim>, t: f32, drv: &DriveEval) -> bool {
        let Some(p) = self.nodes[id].parent else { return false };
        let Some(sw) = self.ext.rigx.switches.get(&p) else { return false };
        sw.states.get(self.switch_active(p, anim, t, drv)).copied() != Some(id)
    }
    pub fn switch_shown(&self, id: Id, anim: Option<&Anim>, t: f32) -> Option<Id> {
        let d = self.drive_eval(anim, t);
        self.ext.rigx.switches.get(&id)?.states.get(self.switch_active(id, anim, t, &d)).copied()
    }
    pub fn make_switch(&mut self, id: Id) -> bool {
        if !matches!(self.nodes.get(id).map(|n| &n.kind), Some(Kind::Group { .. })) || self.is_switch(id) {
            return false;
        }
        self.ext.rigx.switches.insert(id, Switch { states: self.children(id).to_vec(), active: 0 });
        true
    }
    pub fn unmake_switch(&mut self, id: Id) {
        self.ext.rigx.switches.remove(&id);
        for a in &mut self.anims {
            if let Some(t) = a.nodes.get_mut(&id) {
                t.sw.clear();
            }
        }
        for d in &mut self.ext.rigx.drives {
            d.binds.retain(|b| b.prop != Prop::Switch(id));
        }
    }
    fn remap_states(&mut self, id: Id, old: &[usize], new: &[usize]) {
        let map = |i: usize| old.get(i).and_then(|n| new.iter().position(|x| x == n)).unwrap_or(0);
        for a in &mut self.anims {
            if let Some(t) = a.nodes.get_mut(&id) {
                for k in &mut t.sw {
                    k.v = map(k.v.round().max(0.0) as usize) as f32;
                }
            }
        }
        for d in &mut self.ext.rigx.drives {
            for b in &mut d.binds {
                if b.prop == Prop::Switch(id) {
                    for p in &mut b.pts {
                        if let Some(v) = p.v.first_mut() {
                            *v = map(v.round().max(0.0) as usize) as f32;
                        }
                    }
                }
            }
        }
        if let Some(sw) = self.ext.rigx.switches.get_mut(&id) {
            sw.active = map(sw.active).min(new.len().saturating_sub(1));
        }
    }
    pub fn sync_switches(&mut self) -> bool {
        let mut changed = false;
        for id in self.ext.rigx.switches.keys().copied().collect::<Vec<_>>() {
            if id >= self.nodes.len() {
                continue;
            }
            if !matches!(self.nodes[id].kind, Kind::Group { .. }) {
                self.ext.rigx.switches.remove(&id);
                changed = true;
                continue;
            }
            let kids = self.children(id).to_vec();
            let old = self.ext.rigx.switches[&id].states.clone();
            let mut new: Vec<usize> = old.iter().copied().filter(|s| kids.contains(s)).collect();
            for k in &kids {
                if !new.contains(k) {
                    new.push(*k);
                }
            }
            if new != old {
                self.remap_states(id, &old, &new);
                if let Some(sw) = self.ext.rigx.switches.get_mut(&id) {
                    sw.states = new;
                }
                changed = true;
            }
        }
        changed
    }
    pub fn move_state(&mut self, id: Id, from: usize, to: usize) {
        let Some(sw) = self.ext.rigx.switches.get(&id) else { return };
        if from >= sw.states.len() || to >= sw.states.len() || from == to {
            return;
        }
        let old = sw.states.clone();
        let mut new = old.clone();
        let x = new.remove(from);
        new.insert(to, x);
        self.remap_states(id, &old, &new);
        if let Some(sw) = self.ext.rigx.switches.get_mut(&id) {
            sw.states = new;
        }
    }
}

impl crate::gfx::rig2d::ext::Ext {
    pub fn prepare_liquid_driven(&self, l: &crate::gfx::rig2d::doc::LayerData, id: usize, with_fx: bool, t: f32, drv: &DriveEval) {
        let Some(lq) = self.liquids.get(&id) else { return };
        if self.frozen.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let Some(p) = crate::gpu::procs::get() else { return };
        if !crate::gpu::procs::is_target(&l.color) {
            return;
        }
        let mut m = lq.clone();
        drv.liquid_mod(id, &mut m);
        crate::gfx::rig2d::ext::render_liquid(p, &l.color, &m, self.liquid_time(&m, with_fx, t));
    }
}

pub struct Neutral {
    xf: Vec<(Xf, bool)>,
    parents: Vec<Option<Id>>,
    bones: Vec<Bone>,
    sw: HashMap<usize, usize>,
    off: HashMap<usize, Vec<f32>>,
    fx: HashMap<usize, Vec<Fx>>,
    fxdoc: crate::screenfx::rigdoc::FxDoc,
    liquids: HashMap<usize, crate::gfx::rig2d::liquid::Liquid>,
}
#[derive(Clone, Copy, Debug)]
pub enum Only {
    Node(usize),
    Bone(u32),
}
fn full_off(l: &crate::gfx::rig2d::doc::LayerData, n: usize) -> Vec<f32> {
    if l.mesh.off.len() == n * 2 { l.mesh.off.clone() } else { vec![0.0; n * 2] }
}
fn restore_stack(now: &mut crate::screenfx::stack::FxStack, was: &crate::screenfx::stack::FxStack) {
    for it in &mut now.items {
        if let Some(o) = was.items.iter().find(|o| o.uid == it.uid) {
            it.amount = o.amount;
            it.params = o.params.clone();
        }
    }
}
impl Neutral {
    pub fn capture(d: &Doc) -> Neutral {
        let mut off = HashMap::new();
        let mut fx = HashMap::new();
        for (i, n) in d.nodes.iter().enumerate() {
            if let Kind::Layer(l) = &n.kind {
                off.insert(i, full_off(l, l.mesh.n_verts()));
                if !l.fx.is_empty() {
                    fx.insert(i, l.fx.clone());
                }
            }
        }
        Neutral {
            xf: d.nodes.iter().map(|n| (n.xf, n.hidden)).collect(),
            parents: d.nodes.iter().map(|n| n.parent).collect(),
            bones: d.bones.clone(),
            sw: d.ext.rigx.switches.iter().map(|(k, s)| (*k, s.active)).collect(),
            off,
            fx,
            fxdoc: d.fx.clone(),
            liquids: d.ext.liquids.clone(),
        }
    }
    /// Puts back all that was captured, also what no drive can hold, such as an effect added since.
    pub fn restore(&self, d: &mut Doc) {
        self.restore_pose(d);
        for (i, f) in &self.fx {
            if let Some(l) = d.layer_mut(*i) {
                l.fx = f.clone();
            }
        }
        d.fx = self.fxdoc.clone();
        for (k, l) in &self.liquids {
            if let Some(x) = d.ext.liquids.get_mut(k) {
                *x = l.clone();
            }
        }
    }
    /// Puts back only what a pose is made of (`deltas`). Layers, effects and settings that came since stay.
    pub fn restore_pose(&self, d: &mut Doc) {
        for (i, ((xf, h), parent)) in self.xf.iter().zip(&self.parents).enumerate() {
            if let Some(n) = d.nodes.get_mut(i) {
                // Under another parent the captured place would be a different one.
                if n.parent == *parent {
                    n.xf = *xf;
                }
                n.hidden = *h;
            }
        }
        for b in &self.bones {
            if let Some(x) = d.bones.iter_mut().find(|x| x.id == b.id) {
                x.x = b.x;
                x.y = b.y;
                x.rot = b.rot;
                x.sx = b.sx;
                x.sy = b.sy;
            }
        }
        for (k, a) in &self.sw {
            if let Some(s) = d.ext.rigx.switches.get_mut(k) {
                s.active = *a;
            }
        }
        for (i, o) in &self.off {
            if let Some(l) = d.layer_mut(*i) {
                // A mesh made again since has other points.
                if l.mesh.n_verts() * 2 == o.len() {
                    l.mesh.off = if o.iter().all(|v| *v == 0.0) { vec![] } else { o.clone() };
                }
            }
        }
        for (i, was) in &self.fx {
            for f in d.layer_mut(*i).into_iter().flat_map(|l| &mut l.fx) {
                if let Some(o) = was.iter().find(|o| o.id == f.id) {
                    f.amount = o.amount;
                    f.p = o.p.clone();
                }
            }
        }
        for (i, e) in &mut d.fx.effect_layers {
            if let Some(was) = self.fxdoc.effect_layers.get(i) {
                restore_stack(&mut e.stack, &was.stack);
            }
        }
        for (i, s) in &mut d.fx.layer_stacks {
            if let Some(was) = self.fxdoc.layer_stacks.get(i) {
                restore_stack(s, was);
            }
        }
        for (i, was) in &self.liquids {
            let Some(l) = d.ext.liquids.get_mut(i) else { continue };
            let mut was = was.clone();
            for key in LIQUID_KEYS {
                if let (Some(v), Some(o)) = (liquid_field(l, key), liquid_field(&mut was, key)) {
                    *v = *o;
                }
            }
        }
    }
    pub fn deltas(&self, d: &Doc, only: Option<Only>) -> Vec<(Prop, Vec<f32>)> {
        let mut out: Vec<(Prop, Vec<f32>)> = vec![];
        const EPS: f32 = 1e-4;
        let node_ok = |i: usize| match only {
            None => true,
            Some(Only::Node(n)) => n == i,
            Some(Only::Bone(_)) => false,
        };
        let cv = |x: &Xf, c: Chan| match c {
            Chan::X => x.x,
            Chan::Y => x.y,
            Chan::Rot => x.rot,
            Chan::Sx => x.sx,
            Chan::Sy => x.sy,
            Chan::Alpha => x.alpha,
        };
        for (i, n) in d.nodes.iter().enumerate() {
            if !node_ok(i) {
                continue;
            }
            let Some((nx, nh)) = self.xf.get(i) else { continue };
            for c in Chan::ALL {
                let dv = cv(&n.xf, c) - cv(nx, c);
                if dv.abs() > EPS {
                    out.push((Prop::Node { id: i, ch: c }, vec![dv]));
                }
            }
            if n.hidden != *nh {
                out.push((Prop::Visible(i), vec![if n.hidden { 0.0 } else { 1.0 }]));
            }
        }
        for b in &d.bones {
            if matches!(only, Some(Only::Node(_))) || matches!(only, Some(Only::Bone(x)) if x != b.id) {
                continue;
            }
            let Some(n) = self.bones.iter().find(|x| x.id == b.id) else { continue };
            for (c, a, z) in
                [(Chan::X, b.x, n.x), (Chan::Y, b.y, n.y), (Chan::Rot, b.rot, n.rot), (Chan::Sx, b.sx, n.sx), (Chan::Sy, b.sy, n.sy)]
            {
                if (a - z).abs() > EPS {
                    out.push((Prop::Bone { id: b.id, ch: c }, vec![a - z]));
                }
            }
        }
        for (k, s) in &d.ext.rigx.switches {
            if !node_ok(*k) {
                continue;
            }
            if self.sw.get(k).is_some_and(|a| a != &s.active) {
                out.push((Prop::Switch(*k), vec![s.active as f32]));
            }
        }
        for (i, n) in d.nodes.iter().enumerate() {
            if !node_ok(i) {
                continue;
            }
            let Kind::Layer(l) = &n.kind else { continue };
            if let Some(o) = self.off.get(&i) {
                let now = full_off(l, l.mesh.n_verts());
                if now.len() == o.len() && now.iter().zip(o).any(|(a, b)| (a - b).abs() > EPS) {
                    out.push((Prop::Ffd(i), now.iter().zip(o).map(|(a, b)| a - b).collect()));
                }
            }
            if let Some(old) = self.fx.get(&i) {
                for f in &l.fx {
                    let Some(o) = old.iter().find(|x| x.id == f.id) else { continue };
                    if (f.amount - o.amount).abs() > EPS {
                        out.push((Prop::Fx { node: i, fx: f.id, key: "amount".into() }, vec![f.amount - o.amount]));
                    }
                    if let Some(def) = fx_def(&f.ty) {
                        for p in def.params {
                            let dv = f.param(p.key) - o.param(p.key);
                            if dv.abs() > EPS {
                                out.push((Prop::Fx { node: i, fx: f.id, key: p.key.into() }, vec![dv]));
                            }
                        }
                    }
                }
            }
            if let (Some(a), Some(b)) = (d.ext.liquids.get(&i), self.liquids.get(&i)) {
                for key in LIQUID_KEYS {
                    let g = |l: &crate::gfx::rig2d::liquid::Liquid| match key {
                        "opacity" => l.opacity,
                        "gloss" => l.gloss,
                        "edge_dark" => l.edge_dark,
                        "thickness" => l.thickness,
                        "thick_var" => l.thick_var,
                        "amount" => l.amount,
                        "viscosity" => l.viscosity,
                        "drip_speed" => l.drip_speed,
                        "gravity" => l.gravity,
                        "sag" => l.sag,
                        _ => l.wobble,
                    };
                    let dv = g(a) - g(b);
                    if dv.abs() > EPS {
                        out.push((Prop::Liquid { node: i, key: key.into() }, vec![dv]));
                    }
                }
            }
        }
        if only.is_none() {
            let both = |now: &crate::screenfx::stack::FxStack,
                        was: Option<&crate::screenfx::stack::FxStack>,
                        node: usize,
                        out: &mut Vec<(Prop, Vec<f32>)>| {
                let Some(was) = was else { return };
                let pre = crate::screenfx::rigdoc::prefix(node);
                for it in &now.items {
                    let Some(o) = was.items.iter().find(|x| x.uid == it.uid) else { continue };
                    let mut push = |key: &str, dv: f32| {
                        if dv.abs() > EPS {
                            out.push((Prop::Effect(crate::screenfx::stack::FxStack::anim_name(&pre, it.uid, key)), vec![dv]));
                        }
                    };
                    push("amount", it.amount - o.amount);
                    if let Some(tp) = it.template() {
                        for p in tp.params {
                            if p.kind == crate::screenfx::lib::PKind::Color {
                                continue;
                            }
                            push(p.key, it.param(p.key) - o.param(p.key));
                        }
                    }
                }
            };
            for (k, e) in &d.fx.effect_layers {
                both(&e.stack, self.fxdoc.effect_layers.get(k).map(|x| &x.stack), *k, &mut out);
            }
            for (k, s) in &d.fx.layer_stacks {
                both(s, self.fxdoc.layer_stacks.get(k), *k, &mut out);
            }
        }
        out
    }
}

impl Drive {
    pub fn record(&mut self, ci: usize, cj: usize, deltas: Vec<(Prop, Vec<f32>)>, in_scope: &dyn Fn(&Prop) -> bool) -> usize {
        let n = deltas.len();
        for b in &mut self.binds {
            if in_scope(&b.prop) && !deltas.iter().any(|(p, _)| p == &b.prop) {
                b.del_pt(ci, cj);
            }
        }
        for (p, v) in deltas {
            self.bind_mut(&p).set_pt(ci, cj, v);
        }
        self.binds.retain(|b| !b.pts.is_empty());
        n
    }
}

pub fn preset(doc: &mut Doc, kind: &str, target: Option<usize>) -> u32 {
    let id = doc.ext.rigx.new_id();
    let n_states = |d: &Doc, t: usize| d.ext.rigx.switches.get(&t).map_or(0, |s| s.states.len());
    let mut d = match kind {
        "Blink" => {
            let mut d = Drive::new(id, "Blink", false, 0.0, 0.0, 1.0);
            d.kx = vec![0.0, 1.0];
            if let Some(t) = target {
                if n_states(doc, t) >= 2 {
                    let last = (n_states(doc, t) - 1) as f32;
                    let b = d.bind_mut(&Prop::Switch(t));
                    b.set_pt(0, 0, vec![0.0]);
                    b.set_pt(1, 0, vec![last]);
                } else {
                    let sy = doc.nodes[t].xf.sy;
                    let b = d.bind_mut(&Prop::Node { id: t, ch: Chan::Sy });
                    b.interp = Interp::Bezier;
                    b.set_pt(1, 0, vec![-0.9 * sy]);
                }
            }
            d
        }
        "Mouth open" => {
            let mut d = Drive::new(id, "Mouth Open", false, 0.0, 0.0, 1.0);
            if let Some(t) = target {
                let n = n_states(doc, t);
                if n >= 2 {
                    d.kx = (0..n).map(|i| i as f32 / (n - 1) as f32).collect();
                    let b = d.bind_mut(&Prop::Switch(t));
                    for i in 0..n {
                        b.set_pt(i, 0, vec![i as f32]);
                    }
                } else {
                    let sy = doc.nodes[t].xf.sy;
                    let b = d.bind_mut(&Prop::Node { id: t, ch: Chan::Sy });
                    b.interp = Interp::Bezier;
                    b.set_pt(1, 0, vec![0.6 * sy]);
                }
            }
            d
        }
        _ => {
            let mut d = Drive::new(id, "Head Angle", true, -1.0, 0.0, 1.0);
            d.def = [0.0; 2];
            if let Some(t) = target {
                for (ax, ch, amt) in [(0usize, Chan::X, 18.0f32), (0, Chan::Rot, 7.0), (1, Chan::Y, 10.0), (1, Chan::Rot, -3.0)] {
                    for (k, s) in [(0usize, -1.0f32), (2, 1.0)] {
                        let (i, j) = if ax == 0 { (k, 1) } else { (1, k) };
                        d.bind_mut(&Prop::Node { id: t, ch }).set_pt(i, j, vec![s * amt]);
                    }
                }
                for b in &mut d.binds {
                    b.interp = Interp::Bezier;
                }
            }
            d
        }
    };
    d.name = format!(
        "{} {}",
        d.name,
        if doc.ext.rigx.drives.iter().any(|x| x.name.starts_with(&d.name)) { id.to_string() } else { String::new() }
    )
    .trim()
    .to_string();
    if let Some(t) = target {
        d.anchor = Some(t);
        d.pos = [0.0, 0.0];
    }
    doc.ext.rigx.drives.push(d);
    id
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/rig2d/rig/drive/tests.rs"]
mod tests;
