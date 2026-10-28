//! Clipping to a folder: a layer clipped to a group takes the group's combined coverage as its clip. The compositor only knows layer-shaped clip bases,
//! so the importer synthesises a hidden layer whose alpha is the union of the group's visible layers (their own masks applied) and clips to that.
use crate::model::*;
use rayon::prelude::*;

fn mask_value(m: &Mask, x: i32, y: i32) -> f32 {
    let (qx, qy) = (x - m.x, y - m.y);
    if qx < 0 || qy < 0 || qx >= m.w as i32 || qy >= m.h as i32 { m.init as f32 / 255.0 } else { m.a[qy as usize * m.w as usize + qx as usize] as f32 / 255.0 }
}
fn collect<'a>(nodes: &'a [ImpNode], out: &mut Vec<&'a ImpNode>) {
    for n in nodes { match n { ImpNode::Group { hidden, children, .. } => if !*hidden { collect(children, out) }, ImpNode::Layer { hidden, .. } => if !*hidden { out.push(n) } } }
}
/// Hidden white layer whose alpha is the union (1 - prod(1 - a)) of every visible layer in `kids`, or None when the group draws nothing.
pub fn union_alpha(kids: &[ImpNode], name: &str) -> Option<ImpNode> {
    let mut ls = vec![]; collect(kids, &mut ls);
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for l in &ls { if let ImpNode::Layer { x, y, w, h, .. } = l { x0 = x0.min(*x); y0 = y0.min(*y); x1 = x1.max(*x + *w as i32); y1 = y1.max(*y + *h as i32); } }
    if x0 >= x1 || y0 >= y1 { return None; }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut cov = vec![0.0f32; w * h];
    for l in ls { if let ImpNode::Layer { x, y, w: lw, h: lh, rgba, masks, .. } = l {
        let (lx, ly, lw, lh) = (*x, *y, *lw as usize, *lh as usize);
        cov.par_chunks_mut(w).enumerate().for_each(|(row, dst)| {
            let py = y0 + row as i32; if py < ly || py >= ly + lh as i32 { return; }
            let sy = (py - ly) as usize;
            for col in 0..w { let px = x0 + col as i32; if px < lx || px >= lx + lw as i32 { continue; }
                let mut a = rgba[(sy * lw + (px - lx) as usize) * 4 + 3] as f32 / 255.0; if a <= 0.0 { continue; }
                for m in masks { a *= mask_value(m, px, py); if a <= 0.0 { break; } }
                dst[col] = 1.0 - (1.0 - dst[col]) * (1.0 - a); }
        });
    } }
    let mut rgba = vec![255u8; w * h * 4]; for (i, c) in cov.iter().enumerate() { rgba[i * 4 + 3] = (c * 255.0).round() as u8; }
    Some(ImpNode::Layer { name: format!("Clip base: {name}"), opacity: 1.0, hidden: true, blend: Blend::Normal, x: x0, y: y0, w: w as u32, h: h as u32, rgba, masks: vec![], clip_base: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layer(x: i32, y: i32, w: u32, h: u32, a: u8, masks: Vec<std::sync::Arc<Mask>>) -> ImpNode { ImpNode::Layer { name: "l".into(), opacity: 1.0, hidden: false, blend: Blend::Normal, x, y, w, h, rgba: [9u8, 9, 9, a].repeat((w * h) as usize), masks, clip_base: None } }
    #[test] fn union_of_two_layers_with_a_mask() {
        let m = std::sync::Arc::new(Mask { x: 0, y: 0, w: 2, h: 2, a: vec![255, 0, 255, 0], init: 0 });
        let g = vec![layer(0, 0, 2, 2, 128, vec![m]), ImpNode::Group { name: "g".into(), opacity: 1.0, hidden: false, blend: Blend::Normal, isolated: false, children: vec![layer(4, 0, 2, 2, 255, vec![])] }];
        let Some(ImpNode::Layer { x, y, w, h, rgba, hidden, .. }) = union_alpha(&g, "g") else { panic!() };
        assert!(hidden && (x, y, w, h) == (0, 0, 6, 2));
        let a = |px: usize, py: usize| rgba[(py * 6 + px) * 4 + 3];
        assert_eq!(a(0, 0), 128); assert_eq!(a(1, 0), 0); assert_eq!(a(4, 1), 255); assert_eq!(a(3, 0), 0);
    }
    #[test] fn empty_group_gives_nothing() { assert!(union_alpha(&[], "g").is_none()); assert!(union_alpha(&[ImpNode::Group { name: "g".into(), opacity: 1.0, hidden: true, blend: Blend::Normal, isolated: false, children: vec![layer(0, 0, 1, 1, 255, vec![])] }], "g").is_none()); }
}
