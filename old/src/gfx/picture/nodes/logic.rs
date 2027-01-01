//! The nodes that count and decide: numbers, a yes or no, and which of two things goes on. Together with wires into the
//! settings of other nodes (`Dot::Set`) they keep the variations of a design on one board.
use super::super::ops::{Img, hash32};
use super::super::slots::Slots;
use super::specs::Set;
use super::{Job, Kind, Made, Node, Pic, Value, Worked, packed};
use std::sync::Arc;

/// The most variations a node names, each with a dot of its own.
pub(super) const VARIATIONS: usize = 12;
/// Those of a node that names none.
const UNNAMED: [&str; 2] = ["First", "Second"];

/// A number as a node shows it.
fn said(v: f32) -> String {
    crate::util::text::short_number(v, 3)
}

fn number(v: f32) -> Value {
    // Nothing divides by zero; what comes of it would spoil every node after.
    Value::Number(if v.is_finite() { v } else { 0.0 })
}

/// A node that shows its answer in words.
fn answer(value: Value) -> Worked {
    let words = match &value {
        Value::Number(v) => said(*v),
        Value::Truth(yes) => if *yes { "Yes" } else { "No" }.into(),
        _ => String::new(),
    };
    Worked { made: Some(Made::Facts(vec![words])), outs: vec![Some(value)], ..Worked::default() }
}

impl Set {
    /// What a wire that brings `value` sets it to; None when it takes no such thing.
    pub fn read(&self, value: &Value) -> Option<f32> {
        match (self, value) {
            (Set::Amount { least, most, .. }, Value::Number(v)) => Some(v.clamp(*least, *most)),
            (Set::Number { .. }, Value::Number(v)) => Some(*v),
            // Choices count from 1. One that lists what is wired to its node has no end here; `Job::made` sees to it.
            (Set::Choice { of, .. }, Value::Number(v)) => {
                let last = of.len().checked_sub(1).map_or(f32::MAX, |n| n as f32);
                Some((v.round() - 1.0).clamp(0.0, last))
            }
            (Set::Tick { .. }, Value::Truth(yes)) => Some(f32::from(u8::from(*yes))),
            (Set::Colour { .. }, Value::Colours(c)) => c.colours.first().map(|c| packed(*c)),
            _ => None,
        }
    }
}

impl Node {
    /// The names a Variations node has, always one at least.
    pub fn variations(&self) -> Vec<&str> {
        let own: Vec<&str> = self.text.split(',').map(str::trim).filter(|n| !n.is_empty()).take(VARIATIONS).collect();
        if own.is_empty() { UNNAMED.to_vec() } else { own }
    }
}

impl Job {
    /// The node with the settings that wires set; None when none does.
    pub(super) fn driven(&self) -> Option<Node> {
        let mut node = None;
        for (dot, passed) in &self.inputs {
            if let Some((n, to)) = dot.setting().and_then(|n| Some((n, self.node.kind.spec().sets.get(n)?.read(&passed.value)?))) {
                node.get_or_insert_with(|| self.node.clone()).set(n, to);
            }
        }
        node
    }

    /// What the kinds of this file work out, with `node` as it is set now.
    pub(super) fn decided(&self, node: &Node) -> Option<Worked> {
        let (a, b) = (node.value(1), node.value(2));
        Some(match node.kind {
            Kind::Variations => {
                let names = node.variations();
                let picked = node.picked(0).min(names.len() - 1);
                let is = (0..names.len()).map(|n| Some(Value::Truth(n == picked)));
                let which = Some(number(picked as f32 + 1.0));
                Worked { outs: [which].into_iter().chain(is).collect(), ..Worked::default() }
            }
            Kind::Measure => measure(self.picture(0)?),
            Kind::IfColour => {
                let n = if node.ticked(0) { 1 } else { 2 };
                let wired = self.inputs.iter().filter(|(dot, _)| dot.setting() == Some(n));
                // A palette goes on whole, though the setting shows only its first colour.
                let palette = wired.filter_map(|(_, v)| if let Value::Colours(c) = &v.value { Some(c.clone()) } else { None });
                let colours = palette.last().unwrap_or_else(|| Arc::new(Slots::of(&[node.ink(n)])));
                let share = 1.0 / colours.colours.len().max(1) as f32;
                let made = Made::Colours(colours.colours.iter().map(|c| (*c, share)).collect());
                Worked { made: Some(made), outs: vec![Some(Value::Colours(colours))], ..Worked::default() }
            }
            Kind::IfPicture => {
                let (picked, other) = chosen(node, [self.picture(0), self.picture(1)]);
                super::make::picture(picked.cloned().or_else(|| other.map(clear))?)
            }
            Kind::IfMask => {
                let (picked, other) = chosen(node, [self.mask(0), self.mask(1)]);
                super::make::mask(picked.or_else(|| other.map(|m| m.with(vec![0; m.d.len()])))?)
            }
            _ => return None,
        })
    }
}

/// The one an If node passes on, and the one it does not.
fn chosen<T>(node: &Node, [then, otherwise]: [Option<T>; 2]) -> (Option<T>, Option<T>) {
    if node.ticked(0) { (then, otherwise) } else { (otherwise, then) }
}

/// Nothing, as large as `p`: what an If without the other picture gives, so a part of a design can be left out.
fn clear(p: &Pic) -> Pic {
    p.made(Img { w: p.w as i32, h: p.h as i32, d: vec![0; p.rgba.len()] })
}

/// A picture in numbers: its size, how light it is where there is paint, and how much of it has paint, both in percent.
fn measure(p: &Pic) -> Worked {
    let small = p.small();
    let (mut light, mut cover) = (0.0f64, 0.0f64);
    for q in small.d.as_chunks::<4>().0 {
        let there = f64::from(q[3]) / 255.0;
        light += f64::from(super::telling::light([q[0], q[1], q[2]])) * there;
        cover += there;
    }
    let pixels = (small.d.len() / 4).max(1) as f64;
    let light = if cover > 0.0 { light / cover * 100.0 } else { 0.0 };
    let all = [p.w as f32, p.h as f32, light as f32, (cover / pixels * 100.0) as f32];
    let [w, h, light, cover] = all.map(|v| crate::util::text::short_number((v * 10.0).round() / 10.0, 1));
    let facts = vec![format!("{w} × {h} pixels"), format!("{light}% light"), format!("{cover}% painted")];
    Worked { made: Some(Made::Facts(facts)), outs: all.map(|v| Some(number(v))).to_vec(), ..Worked::default() }
}

/// Whether `b` would do for `a` in every node after: then it keeps its version, so a change that ends in the same number
/// or the same yes makes no picture anew.
pub(super) fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a == b,
        (Value::Truth(a), Value::Truth(b)) => a == b,
        (Value::Colours(a), Value::Colours(b)) => a == b,
        _ => false,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/picture/nodes/logic/tests.rs"]
mod tests;
