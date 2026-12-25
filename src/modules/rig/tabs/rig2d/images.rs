use super::*;

pub fn is_image(p: &std::path::Path) -> bool {
    crate::imgfmt::is_image(p)
}

/// Pictures read for new layers, with where they go and what could not be read.
pub struct Pictures {
    read: Vec<(String, image::RgbaImage)>,
    bad: Vec<String>,
    at: Option<V2>,
}

fn read_pictures(paths: &[PathBuf], max: u32, at: Option<V2>) -> Pictures {
    let mut out = Pictures { read: vec![], bad: vec![], at };
    for p in paths {
        let nm = p.file_stem().map_or("image".to_string(), |s| s.to_string_lossy().into_owned());
        match crate::imgfmt::open(p) {
            Ok(i) => {
                let i = i.to_rgba8();
                if i.width() == 0 || i.height() == 0 || i.width() > max || i.height() > max {
                    out.bad.push(format!("{nm} (too large)"));
                } else {
                    out.read.push((nm, i));
                }
            }
            Err(e) => out.bad.push(format!("{nm} ({e})")),
        }
    }
    out
}

pub fn bone_color(id: u32) -> Color32 {
    // The golden ratio spreads neighbouring bones over different groups.
    crate::theme::GROUPS[((id as f32 * 0.618_034 + 0.47).fract() * 8.0) as usize % 8]
}

