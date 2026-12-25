use super::lib::{self, PKind, Template};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn t() -> bool {
    true
}
fn one() -> f32 {
    1.0
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct FxItem {
    pub uid: u32,
    pub tpl: String,
    #[serde(default = "t")]
    pub on: bool,
    #[serde(default = "one")]
    pub amount: f32,
    #[serde(default)]
    pub blend: u8,
    #[serde(default)]
    pub mask: u8,
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
    #[serde(default)]
    pub colors: BTreeMap<String, [f32; 3]>,
    #[serde(default)]
    pub light: Option<[f32; 2]>,
    #[serde(default = "t")]
    pub play: bool,
    #[serde(default = "one")]
    pub tspeed: f32,
    #[serde(default)]
    pub toffset: f32,
    #[serde(default)]
    pub tloop: f32,
}
impl FxItem {
    pub fn new(uid: u32, tpl: &str) -> Self {
        FxItem {
            uid,
            tpl: tpl.into(),
            on: true,
            amount: 1.0,
            blend: 0,
            mask: 0,
            params: BTreeMap::new(),
            colors: BTreeMap::new(),
            light: None,
            play: true,
            tspeed: 1.0,
            toffset: 0.0,
            tloop: 0.0,
        }
    }
    pub fn template(&self) -> Option<&'static Template> {
        lib::find(&self.tpl)
    }
    pub fn param(&self, key: &str) -> f32 {
        self.params
            .get(key)
            .copied()
            .or_else(|| self.template().and_then(|t| t.params.iter().find(|p| p.key == key)).map(|p| p.def))
            .unwrap_or(0.0)
    }
    pub fn color(&self, key: &str) -> [f32; 3] {
        self.colors
            .get(key)
            .copied()
            .or_else(|| self.template().and_then(|t| t.params.iter().find(|p| p.key == key)).map(|p| p.color))
            .unwrap_or([1.0; 3])
    }
    pub fn light_pos(&self) -> [f32; 2] {
        self.light.unwrap_or_else(|| self.template().map_or([0.5, 0.5], |t| t.light))
    }
    pub fn eff_time(&self, t: f32) -> f32 {
        let mut e = if self.play { t as f64 * self.tspeed as f64 } else { 0.0 } + self.toffset as f64;
        if self.tloop > 0.01 {
            e = e.rem_euclid(self.tloop as f64);
        }
        e as f32
    }
    pub fn active(&self) -> bool {
        self.on && self.amount > 0.0 && self.template().is_some()
    }
    /// Shown, and different from one moment to the next.
    pub fn moving(&self) -> bool {
        self.active() && self.play && self.template().is_some_and(Template::uses_time)
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug, Default)]
pub struct FxStack {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub items: Vec<FxItem>,
    #[serde(default)]
    pub next_uid: u32,
}
impl FxStack {
    pub fn new(name: &str) -> Self {
        FxStack { name: name.into(), items: vec![], next_uid: 1 }
    }
    pub fn add(&mut self, tpl: &str) -> u32 {
        let uid = self.next_uid.max(self.items.iter().map(|i| i.uid + 1).max().unwrap_or(1));
        self.next_uid = uid + 1;
        self.items.push(FxItem::new(uid, tpl));
        uid
    }
    pub fn any_active(&self) -> bool {
        self.items.iter().any(|i| i.active())
    }
    pub fn any_moving(&self) -> bool {
        self.items.iter().any(FxItem::moving)
    }
    pub fn anim_name(prefix: &str, uid: u32, key: &str) -> String {
        format!("{prefix}{uid}:{key}")
    }
    pub fn resolve(&self, prefix: &str, get: &dyn Fn(&str, f32) -> f32) -> FxStack {
        let mut s = self.clone();
        for it in &mut s.items {
            let Some(tp) = it.template() else { continue };
            let uid = it.uid;
            it.amount = get(&Self::anim_name(prefix, uid, "amount"), it.amount);
            it.on = get(&Self::anim_name(prefix, uid, "on"), it.on as u32 as f32) > 0.5;
            it.blend = get(&Self::anim_name(prefix, uid, "blend"), it.blend as f32).round().clamp(0.0, 8.0) as u8;
            it.tspeed = get(&Self::anim_name(prefix, uid, "tspeed"), it.tspeed);
            it.toffset = get(&Self::anim_name(prefix, uid, "toffset"), it.toffset);
            it.tloop = get(&Self::anim_name(prefix, uid, "tloop"), it.tloop);
            for p in tp.params {
                if p.kind == PKind::Color {
                    continue;
                }
                let cur = it.param(p.key);
                let v = get(&Self::anim_name(prefix, uid, p.key), cur);
                if v != cur {
                    it.params.insert(p.key.into(), v);
                }
            }
            if tp.uses_light {
                let l = it.light_pos();
                let n = [get(&Self::anim_name(prefix, uid, "lx"), l[0]), get(&Self::anim_name(prefix, uid, "ly"), l[1])];
                if n != l {
                    it.light = Some(n);
                }
            }
        }
        s
    }
    pub fn active_only(&self) -> FxStack {
        FxStack { name: self.name.clone(), items: self.items.iter().filter(|i| i.active()).cloned().collect(), next_uid: self.next_uid }
    }
}

#[cfg(test)]
pub fn is_animated(names: &dyn Fn(&str) -> bool, prefix: &str, it: &FxItem, key: &str) -> bool {
    names(&FxStack::anim_name(prefix, it.uid, key))
}
