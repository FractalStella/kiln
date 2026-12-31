//! Moving pictures in and out: import and load starts, finished loads, export and the noise canvas.
use super::*;

/// Whether `b` is a frames file as Kiln writes it (`Frames::json`): other programs name their list `frames` too, but
/// put other things in it.
fn is_frames_file(b: &[u8]) -> bool {
    use serde_json::Value;
    const KEYS: [&str; 5] = ["x", "y", "w", "h", "ms"];
    let Ok(Value::Object(file)) = serde_json::from_slice(b) else { return false };
    let ours = |f: &Value| {
        let known = |k: &String| KEYS.contains(&k.as_str()) || super::nodes::SPRITE_KEYS.contains(&k.as_str());
        f.as_object().is_some_and(|f| f.keys().all(known) && KEYS.iter().all(|k| f.get(*k).is_some_and(Value::is_u64)))
    };
    file.len() == 1 && file.get("frames").and_then(Value::as_array).is_some_and(|l| !l.is_empty() && l.iter().all(ours))
}

/// Whether a sprite sheet's frames may be written at `p`, which the save window did not ask about: nothing is there, or
/// an earlier export of the same kind.
pub(super) fn may_replace(p: &std::path::Path) -> bool {
    !p.exists() || std::fs::read(p).is_ok_and(|b| is_frames_file(&b))
}

