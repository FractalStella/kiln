pub mod clip;
pub mod convert;
pub mod gltf_rig;
pub mod groupclip;
pub mod psd;
pub mod rigforge;
pub mod vrm;
use crate::gfx::rig2d::model::*;
use anyhow::{Result, bail};
use std::path::Path;

pub fn open(path: &Path, opts: &ImportOpts) -> Result<ImpDoc> {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("clip") => clip::read(path, opts),
        Some("psd") | Some("psb") => psd::read(path, opts),
        Some("glb") | Some("gltf") => gltf_rig::read(path, opts),
        Some("png") | Some("jpg") | Some("jpeg") => {
            let img = crate::imgfmt::open(path)?.to_rgba8();
            let (w, h) = img.dimensions();
            Ok(ImpDoc {
                rig: None,
                width: w,
                height: h,
                nodes: vec![ImpNode::Layer {
                    name: path.file_stem().map(|s| s.to_string_lossy().into()).unwrap_or_default(),
                    opacity: 1.0,
                    hidden: false,
                    blend: Blend::Normal,
                    x: 0,
                    y: 0,
                    w,
                    h,
                    rgba: img.into_raw(),
                    masks: vec![],
                    clip_base: None,
                }],
                notes: vec![],
            })
        }
        _ => bail!("unsupported file type"),
    }
}
