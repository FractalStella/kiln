use super::*;

impl Shell {
    pub(super) fn publish_assets(&mut self) {
        for i in 0..self.tabs.len() {
            let tab = &self.tabs[i];
            let id = self.tabs[i].id();
            let rev = tab.revision();
            if rev.is_some_and(|r| self.asset_rev.get(id) == Some(&r)) {
                continue;
            }
            let Ok(list) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.assets())) else { continue };
            let sig = list.iter().map(|a| format!("{}|{}|{:?}", a.name, a.detail, a.kind as u8)).collect::<Vec<_>>().join(";");
            let changed = rev.is_some_and(|r| self.asset_rev.get(id) != Some(&r)) && (!list.is_empty() || self.asset_sig.contains_key(id));
            if let Some(r) = rev {
                self.asset_rev.insert(id, r);
            }
            if changed || self.asset_sig.get(id).map_or(!list.is_empty(), |s| *s != sig) {
                self.asset_sig.insert(id, sig);
                crate::project::assets::provide(id, list);
            }
        }
    }

    /// What the picture of the open file on Home shows: the work itself if its tab says where that is, else the whole tab.
    fn picture_rect(&self) -> Option<egui::Rect> {
        self.tabs.get(self.cur).and_then(|t| t.picture_area()).or(self.content_rect)
    }

    pub(super) fn capture_thumb(&mut self, ctx: &egui::Context) {
        let (Some(file), Some(rect), Some(dir)) =
            (self.project_path.clone(), self.picture_rect(), self.data_dir.as_ref().map(|d| d.join("thumbs")))
        else {
            return;
        };
        self.thumb_last = Instant::now();
        let ppp = ctx.pixels_per_point();
        let out = home::thumb_path(&dir, &file);
        ctx.request_screenshot(move |img| {
            std::thread::spawn(move || {
                let inside =
                    rect.intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(img.size[0] as f32, img.size[1] as f32) / ppp));
                if !inside.is_positive() {
                    return;
                }
                let part = img.region(&inside, Some(ppp));
                let (w, h) = (part.size[0] as u32, part.size[1] as u32);
                if w < 8 || h < 8 {
                    return;
                }
                let px: Vec<u8> = part.pixels.iter().flat_map(|c| c.to_array()).collect();
                let Some(full) = image::RgbaImage::from_raw(w, h, px) else { return };
                let small = image::imageops::resize(&full, 360, (360 * h / w).max(1), image::imageops::FilterType::Triangle);
                if let Ok(b) = crate::imgfmt::png(small.width(), small.height(), small.as_raw(), image::ExtendedColorType::Rgba8) {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = crate::util::files::save_file(&out, &b);
                }
            });
        });
    }
}
