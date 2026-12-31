//! The layer stack as drawing steps for the GPU compositor (`gpu_stack.rs`), following `Stack::seen_in` exactly: an
//! isolated folder is a group, a pass-through folder at full opacity without a mask is its contents drawn in place,
//! a layer or folder with effects is a group of its effects picture under it, a clipped layer is cut to its base
//! layer's alpha and takes on the base's opacity. What the steps cannot say makes `draw_plan` return None, and the CPU
//! composes that frame.
use super::super::buf::PixBuf;
use super::folders::Node;
use super::{Correction, Layer, Stack, Wiggle};
use std::sync::Arc;

/// One of a layer's pictures, each a texture of its own on the GPU.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Picture {
    Pixels,
    Mask,
    Effects,
    /// A correction layer's table (`colour_map::Map::table`).
    Table,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Step {
    /// What follows up to the matching `End` is mixed on its own, then mixed in with this opacity and blend mode.
    Begin {
        opacity: f32,
        mode: u8,
    },
    End,
    Draw(Draw),
}

/// One picture of layer `k` (uid `uid`) mixed over what is below.
#[derive(Clone, PartialEq, Debug)]
pub struct Draw {
    pub k: usize,
    pub uid: u32,
    pub picture: Picture,
    pub opacity: f32,
    pub mode: u8,
    /// The layer colour (`layers::tinted`), when it is on.
    pub tint: Option<[u8; 3]>,
    /// The layer's mask hides part of it (the `Picture::Mask` texture of `uid`).
    pub masked: bool,
    /// Cut to the alpha of this layer's pixels (a clipped layer's base).
    pub clip: Option<u32>,
    /// A correction layer: what is under it goes through this.
    pub correction: Option<Arc<Correction>>,
    /// The layer shakes: it is drawn bent like this copy (`Wiggle::bend`).
    pub wiggle: Option<(Wiggle, u8)>,
}

/// The layer a clipped layer above it is cut to, as `seen_in` keeps it in `base_alpha`.
#[derive(Clone, Copy)]
enum Base {
    /// None yet, or a hidden one: clipped layers over it show nothing.
    Nothing,
    /// A shown plain layer: its pixels' alpha, and its opacity.
    Layer(u32, f32),
    /// A shown folder or correction, or a layer whose alpha also has its mask or effects in it: no texture holds that
    /// alpha.
    Unsupported,
}

