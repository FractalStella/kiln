// The rig as it is now, for work on another thread: exports, and the files Kiln's asset list offers.
use super::*;
use crate::gfx::rig2d::state::{LoadedMask, Saved};

pub struct RigSnap {
    gpu: Gpu,
    json: String,
    layers: Vec<(Id, GpuTex)>,
    masks: Vec<GpuTex>,
    doc: Mutex<Option<(Doc, Compositor)>>,
}
fn clone_tex(t: &GpuTex) -> GpuTex {
    GpuTex { tex: t.tex.clone(), view: t.view.clone(), w: t.w, h: t.h }
}
impl RigSnap {
    pub(super) fn new(gpu: &Gpu, doc: &Doc) -> RigSnap {
        let Saved { json, layers, masks } = doc.saved();
        let layers = layers.iter().map(|(id, l)| (*id, clone_tex(&l.color))).collect();
        RigSnap { gpu: gpu.clone(), json, layers, masks: masks.iter().map(|m| clone_tex(&m.tex)).collect(), doc: Mutex::new(None) }
    }
    pub(super) fn with<R>(&self, f: impl FnOnce(&Gpu, &Doc, &mut Compositor) -> anyhow::Result<R>) -> anyhow::Result<R> {
        // The pose caches belong to the thread, and this one may have drawn another rig before.
        bump_rev();
        let mut g = self.doc.lock().map_err(|_| anyhow::anyhow!("rig snapshot poisoned"))?;
        if g.is_none() {
            let gp = &self.gpu;
            let d = Doc::from_project(
                gp,
                &self.json,
                &|id| self.layers.iter().find(|l| l.0 == id).map(|(_, t)| (t.w, t.h, gp.read_tex(t, 4))),
                &|i| self.masks.get(i).map(|t| LoadedMask { w: t.w, h: t.h, a: gp.read_tex(t, 1) }),
            )?;
            *g = Some((d, Compositor::new(gp)));
        }
        let (d, c) = g.as_mut().unwrap();
        f(&self.gpu, d, c)
    }
}

impl Rig2d {
    pub(super) fn provided_assets(&self) -> Vec<crate::project::assets::Provided> {
        let Some(doc) = &self.doc else { return vec![] };
        if self.undo.is_empty() {
            return vec![];
        }
        let h = self.multi.undo_rev;
        let snap = {
            let mut c = self.snap_cache.borrow_mut();
            if c.as_ref().map_or(true, |(k, _)| *k != h) {
                *c = Some((h, Arc::new(RigSnap::new(&self.gpu, doc))));
            }
            c.as_ref().unwrap().1.clone()
        };
        let tag = format!("#{:04x}", h & 0xffff);
        let src = "rig2d".to_string();
        let mut v = vec![];
        let (ppu, cutout, file) = (self.ppu, self.cutout, export::slug(&self.rig_name()));
        let s = snap.clone();
        v.push(crate::project::assets::Provided {
            source: src.clone(),
            kind: crate::project::assets::Kind::Model,
            name: "Rig 2D character".into(),
            detail: crate::util::text::pl(format!("{} bone(s), glTF skeleton + meshes + clips {tag}", doc.bones.len())),
            files: Arc::new(move || {
                s.with(|g, d, _| export::glb(g, d, &file, ppu, cutout)).map(|(n, b, _)| vec![(n, b)]).unwrap_or_default()
            }),
        });
        let scale = self.sheet_scale;
        for a in &doc.anims {
            let (aid, nm) = (a.id, a.name.clone());
            let find = move |d: &Doc| d.anims.iter().find(|x| x.id == aid).cloned();
            let s = snap.clone();
            let f2 = find.clone();
            v.push(crate::project::assets::Provided {
                source: src.clone(),
                kind: crate::project::assets::Kind::Other,
                name: format!("{nm} sprite sheet + .tres"),
                detail: crate::util::text::pl(format!("{} frame(s) at {} fps {tag}", a.picture_frames(a.fps), a.fps)),
                files: Arc::new(move || {
                    s.with(|g, d, c| {
                        let an = f2(d);
                        let sc = an.as_ref().map_or(scale, |a| export::fit_scale(d, a, scale, a.picture_frames(a.fps), 8192.0));
                        export::sheet_files(g, c, d, an.as_ref(), sc, false).map(|(_, f, _)| f)
                    })
                    .unwrap_or_default()
                }),
            });
            let s = snap.clone();
            v.push(crate::project::assets::Provided {
                source: src.clone(),
                kind: crate::project::assets::Kind::Other,
                name: format!("{nm} animated GIF"),
                detail: format!("transparent, {} fps {tag}", a.fps),
                files: Arc::new(move || {
                    s.with(|_, d, c| {
                        let an = find(d);
                        let sc = an.as_ref().map_or(scale, |a| export::fit_scale(d, a, scale, 1, 512.0));
                        export::anim_image(c, d, an.as_ref(), sc, Format::Gif).map(|(n, b, _)| vec![(n, b)])
                    })
                    .unwrap_or_default()
                }),
            });
        }
        v
    }
}
