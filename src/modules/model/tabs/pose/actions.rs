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
                            rooms::save_guides(path, "pose", w, h, &g)?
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
            "char_save" => {
                if let Some(p) = self.figure_to_export() {
                    save_figure("Save the character", "character", ("Kiln character", "kchar"), move |path| {
                        let kept = clips::STATE.lock().ok().and_then(|g| g.clone());
                        let c = clips::with_character(look::library::record(&p), kept.as_ref());
                        crate::util::files::save_file(path, crate::project::canonical::to_vec(&c))?;
                        Ok(format!("Saved {}", path.display()))
                    });
                }
            }
            "char_glb" | "char_vrm" => {
                if let Some(p) = self.figure_to_export() {
                    let vrm = what == "char_vrm";
                    save_figure("Export the character", "character", file_kind(what), move |path| {
                        crate::util::files::save_file(path, glbfig::build(&p, vrm, &stem_of(path))?)?;
                        let retarget = !vrm && glbfig::godot_companions(path)?;
                        Ok(if retarget {
                            format!("Exported {} with humanoid retargeting set up for the engine", path.display())
                        } else {
                            format!("Exported {}", path.display())
                        })
                    });
                }
            }
            "clip_animate" => {
                if let Some(k) = self.sel
                    && let Some(p) = self.sc().props.get(k).cloned()
                {
                    let (cname, keys) = clip_in_hand();
                    match hand_to_animate(&p, &cname, &keys) {
                        Ok(file) => crate::modules::mailbox::post("workspace", "animate", file.display().to_string()),
                        Err(why) => notify(Level::Warn, format!("{why:#}")),
                    }
                }
            }
            "pose_glb" | "pose_vrm" | "pose_fbx" => {
                if let Some(p) = self.figure_to_export() {
                    let kind = file_kind(what);
                    save_figure("Export this pose", "pose", kind, move |path| {
                        save_model(path, kind, glbfig::build_pose(&p, kind == VRM, &stem_of(path))?)
                    });
                }
            }
            "clip_glb" | "clip_vrm" | "clip_fbx" => {
                if let Some(p) = self.figure_to_export() {
                    let kind = file_kind(what);
                    let (cname, keys) = clip_in_hand();
                    save_figure("Export the animation", &cname.clone(), kind, move |path| {
                        save_model(path, kind, glbfig::build_clip(&p, kind == VRM, &stem_of(path), &cname, &keys)?)
                    });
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

    /// The picked figure when it can be written to a file. Says why when it cannot.
    fn figure_to_export(&self) -> Option<Prop> {
        let p = self.sel.and_then(|k| self.sc().props.get(k))?;
        if !exportable(p) {
            notify(Level::Warn, PICK_A_FIGURE);
            return None;
        }
        Some(p.clone())
    }

    pub(super) fn fix_sel(&mut self) {
        let n = self.sc().props.len();
        self.sel = self.sel.filter(|k| *k < n);
        if self.sel.is_none() {
            self.joint = None;
        }
    }
}

const PICK_A_FIGURE: &str = "Pick Woman, Man or a stylised figure first";

fn exportable(p: &Prop) -> bool {
    p.figure != 9 && body_of(p).is_some()
}

/// The name and extension of a file format.
type FileKind = (&'static str, &'static str);
const VRM: FileKind = ("VRM", "vrm");
const FBX: FileKind = ("FBX", "fbx");

/// The format an export command ends with, as in `pose_fbx`.
fn file_kind(what: &str) -> FileKind {
    match what.rsplit('_').next() {
        Some("vrm") => VRM,
        Some("fbx") => FBX,
        _ => ("glTF", "glb"),
    }
}

fn stem_of(path: &std::path::Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// Asks where to save, then `write` makes the file and says what it did.
fn save_figure(
    title: &'static str,
    name: &str,
    kind: FileKind,
    write: impl FnOnce(&std::path::Path) -> anyhow::Result<String> + Send + 'static,
) {
    let file = format!("{name}.{}", kind.1);
    crate::ui::files::save(
        move || crate::ui::files::Dialog::new().for_module(Some("pose")).set_title(title).set_file_name(file).add_filter(kind.0, &[kind.1]),
        write,
    );
}

fn save_model(path: &std::path::Path, kind: FileKind, glb: Vec<u8>) -> anyhow::Result<String> {
    let bytes = if kind == FBX { crate::export::fbx::from_glb(&glb)?.into_bytes() } else { glb };
    crate::util::files::save_file(path, bytes)?;
    Ok(format!("Exported {}", path.display()))
}

/// The animation on Pose's timeline: its name and keys.
fn clip_in_hand() -> (String, clips::Keys) {
    let held = clips::STATE.lock().ok().and_then(|g| g.as_ref().map(|s| (s.clip_name.clone(), s.keys.clone())));
    let (name, keys) = held.unwrap_or_default();
    (if name.is_empty() { "clip".to_string() } else { name }, keys)
}

pub(super) fn picture(sc: &Scene, meshes: &[Arc<Mesh>], w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
    let (px, _) = render(sc, meshes, w as usize * 2, h as usize * 2, None, 0);
    let big = image::RgbaImage::from_raw(w * 2, h * 2, px).context("render failed")?;
    let small = image::imageops::resize(&big, w, h, image::imageops::FilterType::Triangle);
    crate::imgfmt::png(w, h, small.as_raw(), image::ExtendedColorType::Rgba8).map_err(anyhow::Error::from)
}

pub(super) fn hand_to_animate(p: &Prop, clip: &str, keys: &clips::Keys) -> anyhow::Result<std::path::PathBuf> {
    if !exportable(p) {
        return Err(anyhow::anyhow!(PICK_A_FIGURE));
    }
    let safe: String = clip.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let bytes = glbfig::build_clip(p, false, &safe, clip, keys)?;
    let folder = std::env::temp_dir().join(format!("kiln_to_animate_{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let file = folder.join(format!("{safe}.glb"));
    crate::util::files::save_file(&file, bytes)?;
    Ok(file)
}
