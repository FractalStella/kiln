use super::*;

impl Pose {
    pub(super) fn library(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        theme::section(ui, "In this scene");
        let mut pick = None;
        let n = self.sc().props.len();
        if n == 0 {
            ui.label(egui::RichText::new("Nothing yet: add a figure below").small().color(theme::TEXT_MUTED));
        }
        for i in 0..n {
            let p = &self.sc().props[i];
            let name = self.label(p);
            let mann = is_mann(p);
            let on = self.sel == Some(i);
            let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 24.0), egui::Sense::click(), "Pose row");
            let pt = ui.painter();
            if on {
                pt.rect_filled(r, 5.0, crate::theme::a(crate::theme::ACCENT, 40));
                pt.rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 1.0, theme::ACCENT);
            } else if resp.hovered() {
                pt.rect_filled(r, 5.0, theme::DOCK);
            }
            theme::glyph(
                pt,
                if mann { "pose" } else { "cube" },
                pos2(r.left() + 14.0, r.center().y),
                if on { theme::ACCENT } else { theme::TEXT_SECONDARY },
            );
            pt.text(
                pos2(r.left() + 28.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                &name,
                egui::FontId::proportional(crate::theme::text::BODY),
                if on { crate::theme::TEXT } else { theme::TEXT_SECONDARY },
            );
            if resp.clicked() {
                pick = Some(i);
            }
        }
        if let Some(i) = pick {
            self.sel = Some(i);
            self.joint = if self.sc().props.get(i).is_some_and(is_mann) { Some(0) } else { None };
        }
        let row = |ui: &mut egui::Ui, name: &str, c: [u8; 3], hot: bool| -> egui::Response {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), egui::Sense::click_and_drag());
            if hot || resp.hovered() {
                ui.painter().rect_filled(r, 5.0, theme::DOCK);
            }
            ui.painter().rect_filled(
                Rect::from_center_size(pos2(r.left() + 12.0, r.center().y), vec2(12.0, 12.0)),
                3.0,
                Color32::from_rgb(c[0], c[1], c[2]),
            );
            let font = egui::FontId::proportional(crate::theme::text::BODY);
            let shown = theme::elide(ui.painter(), name, &font, r.width() - 30.0, false);
            ui.painter().text(pos2(r.left() + 26.0, r.center().y), egui::Align2::LEFT_CENTER, shown, font, theme::TEXT);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            resp.on_hover_text(name).on_hover_cursor(egui::CursorIcon::Grab)
        };
        theme::section(ui, "Add a figure");
        ui.label(egui::RichText::new("Click to add, or drag into the view").small().color(theme::TEXT_MUTED));
        for (f, name) in FIGS.iter().enumerate() {
            let c = if f == 0 { [214, 184, 146] } else { SKIN };
            let resp = row(ui, name, c, self.carry == Some(Carry::Figure(f as u8)));
            if resp.drag_started() {
                self.carry = Some(Carry::Figure(f as u8));
            }
            if resp.clicked() {
                let at = self.spot();
                self.add(Carry::Figure(f as u8), at);
            }
        }
        for k in 0..self.figures.len() {
            let name = self.figures[k].1.name.clone();
            let resp = row(ui, &name, [255, 255, 255], self.carry == Some(Carry::Custom(k))).on_hover_text("An imported figure");
            if resp.drag_started() {
                self.carry = Some(Carry::Custom(k));
            }
            if resp.clicked() {
                let at = self.spot();
                self.add(Carry::Custom(k), at);
            }
        }
        if self.pending.is_some() { ui.horizontal(|ui| { ui.spinner(); ui.label(egui::RichText::new("Reading the figure…").small().color(theme::TEXT_MUTED)); }); }
        else if crate::theme::btn(ui, "Import figure…").on_hover_text("Your own character to pose: .glb, .gltf, .obj, or .fbx / .blend (.blend is read through Blender). It should stand in a T- or A-pose").clicked() {
            crate::ui::files::pick("pose_fig", || crate::ui::files::Dialog::new().for_module(Some("pose")).set_title("A character to pose (standing in a T- or A-pose)").add_filter("Characters", &["glb", "gltf", "vrm", "obj", "fbx", "blend"])); }
        if !crate::platform::blender::ready() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(".blend figures need Blender. .glb, .gltf and .obj work without it.")
                        .small()
                        .color(theme::TEXT_MUTED),
                )
                .wrap(),
            );
            if crate::theme::btn(ui, "Set up Blender…").clicked() {
                crate::platform::blender::ui::ask("Opening a .blend figure");
            }
        }
        theme::section(ui, "Add a prop");
        for (k, name) in PROPS.iter().enumerate().skip(1) {
            let c = [205, 205, 205];
            let resp = row(ui, name, c, self.carry == Some(Carry::Prop(k as u8)));
            if resp.drag_started() {
                self.carry = Some(Carry::Prop(k as u8));
            }
            if resp.clicked() {
                let at = self.spot();
                self.add(Carry::Prop(k as u8), at);
            }
        }
        theme::section(ui, "Your meshes");
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "Import…").on_hover_text("A .glb, .gltf or .obj file").clicked() {
                crate::ui::files::pick("pose_mesh", || {
                    crate::ui::files::Dialog::new()
                        .for_module(Some("pose"))
                        .set_title("A mesh for the scene")
                        .add_filter("Meshes", &["glb", "gltf", "obj"])
                });
            }
            if crate::theme::kit::selectable_label(ui, self.from_model, "From Model")
                .on_hover_text("Bring in what's in the Model tab")
                .clicked()
            {
                self.from_model = !self.from_model;
            }
        });
        if self.from_model {
            if let Ok(sc) = crate::gfx::scene3d::scene_handle().read() {
                let roots: Vec<(u32, String)> = sc
                    .objects
                    .iter()
                    .filter(|o| o.parent.is_none() && (o.is_mesh() || sc.objects.iter().any(|c| c.parent == Some(o.id))))
                    .map(|o| (o.id, o.name.clone()))
                    .collect();
                if roots.is_empty() {
                    ui.label(egui::RichText::new("The Model tab is empty").small().color(theme::TEXT_MUTED));
                } else {
                    let mut pick = None;
                    if crate::theme::small(ui, "Everything as one").clicked() {
                        pick = Some(None);
                    }
                    for (id, n) in &roots {
                        if crate::theme::small(ui, n).clicked() {
                            pick = Some(Some((*id, n.clone())));
                        }
                    }
                    if let Some(pk) = pick {
                        let m = match &pk {
                            None => rooms::mesh_from_scene(&sc, cx.shared, None, "Model scene"),
                            Some((id, n)) => rooms::mesh_from_scene(&sc, cx.shared, Some(&[*id]), n),
                        };
                        drop(sc);
                        self.add_mesh(m);
                        self.from_model = false;
                    }
                }
            }
        }
        for i in 0..self.meshes.len() {
            let c = self.meshes[i].cols.first().copied().unwrap_or([200; 3]);
            let name = self.meshes[i].name.clone();
            let resp = row(ui, &name, c, self.carry == Some(Carry::Mesh(i)));
            if resp.drag_started() {
                self.carry = Some(Carry::Mesh(i));
            }
            if resp.clicked() {
                let at = self.spot();
                self.add(Carry::Mesh(i), at);
            }
        }
    }

    pub(super) fn props_panel(&mut self, ui: &mut egui::Ui) {
        fn row(ui: &mut egui::Ui, l: &str, f: impl FnOnce(&mut egui::Ui)) {
            ui.horizontal(|ui| {
                ui.add_sized([62.0, 20.0], egui::Label::new(egui::RichText::new(l).color(theme::TEXT_SECONDARY)));
                f(ui);
            });
        }
        let dv = |ui: &mut egui::Ui, v: &mut f32, sp: f64, suf: &str| {
            ui.add(theme::drag_value(v).speed(sp).suffix(suf.to_string()).max_decimals(2));
        };
        match self.sel.filter(|k| *k < self.sc().props.len()) {
            Some(k) => {
                let lb = self.last_body.clone();
                let name = self.label(&self.sc().props[k]);
                let joint = self.joint;
                let mut todo = vec![];
                let mut pick_joint = None;
                let mut preset_i = None;
                let mut insp = self.insp;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(&name).size(crate::theme::text::HEADING).strong().color(theme::TEXT))
                            .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if theme::tool_button(ui, "delete", false, "Delete", "Del", "Take it out of the scene").clicked() {
                            todo.push("delete");
                        }
                        if theme::tool_button(ui, "duplicate", false, "Duplicate", "Shift+D", "Another one next to it").clicked() {
                            todo.push("dup");
                        }
                    });
                });
                let p = &mut self.sc_mut().props[k];
                let mann = is_mann(p);
                if mann {
                    if let Some(t) = theme::tab_bar(ui, &["Pose", "Body", "Look", "Place"], insp as usize) {
                        insp = t as u8;
                    }
                    ui.add_space(2.0);
                } else {
                    insp = 3;
                }
                if mann && insp == 0 {
                    theme::section(ui, "Presets");
                    let gap = ui.spacing().item_spacing.x;
                    let bw = ((ui.available_width() - gap * 2.0) / 3.0).floor();
                    ui.horizontal_wrapped(|ui| {
                        for (i, n) in PRESETS.iter().enumerate() {
                            if ui
                                .add_sized(
                                    [bw, 24.0],
                                    crate::theme::kit::Button::new(egui::RichText::new(*n).size(crate::theme::text::BODY)),
                                )
                                .clicked()
                            {
                                preset_i = Some(i);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Mirror").on_hover_text("Swap left and right (M)").clicked() {
                            todo.push("mirror");
                        }
                        if crate::theme::btn(ui, "Reset").on_hover_text("Back to standing").clicked() {
                            preset_i = Some(0);
                        }
                    });
                    theme::section(ui, "Pose library");
                    {
                        let mut st = clips::STATE.lock().ok().and_then(|mut g| g.take()).unwrap_or_default();
                        if !st.loaded {
                            let (a, b) = clips::load_all();
                            st.poses = a;
                            st.clips = b;
                            st.loaded = true;
                            st.from = clips::library_folder();
                        }
                        ui.horizontal(|ui| {
                            ui.add(
                                crate::theme::kit::TextEdit::singleline(&mut st.name)
                                    .hint_text("name this pose")
                                    .desired_width(ui.available_width() - 60.0),
                            );
                            if crate::theme::btn(ui, "Save").on_hover_text("Keep this pose for any figure").clicked()
                                && !st.name.trim().is_empty()
                            {
                                let mut v = p.pose.clone();
                                v.resize(17, [0.0; 3]);
                                st.poses.insert(st.name.trim().to_string(), v);
                                st.msg = match clips::save_all(&st.poses, &st.clips) {
                                    Ok(_) => format!("Saved pose {}", st.name.trim()),
                                    Err(e) => format!("{e:#}"),
                                };
                            }
                        });
                        ui.horizontal(|ui| {
                            if crate::theme::small(ui, "Copy pose").on_hover_text("Take this figure's pose to paste on another").clicked() {
                                let mut v = p.pose.clone();
                                v.resize(17, [0.0; 3]);
                                st.copied = Some(v);
                            }
                            if ui
                                .add_enabled(st.copied.is_some(), crate::theme::kit::Button::new("Paste pose").small())
                                .on_disabled_hover_text("Copy a pose first")
                                .clicked()
                            {
                                if let Some(v) = &st.copied {
                                    p.pose = v.clone();
                                }
                            }
                        });
                        let names: Vec<String> = st.poses.keys().cloned().collect();
                        let mut del: Option<String> = None;
                        ui.horizontal_wrapped(|ui| {
                            for n in &names {
                                if crate::theme::small(ui, n).on_hover_text("Apply this pose").clicked() {
                                    if let Some(v) = st.poses.get(n) {
                                        p.pose = v.clone();
                                    }
                                }
                                if crate::theme::small(ui, "×").on_hover_text("Delete").clicked() {
                                    del = Some(n.clone());
                                }
                            }
                        });
                        if let Some(n) = del {
                            st.poses.remove(&n);
                            let _ = clips::save_all(&st.poses, &st.clips);
                        }
                        theme::section(ui, "Animation");
                        if crate::theme::btn_any(ui, "Take clips from a model…")
                            .on_hover_text("Moves another character's animations (.glb, .vrm) onto this figure")
                            .clicked()
                        {
                            todo.push("clip_from_model");
                        }
                        let length = st.keys.last().map_or(0.0, |k| k.0);
                        if st.keys.len() > 1 {
                            ui.horizontal(|ui| {
                                if crate::theme::btn_any(ui, if st.playing { "Stop" } else { "Play clip" }).clicked() {
                                    st.playing = !st.playing;
                                    if st.playing {
                                        st.t = 0.0;
                                    }
                                }
                                let scrub = ui.add(theme::slider(&mut st.t, 0.0..=length).text("Time"));
                                if scrub.changed() {
                                    st.playing = false;
                                    if let Some(shown) = clips::pose_at(&st.keys, st.t) {
                                        p.pose = shown;
                                    }
                                }
                            });
                        }
                        if st.playing {
                            st.t += ui.input(|i| i.stable_dt).min(0.1);
                            if st.t > length {
                                st.t = 0.0;
                            }
                            if let Some(shown) = clips::pose_at(&st.keys, st.t) {
                                p.pose = shown;
                            }
                            if let Some(h) = figures::body_of(p)
                                && let Some(before) = clips::pose_at(&st.keys, (st.t - 0.09).max(0.0))
                            {
                                p.sway = look::detail::lag(p, h, &before);
                            }
                            ui.ctx().request_repaint();
                        } else {
                            p.sway = [0.0; 3];
                        }
                        ui.horizontal(|ui| {
                            ui.add(theme::drag_value(&mut st.t).range(0.0..=600.0).speed(0.05).suffix(" s"));
                            if crate::theme::btn(ui, "Key this pose").on_hover_text("Add a keyframe at this time").clicked() {
                                let mut v = p.pose.clone();
                                v.resize(17, [0.0; 3]);
                                st.keys.retain(|k| (k.0 - st.t).abs() > 1e-4);
                                st.keys.push((st.t, v));
                                st.keys = clips::clean(&st.keys);
                                st.t += 0.5;
                            }
                        });
                        let mut kdel: Option<usize> = None;
                        for (i, (t, pose)) in st.keys.clone().iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("{t:.2} s")).monospace().size(crate::theme::text::BODY));
                                if crate::theme::small(ui, "Go").on_hover_text("Show this key").clicked() {
                                    p.pose = pose.clone();
                                }
                                if crate::theme::small(ui, "×").clicked() {
                                    kdel = Some(i);
                                }
                            });
                        }
                        if let Some(i) = kdel {
                            st.keys.remove(i);
                        }
                        ui.horizontal(|ui| {
                            ui.add(
                                crate::theme::kit::TextEdit::singleline(&mut st.clip_name)
                                    .hint_text("clip name")
                                    .desired_width(ui.available_width() - 100.0),
                            );
                            if crate::theme::btn(ui, "Save clip").clicked() && !st.clip_name.trim().is_empty() && !st.keys.is_empty() {
                                st.clips.insert(st.clip_name.trim().to_string(), st.keys.clone());
                                st.msg = match clips::save_all(&st.poses, &st.clips) {
                                    Ok(_) => format!("Saved clip {}", st.clip_name.trim()),
                                    Err(e) => format!("{e:#}"),
                                };
                            }
                        });
                        let cn: Vec<String> = st.clips.keys().cloned().collect();
                        ui.horizontal_wrapped(|ui| {
                            for n in &cn {
                                if crate::theme::small(ui, n).on_hover_text("Load this clip").clicked() {
                                    if let Some(k) = st.clips.get(n) {
                                        st.keys = k.clone();
                                        st.clip_name = n.clone();
                                    }
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(!st.keys.is_empty(), crate::theme::kit::Button::new("Export animation (.glb)"))
                                .on_disabled_hover_text("Add keyframes first")
                                .clicked()
                            {
                                todo.push("clip_glb");
                            }
                            if ui
                                .add_enabled(!st.keys.is_empty(), crate::theme::kit::Button::new("(.vrm)"))
                                .on_disabled_hover_text("Add keyframes first")
                                .clicked()
                            {
                                todo.push("clip_vrm");
                            }
                            if ui
                                .add_enabled(!st.keys.is_empty(), crate::theme::kit::Button::new("(.fbx)"))
                                .on_disabled_hover_text("Add keyframes first")
                                .clicked()
                            {
                                todo.push("clip_fbx");
                            }
                        });
                        ui.horizontal(|ui| {
                            if crate::theme::btn_any(ui, "Export this pose (.glb)")
                                .on_hover_text("The figure with its current pose as a one-frame animation")
                                .clicked()
                            {
                                todo.push("pose_glb");
                            }
                            if crate::theme::btn(ui, "(.vrm)").clicked() {
                                todo.push("pose_vrm");
                            }
                            if crate::theme::btn(ui, "(.fbx)").clicked() {
                                todo.push("pose_fbx");
                            }
                        });
                        egui::CollapsingHeader::new("Export settings").id_salt("pose_export_settings").show(ui, |ui| {
                            let mut o = glbfig::options();
                            let before = o.clone();
                            crate::forge_ui::toggle(
                                ui,
                                &mut o.bake,
                                "Bake every frame",
                                "Samples the animation at a fixed frame rate instead of only the keys",
                            );
                            if o.bake {
                                ui.horizontal(|ui| {
                                    ui.label("Frames per second");
                                    ui.add(crate::theme::kit::DragValue::new(&mut o.fps).range(5..=120));
                                });
                                crate::forge_ui::toggle(ui, &mut o.smooth, "Ease in and out between keys", "");
                            }
                            crate::forge_ui::toggle(
                                ui,
                                &mut o.collision,
                                "Collision capsule",
                                "Adds a capsule the engine turns into a collision shape",
                            );
                            ui.separator();
                            ui.label(egui::RichText::new("VRM details").small().color(theme::TEXT_MUTED));
                            ui.horizontal(|ui| {
                                ui.label("Author");
                                ui.add(crate::theme::kit::TextEdit::singleline(&mut o.author).desired_width(140.0));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Licence link");
                                ui.add(
                                    crate::theme::kit::TextEdit::singleline(&mut o.licence_url)
                                        .hint_text("https://vrm.dev/licenses/1.0/")
                                        .desired_width(160.0),
                                );
                            });
                            for (label, value, choices) in [
                                ("Who may use it", &mut o.avatar, &["onlyAuthor", "onlySeparatelyLicensedPerson", "everyone"][..]),
                                ("Commercial use", &mut o.commercial, &["personalNonProfit", "personalProfit", "corporation"][..]),
                                (
                                    "Changes",
                                    &mut o.modification,
                                    &["prohibited", "allowModification", "allowModificationRedistribution"][..],
                                ),
                            ] {
                                ui.horizontal(|ui| {
                                    ui.label(label);
                                    crate::theme::kit::ComboBox::from_id_salt(("vrm_meta", label)).selected_text(value.as_str()).show_ui(
                                        ui,
                                        |ui| {
                                            for c in choices {
                                                if crate::theme::kit::selectable_label(ui, value == c, *c).clicked() {
                                                    *value = c.to_string();
                                                }
                                            }
                                        },
                                    );
                                });
                            }
                            crate::forge_ui::toggle(ui, &mut o.credit, "Credit required", "");
                            crate::forge_ui::toggle(ui, &mut o.redistribute, "Others may share the file", "");
                            if o != before {
                                glbfig::set_options(&o);
                            }
                        });
                        if ui
                            .add_enabled(!st.keys.is_empty(), crate::theme::kit::Button::new("Send to Animate"))
                            .on_hover_text("Opens this figure with the clip in Model, ready to animate")
                            .on_disabled_hover_text("Add keyframes first")
                            .clicked()
                        {
                            todo.push("clip_animate");
                        }
                        if !st.msg.is_empty() {
                            ui.label(egui::RichText::new(&st.msg).small().color(theme::TEXT_MUTED));
                        }
                        if let Ok(mut g) = clips::STATE.lock() {
                            *g = Some(st);
                        }
                    }
                    theme::section(ui, "Joint");
                    row(ui, "Joint", |ui| {
                        crate::theme::kit::ComboBox::from_id_salt("pose_joint")
                            .width(ui.available_width() - 8.0)
                            .selected_text(joint.map_or("Click a body part", |j| JN[j]))
                            .show_ui(ui, |ui| {
                                for (j, n) in JN.iter().enumerate() {
                                    if crate::theme::kit::selectable_label(ui, joint == Some(j), *n).clicked() {
                                        pick_joint = Some(j);
                                    }
                                }
                            });
                    });
                    if let Some(j) = joint {
                        p.pose.resize(17, [0.0; 3]);
                        for (a, l, tip) in
                            [(0, "Bend", "Forward and back"), (1, "Twist", "Round its own length"), (2, "Side", "Left and right")]
                        {
                            row(ui, l, |ui| {
                                ui.add(theme::slider(&mut p.pose[j][a], -180.0..=180.0).suffix("°")).on_hover_text(tip);
                            });
                        }
                        if crate::theme::small(ui, "Straighten this joint").clicked() {
                            p.pose[j] = [0.0; 3];
                        }
                        if ENDS.contains(&j)
                            && crate::theme::small(ui, "Pin here")
                                .on_hover_text("This hand or foot stays on this spot while you move the rest of the body")
                                .clicked()
                        {
                            pin(p, j);
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Click a body part (or a dot) in the view to pick a joint")
                                .small()
                                .color(theme::TEXT_MUTED),
                        );
                    }
                    let mut unpin = None;
                    for (k, (j, at)) in p.pins.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(JN[*j as usize % 17]).color(theme::TEXT_SECONDARY));
                            for (axis, name) in ["x ", "y ", "z "].into_iter().enumerate() {
                                ui.add(theme::drag_value(&mut at[axis]).speed(0.01).prefix(name));
                            }
                            if crate::theme::small(ui, "×").on_hover_text("Let go").clicked() {
                                unpin = Some(k);
                            }
                        });
                    }
                    if let Some(k) = unpin {
                        p.pins.remove(k);
                    }
                    ui.add_space(4.0);
                }
                if mann && insp == 1 {
                    let mut refig = None;
                    theme::section(ui, "Figure");
                    row(ui, "Figure", |ui| {
                        crate::theme::kit::ComboBox::from_id_salt("pose_fig")
                            .width(140.0)
                            .selected_text(FIGS[p.figure as usize % FIGS.len()])
                            .show_ui(ui, |ui| {
                                for (i, n) in FIGS.iter().enumerate() {
                                    if crate::theme::kit::selectable_label(ui, p.figure as usize == i, *n).clicked() {
                                        refig = Some(i as u8);
                                    }
                                }
                            });
                    });
                    if let Some(f) = refig {
                        let lo = lowest(p);
                        let keep = (p.pose.clone(), p.body.clone(), p.build);
                        p.figure = f;
                        p.height = natural(p);
                        p.color = if f == 0 { [214, 184, 146] } else { SKIN };
                        (p.pose, p.body, p.build) = keep;
                        let lo2 = lowest(p);
                        p.pos[1] += lo - lo2;
                    }
                    if p.figure == 9 {
                        figures::marker_ui(ui, p.custom);
                    }
                    row(ui, "Height", |ui| {
                        ui.add(theme::drag_value(&mut p.height).range(0.5..=2.5).speed(0.01).suffix(" m"));
                    });
                    row(ui, "Build", |ui| {
                        ui.add(theme::slider(&mut p.build, 0.7..=1.4).show_value(false)).on_hover_text("Slim to broad");
                    });
                    theme::section(ui, "Body type");
                    let mut bp = None;
                    ui.horizontal_wrapped(|ui| {
                        for (i, n) in BODIES.iter().enumerate() {
                            if crate::theme::small(ui, *n).clicked() {
                                bp = Some(i);
                            }
                        }
                    });
                    if let Some(i) = bp {
                        p.body = body_preset(i);
                    }
                    theme::section(ui, "Proportions");
                    let b = &mut p.body;
                    for (l, v, r) in [
                        ("Head", &mut b.head, 0.6..=1.6),
                        ("Neck", &mut b.neck, 0.5..=2.0),
                        ("Shoulders", &mut b.shoulders, 0.6..=1.6),
                        ("Chest", &mut b.chest, 0.6..=1.8),
                        ("Bust", &mut b.bust, 0.0..=3.0),
                        ("Waist", &mut b.waist, 0.5..=1.8),
                        ("Belly", &mut b.belly, 0.6..=2.2),
                        ("Hips", &mut b.hips, 0.6..=1.8),
                        ("Buttocks", &mut b.glutes, 0.0..=3.0),
                        ("Groin", &mut b.groin, 0.0..=3.0),
                        ("Arm length", &mut b.arms, 0.7..=1.4),
                        ("Upper arms", &mut b.upper_arms, 0.6..=2.0),
                        ("Hands", &mut b.hands, 0.6..=1.6),
                        ("Leg length", &mut b.legs, 0.7..=1.4),
                        ("Thighs", &mut b.thighs, 0.6..=2.0),
                        ("Calves", &mut b.calves, 0.6..=2.0),
                        ("Feet", &mut b.feet, 0.6..=1.6),
                    ] {
                        ui.horizontal(|ui| {
                            ui.add_sized([74.0, 18.0], egui::Label::new(egui::RichText::new(l).color(theme::TEXT_SECONDARY)));
                            ui.add(theme::slider(v, r).max_decimals(2));
                        });
                    }
                    if crate::theme::small(ui, "Average body").clicked() {
                        *b = Body::default();
                    }
                }
                if mann && insp == 2 && p.figure > 0 {
                    if let Some(h) = figures::body_of(p)
                        && !h.shapes.is_empty()
                    {
                        theme::section(ui, "Expressions from the model");
                        for (name, _) in &h.shapes {
                            let at = p.morphs.iter().position(|m| m.0 == *name);
                            let mut weight = at.map_or(0.0, |k| p.morphs[k].1);
                            if ui.add(theme::slider(&mut weight, 0.0..=1.0).text(name)).changed() {
                                match at {
                                    Some(k) => p.morphs[k].1 = weight,
                                    None => p.morphs.push((name.clone(), weight)),
                                }
                            }
                        }
                    }
                    look::ui(ui, p, &mut todo);
                } else if mann && insp == 2 {
                    ui.label(egui::RichText::new("The mannequin has no clothes or hair.").small().color(theme::TEXT_MUTED));
                }
                if insp == 3 {
                    theme::section(ui, "Place");
                    row(ui, "Position", |ui| {
                        for a in 0..3 {
                            dv(ui, &mut p.pos[a], 0.01, "");
                        }
                    });
                    row(ui, "Turn", |ui| {
                        dv(ui, &mut p.rot[0], 1.0, "°");
                        ui.label(egui::RichText::new("tilt").small().color(theme::TEXT_MUTED));
                        dv(ui, &mut p.rot[1], 1.0, "°");
                        dv(ui, &mut p.rot[2], 1.0, "°");
                    });
                    if crate::theme::btn(ui, "To floor").on_hover_text("Stand it on the floor").clicked() {
                        todo.push("floor");
                    }
                    if !mann {
                        theme::section(ui, "Size");
                        row(ui, "Size", |ui| {
                            for a in 0..3 {
                                ui.add(theme::drag_value(&mut p.size[a]).range(0.05..=20.0).speed(0.01));
                            }
                        });
                    }
                    theme::section(ui, "Colour");
                    row(ui, "Colour", |ui| {
                        crate::theme::kit::color_edit_button_srgb(ui, &mut p.color).on_hover_text(if p.mesh.is_some() {
                            "White keeps the mesh's own colours"
                        } else {
                            ""
                        });
                    });
                }
                if let Some(i) = preset_i {
                    apply_preset(p, i);
                }
                if mann && (p.body != lb.0 || p.height != lb.1) && lb.2 == Some(k) {
                    let lo = lowest(p);
                    if lo.abs() < 0.3 {
                        p.pos[1] -= lo;
                    }
                }
                let p = &self.doc.scenes[self.cur()].props[k];
                self.last_body = (p.body.clone(), p.height, Some(k));
                if let Some(j) = pick_joint {
                    self.joint = Some(j);
                }
                self.todo.extend(todo);
                if mann {
                    self.insp = insp;
                }
                ui.add_space(12.0);
                if theme::quiet_button(ui, "‹  Scene settings", "Set, light and lens of this scene (Esc)").clicked() {
                    self.sel = None;
                    self.joint = None;
                }
            }
            None => {
                let s = self.sc_mut();
                ui.label(egui::RichText::new("Scene").size(crate::theme::text::HEADING).strong().color(theme::TEXT));
                ui.label(egui::RichText::new("Click something in the view to pose or move it").small().color(theme::TEXT_MUTED));
                theme::section(ui, "Scene");
                row(ui, "Name", |ui| {
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut s.name)
                            .id(egui::Id::unique("pose_name"))
                            .desired_width(ui.available_width() - 8.0),
                    );
                });
                row(ui, "Set", |ui| {
                    crate::theme::kit::ComboBox::from_id_salt("pose_set").width(130.0).selected_text(SETS[s.set as usize % 4]).show_ui(
                        ui,
                        |ui| {
                            for (i, n) in SETS.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut s.set, i as u8, *n);
                            }
                        },
                    );
                });
                row(ui, "Floor", |ui| {
                    crate::theme::kit::color_edit_button_srgb(ui, &mut s.floor);
                    ui.label(egui::RichText::new("walls").color(theme::TEXT_SECONDARY));
                    crate::theme::kit::color_edit_button_srgb(ui, &mut s.walls);
                });
                ui.horizontal(|ui| {
                    crate::forge_ui::toggle(ui, &mut s.grid, "Grid", "");
                    crate::forge_ui::toggle(ui, &mut s.shadows, "Shadows", "");
                });
                theme::section(ui, "Light");
                row(ui, "Sun", |ui| {
                    ui.add(theme::slider(&mut s.sun[0], -180.0..=180.0).show_value(false)).on_hover_text("Where the light comes from");
                });
                row(ui, "Height", |ui| {
                    ui.add(theme::slider(&mut s.sun[1], 5.0..=89.0).show_value(false)).on_hover_text("How high the sun is");
                });
                theme::section(ui, "Camera");
                row(ui, "Lens", |ui| {
                    ui.add(theme::slider(&mut s.view.fov, 15.0..=100.0).suffix("°"))
                        .on_hover_text("Narrow (long lens, flat) to wide (strong perspective)");
                });
            }
        }
    }
}
