//! Deleted canvases: they wait here, whole, under Deleted in the canvas list (gallery.rs), and can be restored for
//! `KEPT_DAYS`. They are saved with the project in the files they had (layers, references, recording), with their flat
//! picture in `trash/`.
use super::{Doc, Paint, QuickAnim, guides, layers, packing, references, timelapse};
use crate::modules::{LaterEntries, PictureTags, SharedTex, TabCtx};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// The mail an Undo on the message sends Paint.
pub(super) const PUT_BACK: &str = "put_back_canvases";
const KEPT_DAYS: i64 = 30;
const DAY: i64 = 24 * 60 * 60;

/// A canvas to take out of the project, and its place among the tabs when it had one.
pub(super) struct Gone {
    pub(super) id: u32,
    pub(super) tab: Option<usize>,
}

/// What the project file says of a deleted canvas.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct About {
    pub(super) name: String,
    pub(super) w: u32,
    pub(super) h: u32,
    tags: PictureTags,
    /// The page it was in a booklet.
    role: crate::gfx::booklet::pages::Role,
    /// The Unix second it was deleted.
    pub(super) when: i64,
}

pub(super) struct Deleted {
    pub(super) about: About,
    /// Blank ones come back only with the Undo on their message: they are not in the list and not saved.
    pub(super) blank: bool,
    /// The flat picture: its pixels, or the file it was saved as until it is needed.
    flat: Option<Arc<Vec<u8>>>,
    png: Arc<OnceLock<Vec<u8>>>,
    rev: u32,
    pub(super) thumb: Option<eframe::egui::TextureHandle>,
    pub(super) doc: Option<Doc>,
    pub(super) kept: Option<Arc<layers::Kept>>,
    pub(super) refs: Vec<references::Reference>,
    pub(super) guides: Option<guides::Guides>,
    pub(super) rec: Option<timelapse::Rec>,
    pub(super) anim: Option<QuickAnim>,
    /// Its place among the project's canvases.
    at: usize,
    tab: Option<usize>,
    fresh: bool,
    /// It was the file's main picture (`Canvases::main`).
    main: bool,
}

impl Deleted {
    /// The shared texture again, under the number `id`. None when its file cannot be read.
    fn texture(&self, id: u32) -> Option<SharedTex> {
        let About { name, w, h, tags, .. } = self.about.clone();
        let rgba = match &self.flat {
            Some(px) => px.clone(),
            None => {
                let (pw, ph, px) = crate::imgfmt::decode_rgba(self.png.get()?)?;
                (pw == w && ph == h).then(|| Arc::new(px))?
            }
        };
        Some(SharedTex { id, name, w, h, rgba, rev: self.rev, tags })
    }

    /// The mark its layers are saved with (`layers::picture_mark`).
    pub(super) fn mark(&self) -> Option<packing::Mark> {
        self.flat.clone().map(packing::Mark::Of)
    }

    /// Makes the file of its flat picture, on any thread. It is kept for the next save.
    fn picture_file(&self) -> impl FnOnce() -> Vec<u8> + Send + Sync + use<> {
        let (png, flat, w, h, tags) = (self.png.clone(), self.flat.clone(), self.about.w, self.about.h, self.about.tags);
        move || {
            let made = || crate::imgfmt::png_tagged(w, h, flat.as_ref().map_or(&[][..], |px| &px[..]), tags).unwrap_or_default();
            png.get_or_init(made).clone()
        }
    }
}

