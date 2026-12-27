// Several layers drawn into one new layer.
use super::{doc::*, rig::*, tree::Spot};
use crate::gpu::*;
use std::collections::HashSet;

const LARGEST: u32 = 4096;

pub struct Merged {
    pub layer: Id,
    /// How many layers went into it.
    pub count: usize,
}

impl Doc {
    /// Draws the visible layers in `ids`, as they stand without an animation, into one new layer above them, and deletes
    /// them. An error says why there is nothing to do.
    pub fn merge_layers(&mut self, g: &Gpu, ids: &[Id]) -> Result<Merged, String> {
        // The moment that Rig's canvas shows in Setup.
        const T: f32 = 1e-5;
        let pose = self.eval_pose(None, T);
        let under = self.layers_under(ids);
        let layers: Vec<Id> = self.paint_order().into_iter().filter(|i| under.contains(i) && !pose.nodes[*i].hidden).collect();
        let [_, .., top] = layers[..] else { return Err("Merge: select two or more visible layers".into()) };
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in layers.iter().flat_map(|l| self.deform(*l, None, T, &pose, false).world) {
            (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
        }
        if x0 > x1 {
            return Err("Merge: nothing to render".into());
        }
        let (x0, y0, x1, y1) = (x0.floor(), y0.floor(), x1.ceil(), y1.ceil());
        let (w, h) = ((x1 - x0).max(1.0) as u32, (y1 - y0).max(1.0) as u32);
        if w.max(h) > LARGEST {
            return Err(format!("Merge: result would be {w} × {h}, over the {LARGEST} px limit"));
        }
        let mut px = {
            let hidden: Vec<bool> = self.nodes.iter().map(|n| n.hidden).collect();
            let up = |i: Id| std::iter::successors(Some(i), |i| self.nodes[*i].parent);
            let shown: HashSet<Id> = layers.iter().flat_map(|l| up(*l)).collect();
            self.nodes.iter_mut().enumerate().filter(|(i, _)| !shown.contains(i)).for_each(|(_, n)| n.hidden = true);
            let mut c = Compositor::new(g);
            c.resize(w, h);
            let (list, _) = self.draw_list(None, T, false, &|p| [p[0] - x0, y1 - p[1]]);
            c.compose(&list, [0.0; 3], true);
            drop(list);
            self.nodes.iter_mut().zip(hidden).for_each(|(n, was)| n.hidden = was);
            c.read_display()
        };
        for p in px.chunks_mut(4) {
            let a = p[3] as f32 / 255.0;
            if a > 0.0 {
                p[..3].iter_mut().for_each(|c| *c = (*c as f32 / a).min(255.0) as u8);
            }
        }
        let root = std::iter::successors(Some(top), |i| self.nodes[*i].parent).last().unwrap_or(top);
        let xf = Xf { x: (x0 + x1) / 2.0, y: (y0 + y1) / 2.0, ..Default::default() };
        let node = Node::picture(g, format!("Merged {}", self.nodes[top].name), xf, (w, h), &px);
        let layer = self.add(node, None, Spot::Above(root));
        self.update_src(layer);
        self.remove(&layers, &[]);
        Ok(Merged { layer, count: layers.len() })
    }
}
