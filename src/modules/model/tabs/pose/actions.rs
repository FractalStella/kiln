use super::*;
use anyhow::Context as _;

impl Pose {
    pub(super) fn fresh() -> Pose {
        Pose {
            grabbed: Grabbed::default(),
            gizmo: 0,
            figures: vec![],
            pending: None,
            doc: Doc::default(),
            seen: Doc::default(),
            hist: crate::ui::history::History::new(Doc::default(), 100),
            rev: 0,
            meshes: vec![],
            sel: None,
            joint: None,
            drag: None,
            flying: false,
            speed: 2.0,
            carry: None,
            from_model: false,
            tex: None,
            ids: vec![],
            todo: vec![],
            last_body: (Body::default(), 1.75, None),
            open: Default::default(),
            front: None,
            export: Default::default(),
            thumbs: HashMap::new(),
            drawn: 0,
        }
    }

    pub(super) fn cur(&self) -> usize {
        self.doc.cur.min(self.doc.scenes.len().saturating_sub(1))
    }

    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        let (w, h) = SIZES[self.doc.size as usize % SIZES.len()];
        crate::theme::status_bar(
            ui,
            "pose",
            |ui| {
                crate::theme::fact(ui, "things", crate::util::text::pl(format!("{} thing(s)", self.sc().props.len())));
                if let Some(k) = self.figure_picked() {
                    crate::theme::fact(ui, "joints", format!("{}: {} joints", self.label(k), JN.len()));
                }
            },
            |ui| {
                crate::theme::fact(ui, "shot", format!("Shot {w} × {h}"));
                crate::theme::fact(ui, "scenes", crate::util::text::pl(format!("{} scene(s)", self.doc.scenes.len())));
            },
        );
    }

    pub(super) fn sc(&self) -> &Scene {
        &self.doc.scenes[self.cur()]
    }

    pub(super) fn sc_mut(&mut self) -> &mut Scene {
        let c = self.cur();
        &mut self.doc.scenes[c]
    }

    /// What the prop at `k` is called, numbered when an earlier one has the same name.
    pub(super) fn label(&self, k: usize) -> String {
        let name = |p: &Prop| match p.mesh {
            Some(m) => self.meshes.get(m).map_or_else(|| "Missing mesh".into(), |m| m.name.clone()),
            None if is_mann(p) && p.figure == 9 => {
                self.figures.iter().find(|f| f.0 == p.custom).map_or_else(|| "Missing figure".into(), |f| f.1.name.clone())
            }
            None if is_mann(p) => FIGS[p.figure as usize % FIGS.len()].into(),
            None => PROPS[p.kind as usize % PROPS.len()].into(),
        };
        let props = &self.sc().props;
        let Some(own) = props.get(k).map(&name) else { return String::new() };
        match props[..k].iter().filter(|p| name(p) == own).count() {
            0 => own,
            n => format!("{own} {}", n + 1),
        }
    }

    pub(super) fn spot(&self) -> Vec3 {
        let c = cam_of(&self.sc().view);
        if c.fwd.y < -0.05 {
            let t = -c.eye.y / c.fwd.y;
            if t < 8.0 {
                return c.eye + c.fwd * t;
            }
        }
        let p = c.eye + Vec3::new(c.fwd.x, 0.0, c.fwd.z).normalize_or_zero() * 2.5;
        Vec3::new(p.x, 0.0, p.z)
    }

    pub(super) fn add(&mut self, c: Carry, at: Vec3) {
        let p = match c {
            Carry::Custom(k) => {
                let Some((key, _)) = self.figures.get(k) else { return };
                let mut p = mannequin(at.x, at.z);
                p.figure = 9;
                p.custom = *key;
                p.color = [255, 255, 255];
                p.height = natural(&p);
                p.pos[1] = 0.0;
                apply_preset(&mut p, 0);
                let lo = lowest(&p);
                p.pos[1] -= lo;
                p
            }
            Carry::Figure(f) => figure_prop(f, at.x, at.z),
            Carry::Prop(0) => mannequin(at.x, at.z),
            Carry::Prop(k) => Prop { kind: k, pos: [at.x, 0.0, at.z], ..Prop::default() },
            Carry::Mesh(m) => Prop { kind: 1, mesh: Some(m), pos: [at.x, 0.0, at.z], color: [255, 255, 255], ..Prop::default() },
        };
        let cam = cam_of(&self.sc().view);
        let mut p = p;
        p.rot[0] = (-cam.fwd.x).atan2(-cam.fwd.z).to_degrees() + 180.0;
        p.rot[0] = (p.rot[0] / 15.0).round() * 15.0;
        let s = self.sc_mut();
        s.props.push(p);
        self.sel = Some(s.props.len() - 1);
        self.joint = None;
    }

    pub(super) fn add_mesh(&mut self, m: Mesh) {
        if m.tris.is_empty() {
            notify(Level::Warn, "That file has no 3D mesh Kiln can use. Export it again as .glb with the model included");
            return;
        }
        self.meshes.push(Arc::new(m));
        let at = self.spot();
        self.add(Carry::Mesh(self.meshes.len() - 1), at);
        self.rev += 1;
    }

    pub(super) fn focus(&self) -> Vec3 {
        let sc = self.sc();
        match self.sel.and_then(|i| sc.props.get(i)) {
            Some(p) if is_mann(p) => {
                let w = fk(p);
                joint_pos(&w, self.joint.unwrap_or(2).min(16))
            }
            Some(p) => Vec3::from(p.pos) + Vec3::Y * 0.4 * p.size[1],
            None => {
                let c = cam_of(&sc.view);
                if c.fwd.y < -0.05 {
                    let t = (-c.eye.y / c.fwd.y).min(10.0);
                    c.eye + c.fwd * t
                } else {
                    c.eye + c.fwd * 3.0
                }
            }
        }
    }

    pub(super) fn run(&mut self, what: &str) {
        match what {
            "render" => {
                let (w, h) = SIZES[self.doc.size as usize % SIZES.len()];
                let sc = self.sc().clone();
                let meshes = self.meshes.clone();
                let name = format!("{}.png", sc.name);
                crate::ui::files::save(
                    move || {
                        crate::ui::files::Dialog::new()
                            .for_module(Some("pose"))
                            .set_title("Save the picture")
                            .add_filter("PNG", &["png"])
                            .set_file_name(name)
                    },
                    move |path| {
                        crate::util::files::save_file(path, picture(&sc, &meshes, w, h)?)?;
                        let extra = if sc.guides && sc.guides_file {
                            let g = rooms::lines_png(rooms::guides_cam(&cam_of(&sc.view), w as f32, h as f32), w as usize, h as usize);
                            let gp = path.with_file_name(format!(
                                "{}_guides.png",
                                path.file_stem().map_or_else(|| "pose".into(), |s| s.to_string_lossy().to_string())
                            ));
                            crate::util::files::save_file(&gp, crate::imgfmt::png(w, h, &g, image::ExtendedColorType::Rgba8)?)?;
                            format!(" and the guides to {}", gp.display())
                        } else {
                            String::new()
                        };
                        Ok(format!("Rendered {w} × {h} to {}{extra}", path.display()))
                    },
                );
            }
            "dup" => {
                if let Some(k) = self.sel {
                    let s = self.sc_mut();
                    if let Some(p) = s.props.get(k).cloned() {
                        let mut p = p;
                        p.pos[0] += 0.6;
                        s.props.push(p);
                        self.sel = Some(s.props.len() - 1);
                    }
                }
            }
            "delete" => {
                if let Some(k) = self.sel.take() {
                    self.joint = None;
                    let s = self.sc_mut();
                    if k < s.props.len() {
                        s.props.remove(k);
                    }
                }
            }
            "turn" | "turnback" => {
                if let Some(k) = self.sel {
                    let d = if what == "turn" { 15.0 } else { -15.0 };
                    if let Some(p) = self.sc_mut().props.get_mut(k) {
                        p.rot[0] = (p.rot[0] + d).rem_euclid(360.0);
                    }
                }
            }
            "look_random" => {
                if let Some(k) = self.sel {
                    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64);
                    if let Some(p) = self.sc_mut().props.get_mut(k) {
                        look::randomize(&mut p.look, seed);
                    }
                }
            }
            "char_save" | "char_glb" | "char_vrm" => {
                if let Some(k) = self.sel {
                    if let Some(p) = self.sc().props.get(k).cloned() {
                        if p.figure == 9 || body_of(&p).is_none() {
                            notify(Level::Warn, "Pick Woman, Man or a stylised figure first");
                        } else {
                            let (vrm, save) = (what == "char_vrm", what == "char_save");
                            let nm = format!(
                                "character.{}",
                                if save {
                                    "kchar"
                                } else if vrm {
                                    "vrm"
                                } else {
                                    "glb"
                                }
                            );
                            crate::ui::files::save(
                                move || {
                                    let d = crate::ui::files::Dialog::new()
                                        .for_module(Some("pose"))
                                        .set_title(if save { "Save the character" } else { "Export the character" })
                                        .set_file_name(nm);
                                    if save {
                                        d.add_filter("Kiln character", &["kchar"])
                                    } else if vrm {
                                        d.add_filter("VRM", &["vrm"])
                                    } else {
                                        d.add_filter("glTF", &["glb"])
                                    }
                                },
                                move |path| {
                                    if save {
                                        let c = look::library::record(&p);
                                        let kept = clips::STATE.lock().ok().and_then(|g| g.clone());
                                        let c = clips::with_character(c, kept.as_ref());
                                        crate::util::files::save_file(path, crate::project::canonical::to_vec(&c))
                                            .map(|_| format!("Saved {}", path.display()))
                                            .map_err(anyhow::Error::from)
                                    } else {
                                        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                                        let bytes = glbfig::build(&p, vrm, &name)?;
                                        crate::util::files::save_file(path, bytes)?;
                                        let retarget = !vrm && glbfig::godot_companions(path)?;
                                        Ok(if retarget {
                                            format!("Exported {} with humanoid retargeting set up for the engine", path.display())
                                        } else {
                                            format!("Exported {}", path.display())
                                        })
                                    }
                                },
                            );
                        }
                    }
                }
            }
            "clip_animate" => {
                if let Some(k) = self.sel
                    && let Some(p) = self.sc().props.get(k).cloned()
                {
                    let (cname, keys) = clips::STATE
                        .lock()
                        .ok()
                        .and_then(|g| {
                            g.as_ref()
                                .map(|s| (if s.clip_name.is_empty() { "clip".to_string() } else { s.clip_name.clone() }, s.keys.clone()))
                        })
                        .unwrap_or_default();
                    match hand_to_animate(&p, &cname, &keys) {
                        Ok(file) => crate::modules::mailbox::post("workspace", "animate", file.display().to_string()),
                        Err(why) => notify(Level::Warn, format!("{why:#}")),
                    }
                }
            }
            "pose_glb" | "pose_vrm" | "pose_fbx" => {
                if let Some(p) = self.sel.and_then(|k| self.sc().props.get(k).cloned()) {
                    if p.figure == 9 || body_of(&p).is_none() {
                        notify(Level::Warn, "Pick Woman, Man or a stylised figure first");
                    } else {
                        let vrm = what == "pose_vrm";
                        let fbx = what == "pose_fbx";
                        let nm = format!(
                            "pose.{}",
                            if vrm {
                                "vrm"
                            } else if fbx {
                                "fbx"
                            } else {
                                "glb"
                            }
                        );
                        crate::ui::files::save(
                            move || {
                                let d = crate::ui::files::Dialog::new()
                                    .for_module(Some("pose"))
                                    .set_title("Export this pose")
                                    .set_file_name(nm);
                                if vrm {
                                    d.add_filter("VRM", &["vrm"])
                                } else if fbx {
                                    d.add_filter("FBX", &["fbx"])
                                } else {
                                    d.add_filter("glTF", &["glb"])
                                }
                            },
                            move |path| {
                                let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                                let mut bytes = glbfig::build_pose(&p, vrm, &name)?;
                                if fbx {
                                    bytes = crate::export::fbx::from_glb(&bytes)?.into_bytes();
                                }
                                crate::util::files::save_file(path, bytes)
                                    .map(|_| format!("Exported {}", path.display()))
                                    .map_err(anyhow::Error::from)
                            },
                        );
                    }
                }
            }
            "clip_glb" | "clip_vrm" | "clip_fbx" => {
                if let Some(k) = self.sel {
                    if let Some(p) = self.sc().props.get(k).cloned() {
                        if p.figure == 9 || body_of(&p).is_none() {
                            notify(Level::Warn, "Pick Woman, Man or a stylised figure first");
                        } else {
                            let vrm = what == "clip_vrm";
                            let fbx = what == "clip_fbx";
                            let (cname, keys) = clips::STATE
                                .lock()
                                .ok()
                                .and_then(|g| {
                                    g.as_ref().map(|s| {
                                        (if s.clip_name.is_empty() { "clip".to_string() } else { s.clip_name.clone() }, s.keys.clone())
                                    })
                                })
                                .unwrap_or_default();
                            let nm = format!(
                                "{cname}.{}",
                                if vrm {
                                    "vrm"
                                } else if fbx {
                                    "fbx"
                                } else {
                                    "glb"
                                }
                            );
                            crate::ui::files::save(
                                move || {
                                    let d = crate::ui::files::Dialog::new()
                                        .for_module(Some("pose"))
                                        .set_title("Export the animation")
                                        .set_file_name(nm);
                                    if vrm {
                                        d.add_filter("VRM", &["vrm"])
                                    } else if fbx {
                                        d.add_filter("FBX", &["fbx"])
                                    } else {
                                        d.add_filter("glTF", &["glb"])
                                    }
                                },
                                move |path| {
                                    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                                    let mut bytes = glbfig::build_clip(&p, vrm, &name, &cname, &keys)?;
                                    if fbx {
                                        bytes = crate::export::fbx::from_glb(&bytes)?.into_bytes();
                                    }
                                    crate::util::files::save_file(path, bytes)
                                        .map(|_| format!("Exported {}", path.display()))
                                        .map_err(anyhow::Error::from)
                                },
                            );
                        }
                    }
                }
            }
            "skin_image" => crate::ui::files::pick("pose_skin", || {
                crate::ui::files::Dialog::new()
                    .for_module(Some("pose"))
                    .set_title("A picture for the skin")
                    .add_filter("Pictures", &["png", "jpg", "jpeg", "webp"])
            }),
            "skin_template" => {
                if let Some(p) = self.sel.and_then(|k| self.sc().props.get(k).cloned())
                    && let Some(h) = body_of(&p)
                {
                    let drawn = look::skin::template(&h.v, &h.t, h.h, 1024);
                    let mut bytes = std::io::Cursor::new(vec![]);
                    if drawn.write_to(&mut bytes, image::ImageFormat::Png).is_ok() {
                        crate::ui::files::save_bytes(
                            || {
                                crate::ui::files::Dialog::new()
                                    .for_module(Some("pose"))
                                    .add_filter("PNG", &["png"])
                                    .set_file_name("skin_template.png")
                            },
                            bytes.into_inner(),
                        );
                    }
                }
            }
            "clip_from_model" => crate::ui::files::pick("pose_retarget", || {
                crate::ui::files::Dialog::new()
                    .for_module(Some("pose"))
                    .set_title("An animated model to take clips from")
                    .add_filter("Animated models", &["glb", "vrm", "fbx", "dae"])
            }),
            "char_load" => crate::ui::files::pick("pose_char", || {
                crate::ui::files::Dialog::new()
                    .for_module(Some("pose"))
                    .set_title("A saved character")
                    .add_filter("Kiln character", &["kchar"])
            }),
            "mirror" => {
                if let Some(k) = self.sel {
                    if let Some(p) = self.sc_mut().props.get_mut(k) {
                        if is_mann(p) {
                            mirror(p);
                        }
                    }
                }
            }
            "floor" => {
                if let Some(k) = self.sel {
                    if let Some(p) = self.sc_mut().props.get_mut(k) {
                        let lo = lowest(p);
                        p.pos[1] -= if is_mann(p) { lo } else { p.pos[1] };
                    }
                }
            }
            "frame" => {
                let f = self.focus();
                let tall = self.sel.and_then(|i| self.sc().props.get(i)).map_or(1.8, |p| {
                    if is_mann(p) { if self.joint.is_some_and(|j| j > 0) { 0.8 } else { p.height } } else { p.size[1].max(p.size[0]) }
                });
                let s = self.sc_mut();
                let c = cam_of(&s.view);
                let at = f;
                s.view.pos = (at - c.fwd * (tall * 1.9 + 0.4)).into();
            }
            "home" => {
                let set = self.sc().set;
                self.sc_mut().view = Scene::new(set).view;
            }
            "undo" => {
                let views: Vec<View> = self.doc.scenes.iter().map(|s| s.view.clone()).collect();
                if self.hist.step(&mut self.doc, false) {
                    for (s, v) in self.doc.scenes.iter_mut().zip(views) {
                        s.view = v;
                    }
                    self.hist.sync(&self.doc);
                    self.fix_sel();
                }
            }
            "redo" => {
                let views: Vec<View> = self.doc.scenes.iter().map(|s| s.view.clone()).collect();
                if self.hist.step(&mut self.doc, true) {
                    for (s, v) in self.doc.scenes.iter_mut().zip(views) {
                        s.view = v;
                    }
                    self.hist.sync(&self.doc);
                    self.fix_sel();
                }
            }
            "dupscene" => {
                let mut s = self.sc().clone();
                s.name = format!("{} copy", s.name);
                self.doc.scenes.insert(self.cur() + 1, s);
                self.doc.cur = self.cur() + 1;
                self.sel = None;
            }
            "delscene" => {
                if self.doc.scenes.len() > 1 {
                    let c = self.cur();
                    self.doc.scenes.remove(c);
                    self.doc.cur = c.min(self.doc.scenes.len() - 1);
                    self.sel = None;
                    self.joint = None;
                }
            }
            s if s.starts_with("new") => {
                let set = s[3..].parse::<u8>().unwrap_or(0);
                let mut sc = Scene::new(set);
                let n = self.doc.scenes.iter().filter(|x| x.name.starts_with(SETS[set as usize % 4])).count();
                if n > 0 {
                    sc.name = format!("{} {}", sc.name, n + 1);
                }
                self.doc.scenes.push(sc);
                self.doc.cur = self.doc.scenes.len() - 1;
                self.sel = None;
                self.joint = None;
            }
            _ => {}
        }
    }

    pub(super) fn fix_sel(&mut self) {
        let n = self.sc().props.len();
        self.sel = self.sel.filter(|k| *k < n);
        if self.sel.is_none() {
            self.joint = None;
        }
    }
}

pub(super) fn picture(sc: &Scene, meshes: &[Arc<Mesh>], w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
    let (px, _) = render(sc, meshes, w as usize * 2, h as usize * 2, None, 0);
    let big = image::RgbaImage::from_raw(w * 2, h * 2, px).context("render failed")?;
    let small = image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle);
    crate::imgfmt::png(w, h, small.as_raw(), image::ExtendedColorType::Rgba8).map_err(anyhow::Error::from)
}

pub(super) fn hand_to_animate(p: &Prop, clip: &str, keys: &clips::Keys) -> anyhow::Result<std::path::PathBuf> {
    if p.figure == 9 || body_of(p).is_none() {
        return Err(anyhow::anyhow!("Pick Woman, Man or a stylised figure first"));
    }
    let safe: String = clip.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let bytes = glbfig::build_clip(p, false, &safe, clip, keys)?;
    let folder = std::env::temp_dir().join(format!("kiln_to_animate_{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let file = folder.join(format!("{safe}.glb"));
    crate::util::files::save_file(&file, bytes)?;
    Ok(file)
}