impl Paint {
    /// Takes the canvases out of the project into the trash and says so, with an Undo. `blank`: nothing is on them.
    pub(super) fn take_out(&mut self, cx: &mut TabCtx, gone: Vec<Gone>, blank: bool) {
        let mut taken = vec![];
        for Gone { id, tab } in gone {
            let Some(at) = cx.shared.textures.iter().position(|t| t.id == id) else { continue };
            // Rulers of an old file move into its layers when it is opened (`load_doc`): that is where they are kept.
            let old_rulers = self.rules.old_rulers.get(&id).is_some_and(|r| !r.is_empty());
            let mut doc = self.canvases.docs.remove(&id).or_else(|| old_rulers.then(|| self.load_doc(cx, id)).flatten());
            if let Some(d) = &mut doc {
                // What is open on it finishes there, and its picture is the one deleted.
                if self.canvases.cur == Some(id) {
                    self.settle(d);
                }
                if d.push_at.get().is_some() {
                    Self::publish(d, cx);
                }
                d.layers_gpu = None;
            }
            let t = cx.shared.textures.remove(at);
            let deleted = Deleted {
                about: About {
                    name: t.name,
                    w: t.w,
                    h: t.h,
                    tags: t.tags,
                    role: self.joined.links.role(id),
                    when: crate::util::time::unix_now(),
                },
                blank,
                flat: Some(t.rgba),
                png: Default::default(),
                rev: t.rev,
                thumb: self.canvases.thumbs.remove(&id).map(|(_, thumb)| thumb),
                doc,
                kept: self.canvases.kept.remove(&id),
                refs: self.canvases.refs.remove(&id).unwrap_or_default(),
                guides: self.rules.guides.remove(&id),
                rec: self.lapse.timelapse.remove(&id),
                anim: self.canvases.anims.remove(&id),
                at,
                tab,
                fresh: self.canvases.fresh.remove(&id),
                main: self.canvases.main == Some(id),
            };
            self.canvases.was_at.extend(self.board.board_pos.remove(&id).map(|place| (id, place)));
            self.rules.aid_check.forget();
            taken.push((id, deleted));
        }
        let said = match (taken.as_slice(), blank) {
            ([], _) => return,
            ([(_, one)], true) => format!("Blank canvas removed: {}", one.about.name),
            (more, true) => format!("{} blank canvases removed", more.len()),
            ([(_, one)], false) => format!("Canvas deleted: {}", one.about.name),
            (more, false) => format!("{} canvases deleted", more.len()),
        };
        // The blank ones of the message before have no Undo any more.
        self.canvases.trash.retain(|_, t| !t.blank);
        self.canvases.undo_delete = taken.iter().map(|(id, _)| *id).collect();
        self.canvases.trash.extend(taken);
        crate::modules::notify_undo(said, super::actions::TAB, PUT_BACK);
    }

    /// Undo on the message: the canvases removed last come back where they were.
    pub(super) fn take_mail(&mut self, cx: &mut TabCtx) {
        if crate::modules::mailbox::take(super::actions::TAB).iter().any(|(kind, _)| kind == PUT_BACK) {
            // The last one taken first, so that each place is what it was when the canvas went.
            let ids = std::mem::take(&mut self.canvases.undo_delete);
            let back: Vec<_> = ids.into_iter().rev().filter_map(|id| self.put_back(cx, id)).collect();
            let mut tabs: Vec<(usize, u32)> = back.into_iter().filter_map(|(tab, id)| Some((tab?, id))).collect();
            // The places of the tabs are all from before the first one went: from the left, each is right again.
            tabs.sort_unstable();
            for (tab, id) in tabs {
                self.open_at(tab, id);
            }
        }
    }

    /// Puts a deleted canvas back in the project and opens it.
    pub(super) fn restore(&mut self, cx: &mut TabCtx, id: u32) {
        if let Some((tab, id)) = self.put_back(cx, id) {
            self.open_at(tab.unwrap_or(usize::MAX), id);
        }
    }

    pub(super) fn open_at(&mut self, tab: usize, id: u32) {
        self.canvases.open.insert(tab.min(self.canvases.open.len()), id);
        self.select_tex(id);
    }

