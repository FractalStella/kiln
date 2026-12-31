use crate::gfx::rig2d::model::*;
use rayon::prelude::*;

fn mask_value(m: &Mask, x: i32, y: i32) -> f32 {
    let (qx, qy) = (x - m.x, y - m.y);
    if qx < 0 || qy < 0 || qx >= m.w as i32 || qy >= m.h as i32 {
        m.init as f32 / 255.0
    } else {
        m.a[qy as usize * m.w as usize + qx as usize] as f32 / 255.0
    }
}
fn collect<'a>(nodes: &'a [ImpNode], out: &mut Vec<&'a ImpNode>) {
    for n in nodes {
        match n {
            ImpNode::Group { hidden, children, .. } => {
                if !*hidden {
                    collect(children, out)
                }
            }
            ImpNode::Layer { hidden, .. } => {
                if !*hidden {
                    out.push(n)
                }
            }
        }
    }
}
/// The name of the hidden layer `union_alpha` adds after a folder that layers are clipped to starts with this.
const BASE: &str = "Clip base: ";

/// Whether `n` is that stand-in for the folder right before it. A program that can clip to a folder leaves it out.
pub fn is_base_of_folder(before: Option<&ImpNode>, n: &ImpNode) -> bool {
    matches!(before, Some(ImpNode::Group { .. })) && matches!(n, ImpNode::Layer { name, hidden: true, .. } if name.starts_with(BASE))
}

/// A hidden layer with the joined shape of a folder's contents, for a program that clips to layers only.
pub fn union_alpha(kids: &[ImpNode], name: &str) -> Option<ImpNode> {
    let mut ls = vec![];
    collect(kids, &mut ls);
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for l in &ls {
        if let ImpNode::Layer { x, y, w, h, .. } = l {
            x0 = x0.min(*x);
            y0 = y0.min(*y);
            x1 = x1.max(*x + *w as i32);
            y1 = y1.max(*y + *h as i32);
        }
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut cov = vec![0.0f32; w * h];
    for l in ls {
        if let ImpNode::Layer { x, y, w: lw, h: lh, rgba, masks, .. } = l {
            let (lx, ly, lw, lh) = (*x, *y, *lw as usize, *lh as usize);
            cov.par_chunks_mut(w).enumerate().for_each(|(row, dst)| {
                let py = y0 + row as i32;
                if py < ly || py >= ly + lh as i32 {
                    return;
                }
                let sy = (py - ly) as usize;
                for col in 0..w {
                    let px = x0 + col as i32;
                    if px < lx || px >= lx + lw as i32 {
                        continue;
                    }
                    let mut a = rgba[(sy * lw + (px - lx) as usize) * 4 + 3] as f32 / 255.0;
                    if a <= 0.0 {
                        continue;
                    }
                    for m in masks {
                        a *= mask_value(m, px, py);
                        if a <= 0.0 {
                            break;
                        }
                    }
                    dst[col] = 1.0 - (1.0 - dst[col]) * (1.0 - a);
                }
            });
        }
    }
    let mut rgba = vec![255u8; w * h * 4];
    for (i, c) in cov.iter().enumerate() {
        rgba[i * 4 + 3] = (c * 255.0).round() as u8;
    }
    Some(ImpNode::Layer {
        name: format!("{BASE}{name}"),
        opacity: 1.0,
        hidden: true,
        blend: Blend::Normal,
        x: x0,
        y: y0,
        w: w as u32,
        h: h as u32,
        rgba,
        masks: vec![],
        clip_base: None,
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/groupclip/tests.rs"]
mod tests;