impl Paint {
    pub(super) fn export_as(
        &mut self,
        doc: &mut Doc,
        name: &str,
        fmt: file_formats::ExportFmt,
        quality: u8,
        tags: crate::modules::PictureTags,
        colour: file_formats::ExportColour,
        times: u32,
    ) {
        let n = format!("{name}.{}", fmt.ext());
        let (label, ext) = (fmt.label(), fmt.ext());
        // Encoded on the dialog's worker thread once a place is picked: a big canvas took seconds on the UI (B8).
        // The picture comes from the kept all-layers picture, which composes only what changed since it was read.
        // An open adjustment's preview is not the picture yet, so it stays out of the file.
        let held = self.unpreviewed(doc);
        let flat = match &held {
            Some(b) => doc.stack.flat(b),
            None => doc.flat(),
        };
        let job = fmt.prepare(&doc.stack, held.as_ref().unwrap_or(&doc.buf), flat, tags, quality, colour).enlarged(times);
        crate::ui::files::save(
            move || crate::ui::files::Dialog::new().add_filter(label, &[ext]).set_file_name(&n),
            move |p| {
                let beside = job.beside().map(|json| (p.with_extension("frames.json"), json));
                if let Some((p, _)) = &beside
                    && !may_replace(p)
                {
                    anyhow::bail!("{} is not a frames file from Kiln: move it, or export under another name", p.display());
                }
                let b = job.encode().map_err(|e| anyhow::anyhow!("Export failed: {e}"))?;
                crate::util::files::save_file(p, &b).map_err(|e| anyhow::anyhow!("Could not write {}: {e}", p.display()))?;
                if let Some((p, json)) = beside {
                    crate::util::files::save_file(&p, json).map_err(|e| anyhow::anyhow!("Could not write {}: {e}", p.display()))?;
                }
                Ok(format!("Saved {}", p.display()))
            },
        );
    }
    /// A new canvas from the picture on the clipboard (a screenshot, say).
    pub(super) fn canvas_from_clipboard(&mut self, cx: &mut TabCtx) {
        let Some((w, h, px)) = crate::platform::clipboard::paste_image().filter(|(w, h, d)| *w > 0 && *h > 0 && d.len() == w * h * 4)
        else {
            self.status = "There is no picture on the clipboard".into();
            return;
        };
        let max = self.max_side();
        if w.max(h) > max as usize {
            self.status = format!("The copied picture is {w} × {h}: the largest canvas is {max} on a side");
            return;
        }
        // A picture smaller than a canvas may be lies in the middle of the smallest one.
        let img = Img { w: w as i32, h: h as i32, d: px };
        let img = ops::crop_pad(&img, img.w.max(new_texture::MIN_SIDE), img.h.max(new_texture::MIN_SIDE), 1, 1);
        self.add_tex(cx, "Pasted", img.w, img.h, img.d);
    }
    pub(super) fn start_import(&mut self, p: &std::path::Path) {
        self.start_import_as(p, false);
    }
    pub(super) fn start_import_as(&mut self, p: &std::path::Path, into: bool) {
        self.start_load(p, loading::Want::Import { into });
    }
    pub(super) fn start_load(&mut self, p: &std::path::Path, want: loading::Want) {
        self.status = format!("Opening {}", p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
        self.canvases.loads.start(p, want);
    }
    /// Opens the pictures the worker threads finished reading, as each was asked for.
    pub(super) fn take_loads(&mut self, doc: &mut Option<Doc>, cx: &mut TabCtx, ctx: &egui::Context) {
        if self.canvases.loads.busy() || !self.canvases.imports.is_empty() {
            // The worker cannot wake the UI, and a waiting picture shows once the open window closes: look again shortly.
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        for l in self.canvases.loads.poll() {
            let got = match l.got {
                Ok(got) => got,
                Err(e) => {
                    self.status = e;
                    continue;
                }
            };
            self.status.clear();
            let name = l.path.file_stem().and_then(|s| s.to_str()).unwrap_or("image").to_string();
            let (w, h, d, layered, tags) = match got {
                loading::Picture::Flat { w, h, d, note, tags } => {
                    if let Some(note) = note {
                        self.note(note);
                    }
                    (w, h, d, None, tags)
                }
                loading::Picture::Layered { stack, live, flat } => {
                    (live.w as u32, live.h as u32, flat, Some(Box::new((*stack, *live))), None)
                }
            };
            match l.want {
                loading::Want::Import { into } => {
                    let max = self.max_side();
                    // Too big for a canvas, it starts shrunk with its shape kept, not cut to the limit on each side.
                    let (iw, ih) = dialogs::fit_size(w as i32, h as i32, max, max, false);
                    self.canvases.imports.push_back(Dialog::Import {
                        name,
                        img: Img { w: w as i32, h: h as i32, d },
                        into: into && self.canvases.cur.is_some(),
                        w: iw.max(new_texture::MIN_SIDE),
                        h: ih.max(new_texture::MIN_SIDE),
                        layered,
                        smooth: true,
                        tags,
                    });
                }
                loading::Want::Layer { into } => {
                    let Some(dc) = doc.as_mut().filter(|d| d.id == into) else {
                        self.status = "The canvas the picture was for is no longer the open one: add it again".into();
                        continue;
                    };
                    // What is under way on the canvas becomes its own undo step first.
                    self.settle(dc);
                    dc.stack.add(&mut dc.buf, None, Some(name));
                    self.place_import(dc, Img { w: w as i32, h: h as i32, d });
                    Self::mark_changed(dc);
                }
                loading::Want::Asset => {
                    let side = new_texture::MIN_SIDE as u32..=self.max_side() as u32;
                    if !side.contains(&w) || !side.contains(&h) {
                        self.status = format!("Paint edits pictures from {} to {} pixels a side", side.start(), side.end());
                        continue;
                    }
                    let id = self.add_tex(cx, &name, w as i32, h as i32, d);
                    if let Some(tags) = tags {
                        cx.shared.set_texture_tags(id, tags);
                    }
                    self.canvases.linked = Some(id);
                }
            }
        }
        // One window at a time: several pictures opened at once are offered one after the other.
        if self.dialog.is_none() {
            self.dialog = self.canvases.imports.pop_front();
        }
    }

    pub(super) fn draw_noise(w: i32, h: i32) -> Vec<u8> {
        let mut i = Img::new(w, h);
        i.d.chunks_mut(4).for_each(|p| p[3] = 255);
        i.d.chunks_mut(4).for_each(|p| p[..3].fill(128));
        ops::add_noise(&mut i, 15.0, 7, [0, 0]);
        i.d
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/loads/tests.rs"]
mod tests;