impl Stack {
    /// The steps that draw the picture, bottom first, or None when it needs the CPU (the mask shown in grey, a
    /// folder with a mask, colour or clip, a pass-through folder that fades its contents in, a layer with effects
    /// that is clipped, a clip base that is a folder or has a mask or effects).
    pub fn draw_plan(&self, live: &PixBuf) -> Option<Vec<Step>> {
        if self.shows_mask() {
            return None;
        }
        let mut out = vec![];
        self.plan_level(&self.tree(), live, &self.wiggles(), &mut out)?;
        Some(out)
    }
    fn mask_shows(&self, k: usize, live: &PixBuf) -> bool {
        self.list[k].mask_on && self.mask_px(k, live).is_some()
    }
    fn plan_level(&self, nodes: &[Node], live: &PixBuf, wiggles: &[Option<Wiggle>], out: &mut Vec<Step>) -> Option<()> {
        let mut base = Base::Nothing;
        for node in nodes {
            let k = node.index();
            let l: &Layer = &self.list[k];
            let masked = self.mask_shows(k, live);
            let folder = matches!(node, Node::Folder(..));
            let effects = l.effects.any();
            if !l.clipped {
                base = match () {
                    _ if !l.shown => Base::Nothing,
                    _ if folder || masked || effects || l.correction.is_some() => Base::Unsupported,
                    _ => Base::Layer(l.uid, l.opacity),
                };
            }
            if !l.shown {
                continue;
            }
            let (clip, base_opacity) = match (l.clipped, base) {
                (false, _) => (None, 1.0),
                (true, Base::Nothing) => continue,
                (true, Base::Unsupported) => return None,
                (true, Base::Layer(uid, opacity)) => (Some(uid), opacity.clamp(0.0, 1.0)),
            };
            let tint = l.tint_on.then_some(l.tint);
            let wiggle = wiggles[k].map(|w| (w, self.picture));
            match node {
                // Its contents mix straight onto what is below; a fade by opacity or mask has no compositor step.
                Node::Folder(_, inside) if l.passes_through() => {
                    if masked || l.opacity < 1.0 {
                        return None;
                    }
                    self.plan_level(inside, live, wiggles, out)?;
                }
                Node::Folder(_, inside) => {
                    if masked || tint.is_some() || clip.is_some() {
                        return None;
                    }
                    out.push(Step::Begin { opacity: l.opacity, mode: l.mode });
                    if effects {
                        // As in `seen_in`: the contents mixed on their own, then over the folder's effects picture.
                        let draw = Draw {
                            k,
                            uid: l.uid,
                            picture: Picture::Effects,
                            opacity: 1.0,
                            mode: 0,
                            tint: None,
                            masked: false,
                            clip: None,
                            correction: None,
                            wiggle: None,
                        };
                        out.push(Step::Draw(draw));
                        out.push(Step::Begin { opacity: 1.0, mode: 0 });
                        self.plan_level(inside, live, wiggles, out)?;
                        out.push(Step::End);
                    } else {
                        self.plan_level(inside, live, wiggles, out)?;
                    }
                    out.push(Step::End);
                }
                Node::Layer(_) if l.correction.is_some() => {
                    let (opacity, correction) = (l.opacity * base_opacity, l.correction.clone());
                    let d = Draw {
                        k,
                        uid: l.uid,
                        picture: Picture::Table,
                        opacity,
                        mode: l.mode,
                        tint: None,
                        masked,
                        clip,
                        correction,
                        wiggle,
                    };
                    out.push(Step::Draw(d));
                }
                Node::Layer(_) if effects => {
                    if clip.is_some() {
                        return None;
                    }
                    let draw = |picture, tint, masked| Draw {
                        k,
                        uid: l.uid,
                        picture,
                        opacity: 1.0,
                        mode: 0,
                        tint,
                        masked,
                        clip: None,
                        correction: None,
                        wiggle,
                    };
                    out.push(Step::Begin { opacity: l.opacity, mode: l.mode });
                    out.push(Step::Draw(draw(Picture::Effects, None, false)));
                    out.push(Step::Draw(draw(Picture::Pixels, tint, masked)));
                    out.push(Step::End);
                }
                Node::Layer(_) => {
                    let opacity = l.opacity * base_opacity;
                    let d = Draw {
                        k,
                        uid: l.uid,
                        picture: Picture::Pixels,
                        opacity,
                        mode: l.mode,
                        tint,
                        masked,
                        clip,
                        correction: None,
                        wiggle,
                    };
                    out.push(Step::Draw(d));
                }
            }
        }
        Some(())
    }
    /// Every pixel and mask buffer with its layer's uid, the live one included where it belongs (as `pixels` and
    /// `mask_px` find them), for the GPU stack to copy what changed. Folders have no pictures, and
    /// correction layers only their mask.
    pub fn picture_bufs<'a>(&'a mut self, live: &'a mut PixBuf) -> Vec<(u32, Picture, &'a mut PixBuf)> {
        let (active, mask_edit) = (self.active, self.mask_edit);
        let mut out = vec![];
        let current = &self.list[active];
        if !current.folder && (mask_edit || current.correction.is_none()) {
            out.push((current.uid, if mask_edit { Picture::Mask } else { Picture::Pixels }, live));
        }
        for (k, l) in self.list.iter_mut().enumerate() {
            if l.folder {
                continue;
            }
            if l.correction.is_none()
                && (k != active || mask_edit)
                && let Some(b) = l.buf.as_mut()
            {
                out.push((l.uid, Picture::Pixels, b));
            }
            if (k != active || !mask_edit)
                && let Some((_, m)) = l.masks.iter_mut().find(|(id, _)| *id == l.mask_id)
            {
                out.push((l.uid, Picture::Mask, m));
            }
        }
        out
    }
}