impl Rig2d {
    pub(super) fn import_images_dialog(&mut self, ctx: &egui::Context) {
        if self.doc.is_none() {
            self.open_dialog(ctx);
            return;
        }
        if self.multi.img_rx.is_none() {
            self.multi.img_rx = Some(crate::modules::dialog_thread(ctx, || {
                crate::ui::files::Dialog::new().add_filter("Images", &crate::imgfmt::EXTS).pick_files()
            }));
        }
    }
    pub(super) fn poll_images(&mut self) {
        if let Some(rx) = &self.multi.img_load {
            match rx.0.try_recv() {
                Ok(p) => {
                    self.multi.img_load = None;
                    self.place_pictures(p);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.multi.img_load = None;
                    self.status = "Could not read the pictures. Try adding them again.".into();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let Some(rx) = &self.multi.img_rx else { return };
        match rx.try_recv() {
            Ok(r) => {
                self.multi.img_rx = None;
                if let Some(ps) = r {
                    self.add_image_layers(&ps, None);
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => self.multi.img_rx = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    pub(super) fn add_image_layers(&mut self, paths: &[PathBuf], at: Option<V2>) {
        if self.doc.is_none() {
            return;
        }
        let max = self.gpu.device.limits().max_texture_dimension_2d;
        // Big pictures take a while to decode, so the window keeps drawing meanwhile.
        match &self.ectx {
            Some(ctx) if !cfg!(test) => {
                if self.multi.img_load.is_some() {
                    self.status = "Still reading the pictures from before".into();
                    return;
                }
                let paths = paths.to_vec();
                self.status = "Reading the pictures…".into();
                let work = crate::modules::working("Reading pictures");
                self.multi.img_load = Some((crate::modules::dialog_thread(ctx, move || read_pictures(&paths, max, at)), work));
            }
            _ => self.place_pictures(read_pictures(paths, max, at)),
        }
    }
    fn place_pictures(&mut self, pictures: Pictures) {
        let Some(doc) = self.doc.as_ref() else { return };
        let Pictures { read: imgs, bad, at } = pictures;
        if imgs.is_empty() {
            if !bad.is_empty() {
                self.status = format!("Could not import: {}", bad.join(", "));
            }
            return;
        }
        let (dw, dh) = (doc.width as f32, doc.height as f32);
        let (mut parent, mut after) = match self.sel {
            Sel::Node(i) if i < doc.nodes.len() => {
                if matches!(doc.nodes[i].kind, Kind::Group { .. }) {
                    (Some(i), None)
                } else {
                    (doc.nodes[i].parent, Some(i))
                }
            }
            _ => (None, None),
        };
        if parent.is_some_and(|p| doc.ext.scene.cameras.contains_key(&p) || doc.fx.is_effect(p)) {
            parent = None;
            after = None;
        }
        let pw = parent.and_then(|p| self.pose.as_ref().and_then(|ps| ps.nodes.get(p)).map(|n| n.world)).unwrap_or(IDENT);
        let ip = inv(&pw);
        let sc: Vec<f32> = imgs.iter().map(|(_, i)| (dw * 0.9 / i.width() as f32).min(dh * 0.9 / i.height() as f32).min(1.0)).collect();
        let gap = 16.0;
        let total: f32 = imgs.iter().zip(&sc).map(|((_, i), s)| i.width() as f32 * s).sum::<f32>() + gap * (imgs.len() - 1) as f32;
        let mid = at.unwrap_or(self.multi.view_mid);
        let mut x = mid[0] - total / 2.0;
        let mut ids = vec![];
        for ((nm, i), s) in imgs.iter().zip(&sc) {
            let (w, h) = (i.width(), i.height());
            let cx = x + w as f32 * s / 2.0;
            x += w as f32 * s + gap;
            let l = apply(&ip, cx, mid[1]);
            let node = self.blank_layer(
                nm,
                parent,
                Xf { x: l[0], y: l[1], sx: *s, sy: *s, ..Default::default() },
                w,
                h,
                GpuTex::rgba8(&self.gpu, w, h, i.as_raw()),
                Some(i.as_raw()),
            );
            let doc = self.doc.as_mut().unwrap();
            let id = doc.nodes.len();
            doc.nodes.push(node);
            self.link_new_node(id, parent, after);
            self.doc.as_mut().unwrap().update_src(id);
            after = Some(id);
            ids.push(id);
        }
        let last = ids.last().copied();
        let n = ids.len();
        self.set_items(ids, vec![], last.map(Sel::Node));
        let scaled = sc.iter().any(|s| *s < 1.0);
        self.status = format!(
            "Imported {n} image{} as layer{}{}{}",
            if n == 1 { "" } else { "s" },
            if n == 1 { "" } else { "s" },
            if scaled { " (scaled down to fit the canvas)" } else { "" },
            if bad.is_empty() { String::new() } else { format!(" · could not read: {}", bad.join(", ")) }
        );
        bump_rev();
        self.dirty = true;
        self.refresh_pose();
        self.commit();
    }
    pub(super) fn bones_of_selection(&self) -> HashSet<u32> {
        let mut out = HashSet::new();
        let Some(doc) = &self.doc else { return out };
        let nodes = self.sel_items().0;
        if nodes.is_empty() {
            return out;
        }
        for id in self.layers_under(&nodes) {
            if let Some(bd) = doc.layer(id).and_then(|l| l.bind.as_ref()) {
                out.extend(bd.used());
            }
            if let Some(a) = doc.attach_of(id) {
                out.insert(a.bone);
            }
        }
        for id in nodes {
            if let Some(a) = doc.attach_of(id) {
                out.insert(a.bone);
            }
        }
        out
    }
    pub(super) fn layer_bones(&self, id: Id) -> (Vec<u32>, Option<u32>) {
        let Some(doc) = &self.doc else { return (vec![], None) };
        (doc.layer(id).and_then(|l| l.bind.as_ref()).map(|b| b.used()).unwrap_or_default(), doc.attach_of(id).map(|a| a.bone))
    }
    pub(super) fn layers_of_bone(&self, b: u32) -> Vec<Id> {
        let Some(doc) = &self.doc else { return vec![] };
        (0..doc.nodes.len())
            .filter(|i| {
                doc.is_live(*i)
                    && (doc.layer(*i).is_some_and(|l| l.bind.as_ref().is_some_and(|bd| bd.used().contains(&b)))
                        || doc.attach_of(*i).is_some_and(|a| a.bone == b))
            })
            .collect()
    }
}