    /// Puts a deleted canvas back in the project, without a tab. Gives the place its tab had, if it had one, and
    /// its number now.
    fn put_back(&mut self, cx: &mut TabCtx, id: u32) -> Option<(Option<usize>, u32)> {
        let mut t = self.canvases.trash.remove(&id)?;
        // Another canvas may have the number: a file opened beside this one brings its own.
        let new = if cx.shared.texture(id).is_some() { cx.shared.next_id + 1 } else { id };
        let taken = |name: &str| cx.shared.textures.iter().any(|t| t.name == name);
        t.about.name = crate::util::text::numbered_name(&t.about.name, "_", taken);
        let Some(texture) = t.texture(new) else {
            self.status = format!("Could not read the picture of {}: it stays under Deleted", t.about.name);
            self.canvases.trash.insert(id, t);
            return None;
        };
        cx.shared.next_id = cx.shared.next_id.max(new);
        cx.shared.textures.insert(t.at.min(cx.shared.textures.len()), texture);
        self.canvases.own.insert(new);
        self.canvases.docs.extend(t.doc.map(|d| (new, Doc { id: new, ..d })));
        self.canvases.kept.extend(t.kept.map(|k| (new, k)));
        if !t.refs.is_empty() {
            self.canvases.refs.insert(new, t.refs);
        }
        self.rules.guides.extend(t.guides.map(|g| (new, g)));
        self.rules.aid_check.forget();
        self.lapse.timelapse.extend(t.rec.map(|r| (new, r)));
        self.canvases.anims.extend(t.anim.map(|a| (new, a)));
        if t.fresh {
            self.canvases.fresh.insert(new);
        }
        if new != id
            && let Some(place) = self.canvases.was_at.remove(&id)
        {
            self.canvases.was_at.insert(new, place);
        }
        self.joined.links.set_role(new, t.about.role);
        if t.main {
            self.canvases.main = Some(new);
        }
        Some((t.tab, new))
    }

    pub(super) fn trash_guides(&self) -> impl Iterator<Item = (u32, guides::Guides)> + '_ {
        self.canvases.trash.iter().filter(|(_, t)| !t.blank).filter_map(|(id, t)| Some((*id, t.guides.clone()?)))
    }

    /// What the project file says of each deleted canvas.
    pub(super) fn trash_list(&self) -> std::collections::BTreeMap<u32, About> {
        self.canvases.trash.iter().filter(|(_, t)| !t.blank).map(|(id, t)| (*id, t.about.clone())).collect()
    }

    pub(super) fn trash_files(&self) -> LaterEntries {
        let deleted = self.canvases.trash.iter().filter(|(_, t)| !t.blank);
        let files: Vec<_> = deleted.map(|(id, t)| (format!("trash/{id}.png"), t.picture_file())).collect();
        Box::new(move || files.into_iter().map(|(name, make)| (name, make())).collect())
    }

    /// Reads the deleted canvases, once everything kept by canvas was read: what is theirs moves over to them. Those
    /// deleted too long ago go for good.
    pub(super) fn load_trash(&mut self, list: std::collections::BTreeMap<u32, About>, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let now = crate::util::time::unix_now();
        for (id, about) in list {
            // No new canvas takes the number of a deleted one.
            cx.shared.next_id = cx.shared.next_id.max(id);
            cx.shared.put_by.insert(id);
            let png = e.get(&format!("trash/{id}.png")).cloned().unwrap_or_default();
            let expired = now - about.when >= KEPT_DAYS * DAY;
            let missing = png.is_empty() && !expired;
            if missing {
                crate::project::note_damage(format!("the deleted canvas “{}”", about.name));
            }
            let deleted = Deleted {
                blank: false,
                flat: None,
                png: Arc::new(png.into()),
                rev: 1,
                thumb: None,
                doc: None,
                kept: self.canvases.kept.remove(&id),
                refs: self.canvases.refs.remove(&id).unwrap_or_default(),
                guides: self.rules.guides.remove(&id),
                rec: self.lapse.timelapse.remove(&id),
                anim: self.canvases.anims.remove(&id),
                at: usize::MAX,
                tab: None,
                fresh: false,
                main: false,
                about,
            };
            if !expired && !missing {
                self.canvases.trash.insert(id, deleted);
            }
        }
    }

    /// Reads one picture of the list a frame: a saved one is a whole canvas.
    pub(super) fn trash_thumbs(&mut self, ctx: &eframe::egui::Context) {
        let mut unread = self.canvases.trash.iter_mut().filter(|(_, t)| t.thumb.is_none() && !t.blank);
        if let Some((id, t)) = unread.next() {
            let tex = t.texture(*id);
            let (w, h, px) = tex.as_ref().map_or((1, 1, &[0; 4][..]), |t| (t.w as usize, t.h as usize, &t.rgba[..]));
            t.thumb = Some(super::canvases::thumb_of(ctx, *id, w, h, px));
            if unread.next().is_some() {
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(all(test, feature = "m-engine"))]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/trash/tests.rs"]
mod tests;
