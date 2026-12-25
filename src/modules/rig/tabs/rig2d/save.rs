// Rig 2D's document in the project file: doc.json plus one PNG per layer and per mask.
use crate::{gfx::rig2d::doc::*, gpu::*};
use anyhow::Result;
use rayon::prelude::*;
use std::{collections::HashMap, sync::Arc};

pub fn entries(g: &Gpu, doc: &Doc) -> Vec<(String, Vec<u8>)> {
    let mut masks: Vec<Arc<GpuMask>> = vec![];
    let json = doc.project_json(&mut masks);
    let layer_px: Vec<(usize, u32, u32, Vec<u8>)> = doc
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let Kind::Layer(l) = &n.kind else { return None };
            // A deleted layer keeps its place in the list, so it needs a picture: the smallest one.
            Some(if doc.is_live(i) { (i, l.w, l.h, g.read_tex(&l.color, 4)) } else { (i, 1, 1, vec![0; 4]) })
        })
        .collect();
    let mask_px: Vec<(usize, u32, u32, Vec<u8>)> =
        masks.iter().enumerate().map(|(i, m)| (i, m.tex.w, m.tex.h, g.read_tex(&m.tex, 1))).collect();
    let mut out = vec![("doc.json".to_string(), json.into_bytes())];
    out.extend(
        layer_px
            .into_par_iter()
            .map(|(i, w, h, px)| {
                // Panicking fails the save, which keeps the file as it was; an empty layer could not be opened again.
                #[allow(clippy::expect_used)]
                let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::Rgba8).expect("a layer as PNG");
                (format!("layer/{i}.png"), png)
            })
            .collect::<Vec<_>>(),
    );
    out.extend(
        mask_px
            .into_par_iter()
            .map(|(i, w, h, px)| {
                #[allow(clippy::expect_used)]
                let png = crate::imgfmt::png(w, h, &px, image::ExtendedColorType::L8).expect("a mask as PNG");
                (format!("mask/{i}.png"), png)
            })
            .collect::<Vec<_>>(),
    );
    out
}
pub fn from_entries(g: &Gpu, e: &HashMap<String, Vec<u8>>) -> Result<Doc> {
    let json = std::str::from_utf8(e.get("doc.json").ok_or_else(|| anyhow::anyhow!("no doc.json"))?)?;
    let dec: HashMap<&String, (u32, u32, Vec<u8>)> = e
        .par_iter()
        .filter(|(n, _)| n.ends_with(".png"))
        .filter_map(|(n, b)| {
            let im = crate::imgfmt::load(b).ok()?;
            if n.starts_with("mask/") {
                let l = im.to_luma8();
                Some((n, (l.width(), l.height(), l.into_raw())))
            } else {
                let r = im.to_rgba8();
                Some((n, (r.width(), r.height(), r.into_raw())))
            }
        })
        .collect();
    Doc::from_project(g, json, &|id| dec.get(&format!("layer/{id}.png")).cloned(), &|i| {
        dec.get(&format!("mask/{i}.png")).map(|(w, h, a)| LoadedMask { w: *w, h: *h, a: a.clone() })
    })
}
