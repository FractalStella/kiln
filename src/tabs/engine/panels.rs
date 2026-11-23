use super::*;
use eframe::egui::{pos2, vec2, Rect, Stroke};

fn open_path(p: &Path) { let s = p.to_string_lossy().to_string(); let _ = if cfg!(windows) { std::process::Command::new("explorer").arg(&s).spawn() } else if cfg!(target_os = "macos") { std::process::Command::new("open").arg(&s).spawn() } else { std::process::Command::new("xdg-open").arg(&s).spawn() }; }
fn kind_of(p: &Path) -> &'static str { match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() { "tscn" | "scn" => "scene", "gd" | "gdshader" | "gdshaderinc" | "cfg" | "json" | "md" | "txt" | "csv" | "tres" | "godot" | "ini" | "import" => "text", "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" => "image", _ => "other" } }

fn text_field(ui: &mut egui::Ui, id: egui::Id, cur: &str, multiline: bool) -> Option<String> {
    let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| cur.to_string());
    if !ui.memory(|m| m.has_focus(id)) { buf = cur.to_string(); }
    let r = if multiline { ui.add(egui::TextEdit::multiline(&mut buf).id(id).desired_width(f32::INFINITY).desired_rows(3)) } else { ui.add(egui::TextEdit::singleline(&mut buf).id(id).desired_width(f32::INFINITY)) };
    ui.data_mut(|d| d.insert_temp(id, buf.clone()));
    if r.lost_focus() && buf != cur { Some(buf) } else { None }
}

fn vec_parts(s: &str) -> Option<(String, Vec<f32>)> {
    let (name, rest) = s.split_once('(')?; let inner = rest.strip_suffix(')')?;
    let v: Option<Vec<f32>> = inner.split(',').map(|x| x.trim().parse::<f32>().ok()).collect(); Some((name.trim().to_string(), v?))
}

fn dir_menu(ui: &mut egui::Ui, dir: &Path, acts: &mut Vec<Act>) {
    if ui.button("New scene…").clicked() { acts.push(Act::Dlg(Dlg::NewScene { dir: dir.to_path_buf(), name: "new_scene".into(), root: 0 })); ui.close(); }
    if ui.button("New script…").clicked() { acts.push(Act::Dlg(Dlg::NewScript { dir: dir.to_path_buf(), name: "new_script".into(), attach: None })); ui.close(); }
    if ui.button("New folder…").clicked() { acts.push(Act::Dlg(Dlg::NewFolder { dir: dir.to_path_buf(), name: "folder".into() })); ui.close(); }
    if ui.button("Show in file manager").clicked() { open_path(dir); ui.close(); }
}

enum Out { None, Set(String), Push, Clear, NewRes(String) }

fn prop_edit(ui: &mut egui::Ui, it: &PropItem, salt: &str, resclasses: &HashMap<String, Vec<String>>, want_classes: &mut Option<String>) -> Out {
    let id = egui::Id::new((salt, &it.n));
    let mut out = Out::None;
    match it.t {
        1 => { let mut b = it.s == "true"; if ui.checkbox(&mut b, "").changed() { out = Out::Set(b.to_string()); } }
        2 => {
            let cur: i64 = it.s.trim().parse().unwrap_or(0);
            if it.h == 2 && !it.hs.is_empty() {
                let mut idx = 0i64; let items: Vec<(String, i64)> = it.hs.split(',').map(|e| { let (n, v) = e.split_once(':').map(|(a, b)| (a.to_string(), b.trim().parse().unwrap_or(idx))).unwrap_or((e.to_string(), idx)); idx = v + 1; (n, v) }).collect();
                let txt = items.iter().find(|(_, v)| *v == cur).map(|(n, _)| n.clone()).unwrap_or_else(|| cur.to_string());
                egui::ComboBox::from_id_salt(id).selected_text(txt).width(ui.available_width() - 6.0).show_ui(ui, |ui| { for (n, v) in &items { if ui.selectable_label(*v == cur, n).clicked() { out = Out::Set(v.to_string()); } } });
            } else { let mut v = cur; if ui.add(egui::DragValue::new(&mut v).speed(1.0)).changed() { out = Out::Set(v.to_string()); } }
        }
        3 => { let mut v: f64 = it.s.trim().parse().unwrap_or(0.0); let step: f64 = it.hs.split(',').nth(2).and_then(|x| x.trim().parse().ok()).unwrap_or(0.0); let mut dv = egui::DragValue::new(&mut v).speed(if step > 0.0 { step.max(0.001) } else { 0.02 }); if it.h == 1 { let mut p = it.hs.split(','); if let (Some(a), Some(b)) = (p.next().and_then(|x| x.trim().parse::<f64>().ok()), p.next().and_then(|x| x.trim().parse::<f64>().ok())) { dv = dv.range(a..=b); } } if ui.add(dv).changed() { out = Out::Set(format!("{v}")); } }
        4 | 21 | 22 => { let ml = it.t == 4 && it.h == 18; if let Some(t) = text_field(ui, id, &it.s, ml) { out = Out::Set(t); } }
        5 | 6 | 9 | 10 | 12 => {
            if let Some((name, mut v)) = vec_parts(&it.s) { let int = name.ends_with('i'); let mut ch = false; ui.horizontal(|ui| { for x in v.iter_mut() { ch |= ui.add(egui::DragValue::new(x).speed(if int { 1.0 } else { 0.05 })).changed(); } }); if ch { let parts: Vec<String> = v.iter().map(|x| if int { format!("{}", x.round() as i64) } else { format!("{x}") }).collect(); out = Out::Set(format!("{name}({})", parts.join(", "))); } }
            else if let Some(t) = text_field(ui, id, &it.s, false) { out = Out::Set(t); }
        }
        20 => {
            if let Some((_, v)) = vec_parts(&it.s) { if v.len() >= 3 { let mut c = [v[0], v[1], v[2], v.get(3).copied().unwrap_or(1.0)]; if ui.color_edit_button_rgba_unmultiplied(&mut c).changed() { out = Out::Set(format!("Color({}, {}, {}, {})", c[0], c[1], c[2], c[3])); } } }
            else if let Some(t) = text_field(ui, id, &it.s, false) { out = Out::Set(t); }
        }
        24 => {
            if !it.res.is_empty() { ui.horizontal(|ui| { if ui.button(egui::RichText::new(format!("{} ▸", if it.s.starts_with("res://") { it.s.rsplit('/').next().unwrap_or(&it.s).to_string() } else { it.res.clone() }))).on_hover_text("Edit this resource").clicked() { out = Out::Push; } if ui.small_button("x").on_hover_text("Clear").clicked() { out = Out::Clear; } }); }
            else {
                ui.horizontal(|ui| {
                    if it.h == 17 && !it.hs.is_empty() { let base = it.hs.split(',').next().unwrap_or("").to_string(); ui.menu_button("New ▾", |ui| { if let Some(l) = resclasses.get(&base) { egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| { for c in l { if ui.button(c).clicked() { out = Out::NewRes(c.clone()); ui.close(); } } }); } else { *want_classes = Some(base.clone()); ui.label("Loading…"); } }); }
                    if let Some(t) = text_field(ui, id, &it.s, false) { out = Out::Set(t); }
                });
            }
        }
        _ => { if let Some(t) = text_field(ui, id, &it.s, false) { out = Out::Set(t); } }
    }
    out
}

impl Engine {
    pub(super) fn draw_left(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        egui::Panel::left("eng_left").default_size(290.0).size_range(210.0..=480.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            let h = ui.available_height();
            ui.horizontal(|ui| { theme::section(ui, "Scene"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::quiet_button(ui, "+ Node", "Add a node under the selected one").clicked() { acts.push(Act::Dlg(Dlg::AddNode { parent: if self.sel.is_empty() { ".".into() } else { self.sel.clone() }, q: String::new(), name: String::new() })); }
            }); });
            egui::ScrollArea::vertical().id_salt("eng_tree").max_height(h * 0.5).auto_shrink([false, false]).show(ui, |ui| { match &self.scene { Some(s) if !s.tree.is_null() => self.tree_row(ui, &s.tree, 0, 0, 1, acts), _ => { ui.label(egui::RichText::new("No scene open. Double-click one in Files, or make a new scene.").color(theme::BONE3)); } } });
            ui.add_space(6.0);
            ui.horizontal(|ui| { theme::section(ui, "Files"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::quiet_button(ui, "Import", "Import new pictures and sounds (runs Godot's importer)").clicked() { acts.push(Act::Reimport); }
                if theme::quiet_button(ui, "Rescan", "Look at the folder again").clicked() { acts.push(Act::RefreshFiles); }
            }); });
            let Some(proj) = self.project() else { return };
            egui::ScrollArea::vertical().id_salt("eng_files").auto_shrink([false, false]).show(ui, |ui| {
                let root_resp = ui.add(egui::Label::new(egui::RichText::new("res://").color(theme::BONE2)).sense(egui::Sense::click())); root_resp.context_menu(|ui| dir_menu(ui, &proj, acts));
                for (p, depth, is_dir) in &self.files {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let sel = self.file_sel.as_ref() == Some(p); let kind = kind_of(p);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), egui::Sense::click_and_drag()); let pa = ui.painter();
                    if sel || resp.hovered() { pa.rect_filled(rect, 3.0, if sel { theme::INK3 } else { theme::INK2 }); }
                    let x = rect.left() + 4.0 + *depth as f32 * 12.0; let collapsed = self.collapsed.contains(p);
                    let (glyph, col) = if *is_dir { (if collapsed { "▸" } else { "▾" }, theme::BONE2) } else { match kind { "scene" => ("◆", Color32::from_rgb(120, 170, 240)), "text" => ("≡", theme::BONE2), "image" => ("▣", Color32::from_rgb(120, 200, 150)), _ => ("·", theme::BONE3) } };
                    pa.text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, glyph, egui::FontId::proportional(12.0), col); pa.text(pos2(x + 14.0, rect.center().y), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(12.5), theme::BONE);
                    if resp.clicked() { acts.push(if *is_dir { Act::ToggleDir(p.clone()) } else { Act::FileSel(p.clone()) }); }
                    if resp.double_clicked() && !*is_dir { acts.push(match kind { "scene" => Act::OpenScene(res_path(&proj, p)), "text" => Act::OpenFile(p.clone()), _ => Act::FileSel(p.clone()) }); }
                    resp.context_menu(|ui| {
                        if *is_dir { dir_menu(ui, p, acts); } else {
                            if kind == "scene" { if ui.button("Open").clicked() { acts.push(Act::OpenScene(res_path(&proj, p))); ui.close(); } if ui.button("Add to scene").clicked() { acts.push(Act::Call("instance", json!([if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() }, res_path(&proj, p)]), Rk::Mut)); ui.close(); } }
                            if kind == "text" && ui.button("Open").clicked() { acts.push(Act::OpenFile(p.clone())); ui.close(); }
                            if kind == "image" && ui.button("Add to scene as sprite").clicked() { acts.push(Act::Call("add_image", json!([if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() }, res_path(&proj, p)]), Rk::Mut)); ui.close(); }
                        }
                        if ui.button("Copy res:// path").clicked() { ui.ctx().copy_text(res_path(&proj, p)); ui.close(); }
                        if ui.button("Rename…").clicked() { acts.push(Act::Dlg(Dlg::RenameFile { path: p.clone(), name: name.clone() })); ui.close(); }
                        if ui.button("Delete…").clicked() { acts.push(Act::Dlg(Dlg::DeleteFile(p.clone()))); ui.close(); }
                        if ui.button("Show in file manager").clicked() { open_path(p.parent().unwrap_or(p)); ui.close(); }
                    });
                }
            });
        }));
    }

    fn tree_row(&self, ui: &mut egui::Ui, n: &Value, depth: usize, idx: usize, count: usize, acts: &mut Vec<Act>) {
        let path = n["p"].as_str().unwrap_or(".").to_string(); let name = n["n"].as_str().unwrap_or("").to_string(); let class = n["c"].as_str().unwrap_or("").to_string();
        let kids: Vec<&Value> = n["k"].as_array().map(|a| a.iter().collect()).unwrap_or_default(); let open = self.expanded.contains(&path); let sel = self.sel == path;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), egui::Sense::click_and_drag()); let pa = ui.painter();
        let drop_hover = resp.dnd_hover_payload::<String>().is_some();
        if sel || resp.hovered() || drop_hover { pa.rect_filled(rect, 3.0, if drop_hover { theme::EMBER_DIM } else if sel { theme::INK3 } else { theme::INK2 }); }
        let x = rect.left() + 4.0 + depth as f32 * 14.0;
        if !kids.is_empty() { pa.text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, if open { "▾" } else { "▸" }, egui::FontId::proportional(12.0), theme::BONE2); }
        pa.circle_filled(pos2(x + 20.0, rect.center().y), 4.0, color_for(&class));
        let mut right = rect.right() - 6.0;
        if let Some(v) = n["v"].as_bool() { let er = Rect::from_center_size(pos2(right - 6.0, rect.center().y), vec2(16.0, 16.0)); let er_resp = ui.interact(er, ui.id().with(("eye", &path)), egui::Sense::click()); ui.painter().text(er.center(), egui::Align2::CENTER_CENTER, if v { "◉" } else { "○" }, egui::FontId::proportional(12.0), if v { theme::BONE2 } else { theme::BONE3 }); if er_resp.clicked() { acts.push(Act::Call("set", json!([path.clone(), [], "visible", (!v).to_string()]), Rk::Mut)); } right -= 20.0; }
        if n["s"].as_bool() == Some(true) { ui.painter().text(pos2(right, rect.center().y), egui::Align2::RIGHT_CENTER, "S", egui::FontId::monospace(11.0), theme::EMBER_HI); right -= 14.0; }
        if n["i"].as_bool() == Some(true) { ui.painter().text(pos2(right, rect.center().y), egui::Align2::RIGHT_CENTER, "⧉", egui::FontId::proportional(11.0), theme::BONE3); }
        if self.rename.as_deref() == Some(path.as_str()) {
            let id = egui::Id::new(("rename", &path)); let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| name.clone());
            let er = Rect::from_min_max(pos2(x + 30.0, rect.top() + 1.0), pos2(rect.right() - 40.0, rect.bottom() - 1.0)); let r = ui.put(er, egui::TextEdit::singleline(&mut buf).id(id)); ui.data_mut(|d| d.insert_temp(id, buf.clone())); if !r.has_focus() && !r.lost_focus() { r.request_focus(); }
            if r.lost_focus() { if ui.input(|i| i.key_pressed(egui::Key::Enter)) && buf != name && !buf.trim().is_empty() { acts.push(Act::Call("rename", json!([path.clone(), buf.trim()]), Rk::Mut)); } ui.data_mut(|d| d.remove::<String>(id)); acts.push(Act::EndRename); }
        } else { ui.painter().text(pos2(x + 30.0, rect.center().y), egui::Align2::LEFT_CENTER, format!("{name}"), egui::FontId::proportional(13.0), theme::BONE); ui.painter().text(pos2(x + 30.0 + name.len() as f32 * 7.2 + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, &class, egui::FontId::proportional(10.5), theme::BONE3); }
        if resp.clicked() { if !kids.is_empty() && ui.input(|i| i.pointer.interact_pos().is_some_and(|p| p.x < x + 14.0)) { acts.push(Act::Toggle(path.clone())); } acts.push(Act::Select(path.clone())); }
        if resp.double_clicked() { acts.push(Act::StartRename(path.clone())); }
        if resp.drag_started() && path != "." { resp.dnd_set_drag_payload(path.clone()); }
        if let Some(p) = resp.dnd_release_payload::<String>() { if *p != path { acts.push(Act::Reparent((*p).clone(), path.clone())); } }
        resp.context_menu(|ui| {
            if ui.button("Add child node…").clicked() { acts.push(Act::Dlg(Dlg::AddNode { parent: path.clone(), q: String::new(), name: String::new() })); ui.close(); }
            if ui.button("Instance scene…").clicked() { let list = self.project().map(|p| scenes_in(&p)).unwrap_or_default(); acts.push(Act::Dlg(Dlg::Instance { parent: path.clone(), q: String::new(), list })); ui.close(); }
            if ui.button("New script…").clicked() { if let Some(p) = self.project() { acts.push(Act::Dlg(Dlg::NewScript { dir: p, name: name.to_lowercase().replace(' ', "_"), attach: Some((path.clone(), class.clone())) })); } ui.close(); }
            ui.separator();
            if ui.button("Rename").clicked() { acts.push(Act::StartRename(path.clone())); ui.close(); }
            if path != "." {
                if ui.button("Duplicate").clicked() { acts.push(Act::Call("dup", json!([path.clone()]), Rk::Mut)); ui.close(); }
                if idx > 0 && ui.button("Move up").clicked() { acts.push(Act::Call("move", json!([path.clone(), idx - 1]), Rk::Mut)); ui.close(); }
                if idx + 1 < count && ui.button("Move down").clicked() { acts.push(Act::Call("move", json!([path.clone(), idx + 1]), Rk::Mut)); ui.close(); }
                if ui.button("Delete").clicked() { acts.push(Act::Call("delete", json!([path.clone()]), Rk::Mut)); acts.push(Act::Select(".".into())); ui.close(); }
            }
            if ui.button("Focus in view").clicked() { acts.push(Act::Select(path.clone())); acts.push(Act::Call("focus", json!([path.clone()]), Rk::Focus)); ui.close(); }
            if ui.button("Copy node path").clicked() { ui.ctx().copy_text(path.clone()); ui.close(); }
        });
        if open { let c = kids.len(); for (i, k) in kids.iter().enumerate() { self.tree_row(ui, k, depth + 1, i, c, acts); } }
    }

    pub(super) fn draw_right(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        egui::Panel::right("eng_right").default_size(340.0).size_range(260.0..=560.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            let mut tab = self.insp_tab; theme::segmented(ui, &mut tab, &[(InspTab::Props, "Inspector", "Properties of the selected node"), (InspTab::Node, "Node", "Groups and signals")]); self.insp_tab = tab;
            ui.add_space(4.0);
            if self.sel.is_empty() || self.scene.is_none() { ui.label(egui::RichText::new("Select a node.").color(theme::BONE3)); return; }
            if self.insp_tab == InspTab::Node { self.node_tab(ui, acts); return; }
            ui.horizontal_wrapped(|ui| { let sel_name = self.sel.rsplit('/').next().unwrap_or(".").to_string(); if ui.link(format!("{} ({})", if self.sel == "." { "root".to_string() } else { sel_name }, if self.sub.is_empty() { self.props_cls.clone() } else { "node".into() })).clicked() { acts.push(Act::PopSub(0)); } for (i, s) in self.sub.iter().enumerate() { ui.label("›"); if ui.link(s).clicked() { acts.push(Act::PopSub(i + 1)); } } });
            ui.add(egui::TextEdit::singleline(&mut self.prop_filter).hint_text("Filter properties").desired_width(f32::INFINITY));
            let q = self.prop_filter.to_lowercase(); let salt = format!("{}|{:?}", self.sel, self.sub); let mut want_classes: Option<String> = None; let mut skip_group = false;
            egui::ScrollArea::vertical().id_salt("eng_props").auto_shrink([false, false]).show(ui, |ui| {
                for it in &self.props {
                    if !it.cat.is_empty() { ui.add_space(4.0); ui.label(egui::RichText::new(&it.cat).strong().color(theme::EMBER_HI)); skip_group = false; continue; }
                    if !it.group.is_empty() { ui.label(egui::RichText::new(&it.group).color(theme::BONE2).size(11.5)); continue; }
                    if !q.is_empty() && !it.n.to_lowercase().contains(&q) { continue; } if skip_group { continue; }
                    let mut out = Out::None;
                    ui.horizontal(|ui| { ui.add_sized([118.0, 18.0], egui::Label::new(egui::RichText::new(it.n.replace('_', " ")).color(theme::BONE2).size(12.0)).truncate()); out = prop_edit(ui, it, &salt, &self.resclasses, &mut want_classes); });
                    match out { Out::Set(t) => acts.push(Act::SetProp(it.n.clone(), t)), Out::Push => acts.push(Act::PushSub(it.n.clone())), Out::Clear => acts.push(Act::SetProp(it.n.clone(), String::new())), Out::NewRes(c) => acts.push(Act::Call("newres", json!([self.sel.clone(), self.sub.clone(), it.n.clone(), c]), Rk::Mut)), Out::None => {} }
                }
            });
            if let Some(b) = want_classes { if !self.resclasses.contains_key(&b) { acts.push(Act::Call("resclasses", json!([b.clone()]), Rk::ResClasses(b))); } }
        }));
    }

    fn node_tab(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let sel = self.sel.clone(); theme::section(ui, "Groups");
        let groups: Vec<String> = self.groups["groups"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        for g in &groups { ui.horizontal(|ui| { ui.label(g); if ui.small_button("x").clicked() { acts.push(Act::Call("group_set", json!([sel.clone(), g, false]), Rk::Quiet)); } }); }
        ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut self.anim_new).hint_text("Add to group").desired_width(160.0)); if ui.button("Add").clicked() && !self.anim_new.trim().is_empty() { let g = std::mem::take(&mut self.anim_new); acts.push(Act::Call("group_set", json!([sel.clone(), g.trim(), true]), Rk::Quiet)); } });
        ui.add_space(8.0); theme::section(ui, "Signals");
        let sigs: Vec<Value> = self.groups["signals"].as_array().cloned().unwrap_or_default();
        ui.horizontal_wrapped(|ui| { ui.label("Connect"); ui.add(egui::TextEdit::singleline(&mut self.connect_form.0).hint_text("signal").desired_width(90.0)); ui.label("to"); ui.add(egui::TextEdit::singleline(&mut self.connect_form.1).hint_text("node path").desired_width(90.0)); ui.add(egui::TextEdit::singleline(&mut self.connect_form.2).hint_text("method").desired_width(90.0));
            if ui.button("Connect").clicked() && !self.connect_form.0.is_empty() { let f = self.connect_form.clone(); acts.push(Act::Call("connect", json!([sel.clone(), f.0, f.1, f.2, true]), Rk::Quiet)); } });
        egui::ScrollArea::vertical().id_salt("eng_sigs").auto_shrink([false, false]).show(ui, |ui| { for s in &sigs { let name = s["n"].as_str().unwrap_or(""); let conns = s["c"].as_array().cloned().unwrap_or_default(); ui.horizontal(|ui| { if ui.link(egui::RichText::new(name).color(if conns.is_empty() { theme::BONE2 } else { theme::EMBER_HI })).clicked() { self.connect_form.0 = name.to_string(); } }); for c in &conns { ui.horizontal(|ui| { ui.add_space(14.0); let (to, m) = (c["to"].as_str().unwrap_or("?"), c["m"].as_str().unwrap_or("")); ui.label(egui::RichText::new(format!("→ {to}.{m}")).color(theme::BONE3).size(11.5)); if ui.small_button("x").clicked() { acts.push(Act::Call("connect", json!([sel.clone(), name, to, m, false]), Rk::Quiet)); } }); } } });
    }

    pub(super) fn draw_bottom(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let sel_class = self.scene.as_ref().and_then(|s| find(&s.tree, &self.sel)).and_then(|n| n["c"].as_str()).unwrap_or("").to_string();
        let is_player = sel_class == "AnimationPlayer";
        if is_player && self.anim_for != self.sel { self.anim_for = self.sel.clone(); self.anim_time = 0.0; self.anim_play = false; acts.push(Act::Call("anims", json!([self.sel.clone()]), Rk::Anims)); }
        let names: Vec<String> = self.anims.as_array().map(|a| a.iter().filter_map(|x| x["n"].as_str().map(String::from)).collect()).unwrap_or_default();
        if is_player && !names.contains(&self.anim_cur) { self.anim_cur = names.first().cloned().unwrap_or_default(); }
        egui::Panel::bottom("eng_bottom").default_size(190.0).size_range(100.0..=520.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            let mut b = self.bottom; theme::segmented(ui, &mut b, &[(Bottom::Output, "Output", "What Godot and your game print"), (Bottom::Anim, "Animation", "AnimationPlayer timelines"), (Bottom::Debug, "Debugger", "Errors and the running game's nodes")]); self.bottom = b; ui.add_space(4.0);
            match self.bottom {
                Bottom::Output => { let lines: Vec<String> = self.host.as_ref().and_then(|h| h.log.lock().ok().map(|l| l.iter().rev().take(300).rev().cloned().collect())).unwrap_or_default(); egui::ScrollArea::vertical().id_salt("eng_out").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| { for l in &lines { let c = if l.contains("ERROR") { Color32::from_rgb(230, 100, 90) } else if l.contains("WARNING") { Color32::from_rgb(232, 180, 80) } else { theme::BONE2 }; ui.label(egui::RichText::new(l).monospace().size(11.5).color(c)); } }); }
                Bottom::Anim => {
                    if !is_player { ui.label(egui::RichText::new("Select an AnimationPlayer node in the scene tree.").color(theme::BONE3)); return; }
                    let sel = self.sel.clone(); let cur = self.anim_cur.clone(); let anim = self.anims.as_array().and_then(|a| a.iter().find(|x| x["n"].as_str() == Some(&cur))).cloned(); let len = anim.as_ref().and_then(|a| a["len"].as_f64()).unwrap_or(1.0) as f32;
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("eng_anim").selected_text(if cur.is_empty() { "No animations" } else { &cur }).show_ui(ui, |ui| { for n in &names { if ui.selectable_label(*n == self.anim_cur, n).clicked() { self.anim_cur = n.clone(); self.anim_time = 0.0; } } });
                        ui.add(egui::TextEdit::singleline(&mut self.anim_new).hint_text("new animation").desired_width(110.0)); if ui.button("+ New").clicked() && !self.anim_new.trim().is_empty() { let n = std::mem::take(&mut self.anim_new); self.anim_cur = n.trim().to_string(); acts.push(Act::Call("anim_new", json!([sel.clone(), n.trim(), 1.0]), Rk::Quiet)); acts.push(Act::Call("anims", json!([sel.clone()]), Rk::Anims)); }
                        if !cur.is_empty() { if ui.button(if self.anim_play { "Pause" } else { "Play" }).clicked() { self.anim_play = !self.anim_play; } let mut l = len; if ui.add(egui::DragValue::new(&mut l).speed(0.05).range(0.05..=600.0).suffix(" s")).drag_stopped() { acts.push(Act::Call("anim_len", json!([sel.clone(), cur.clone(), l]), Rk::Quiet)); acts.push(Act::Call("anims", json!([sel.clone()]), Rk::Anims)); } }
                    });
                    if cur.is_empty() { return; }
                    ui.horizontal(|ui| { let mut t = self.anim_time; if ui.add(egui::Slider::new(&mut t, 0.0..=len).text("time").show_value(true)).changed() { self.anim_time = t; self.anim_play = false; acts.push(Act::Call("anim_seek", json!([sel.clone(), cur.clone(), t]), Rk::Quiet)); } });
                    ui.horizontal(|ui| { ui.label(egui::RichText::new(format!("Key target: {}", if self.anim_target.is_empty() { "(select a node, then the player)".to_string() } else { self.anim_target.clone() })).color(theme::BONE3)); ui.add(egui::TextEdit::singleline(&mut self.anim_prop).hint_text("property").desired_width(110.0)); if ui.button("Insert key").clicked() && !self.anim_target.is_empty() { acts.push(Act::Call("anim_key", json!([sel.clone(), cur.clone(), self.anim_target.clone(), self.anim_prop.trim(), self.anim_time]), Rk::Quiet)); acts.push(Act::Call("anims", json!([sel.clone()]), Rk::Anims)); } });
                    egui::ScrollArea::vertical().id_salt("eng_tracks").auto_shrink([false, false]).show(ui, |ui| { if let Some(a) = &anim { for tr in a["tracks"].as_array().cloned().unwrap_or_default() { ui.horizontal(|ui| { ui.add_sized([180.0, 16.0], egui::Label::new(egui::RichText::new(tr["p"].as_str().unwrap_or("")).size(11.5).color(theme::BONE2)).truncate()); let w = ui.available_width().max(80.0); let (rect, resp) = ui.allocate_exact_size(vec2(w, 16.0), egui::Sense::click_and_drag()); ui.painter().rect_filled(rect, 2.0, theme::INK1); for k in tr["k"].as_array().cloned().unwrap_or_default() { let tt = k.as_f64().unwrap_or(0.0) as f32; let x = rect.left() + tt / len.max(0.001) * rect.width(); ui.painter().circle_filled(pos2(x, rect.center().y), 4.0, theme::EMBER); } let px = rect.left() + self.anim_time / len.max(0.001) * rect.width(); ui.painter().line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.0, theme::BONE)); if resp.dragged() || resp.clicked() { if let Some(p) = resp.interact_pointer_pos() { let t = ((p.x - rect.left()) / rect.width() * len).clamp(0.0, len); self.anim_time = t; self.anim_play = false; acts.push(Act::Call("anim_seek", json!([sel.clone(), cur.clone(), t]), Rk::Quiet)); } } }); } } });
                }
                Bottom::Debug => {
                    let errs: Vec<String> = self.host.as_ref().and_then(|h| h.log.lock().ok().map(|l| l.iter().filter(|x| x.contains("ERROR") || x.contains("WARNING")).rev().take(80).cloned().collect())).unwrap_or_default();
                    ui.columns(2, |cols| {
                        cols[0].label(egui::RichText::new(if self.playing { "Running game" } else { "Play the game to inspect its nodes" }).color(theme::BONE3));
                        egui::ScrollArea::vertical().id_salt("eng_rtree").auto_shrink([false, false]).show(&mut cols[0], |ui| { if !self.remote.is_null() { let rt = self.remote.clone(); self.remote_row(ui, &rt, 0); } else { for e in &errs { ui.label(egui::RichText::new(e).monospace().size(11.0).color(Color32::from_rgb(230, 130, 100))); } } });
                        egui::ScrollArea::vertical().id_salt("eng_rprops").auto_shrink([false, false]).show(&mut cols[1], |ui| { for (n, v) in &self.remote_props { ui.horizontal(|ui| { ui.add_sized([110.0, 16.0], egui::Label::new(egui::RichText::new(n).size(11.5).color(theme::BONE2)).truncate()); ui.label(egui::RichText::new(v).monospace().size(11.0)); }); } });
                    });
                }
            }
        }));
    }

    fn remote_row(&mut self, ui: &mut egui::Ui, n: &Value, depth: usize) {
        let p = n["p"].as_str().unwrap_or(".").to_string(); let on = self.remote_sel == p;
        ui.horizontal(|ui| { ui.add_space(depth as f32 * 12.0); if ui.selectable_label(on, format!("{} ({})", n["n"].as_str().unwrap_or(""), n["c"].as_str().unwrap_or(""))).clicked() { self.remote_sel = p.clone(); self.remote_at = Instant::now() - Duration::from_secs(5); } });
        if let Some(a) = n["k"].as_array() { for c in a { self.remote_row(ui, c, depth + 1); } }
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some(proj) = self.project() else { return }; let mut close = false;
        let classes = self.classes.clone(); let sel_class = self.scene.as_ref().and_then(|s| find(&s.tree, &self.sel)).and_then(|n| n["c"].as_str()).unwrap_or("Node").to_string(); let mut settings_apply: Vec<(String, String)> = vec![]; let mut unsaved: Option<(String, u8)> = None;
        let anchor = egui::Align2::CENTER_CENTER;
        match &mut self.dlg {
            None => {}
            Some(Dlg::AddNode { parent, q, name }) => { egui::Window::new("Add node").collapsible(false).anchor(anchor, [0.0, 0.0]).default_width(360.0).show(ctx, |ui| {
                ui.add(egui::TextEdit::singleline(q).hint_text("Search node types").desired_width(f32::INFINITY)); let ql = q.to_lowercase();
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| { for (title, kind) in [("2D", 2), ("3D", 3), ("UI", 1), ("Other", 0)] { let items: Vec<&(String, i64)> = classes.iter().filter(|(c, k)| *k == kind && (ql.is_empty() || c.to_lowercase().contains(&ql))).collect(); if items.is_empty() { continue; } ui.label(egui::RichText::new(title).color(theme::EMBER_HI)); ui.horizontal_wrapped(|ui| { for (c, _) in items { let r = ui.selectable_label(name == c, c); if r.clicked() { *name = c.clone(); } if r.double_clicked() { acts.push(Act::Call("add", json!([parent.clone(), c, c]), Rk::Mut)); close = true; } } }); } });
                ui.horizontal(|ui| { ui.add_enabled_ui(!name.is_empty(), |ui| { if theme::primary_button(ui, "", "Create", "Add the node").clicked() { acts.push(Act::Call("add", json!([parent.clone(), name.clone(), name.clone()]), Rk::Mut)); close = true; } }); if ui.button("Cancel").clicked() { close = true; } if !name.is_empty() { ui.label(format!("{name} under {}", if parent == "." { "the root" } else { parent })); } });
            }); }
            Some(Dlg::Instance { parent, q, list }) => { egui::Window::new("Instance scene").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                ui.add(egui::TextEdit::singleline(q).hint_text("Search scenes").desired_width(320.0)); let ql = q.to_lowercase();
                egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| { for s in list.iter() { if !ql.is_empty() && !s.to_lowercase().contains(&ql) { continue; } if ui.selectable_label(false, s).clicked() { acts.push(Act::Call("instance", json!([parent.clone(), s]), Rk::Mut)); close = true; } } if list.is_empty() { ui.label("No other scenes in this project yet."); } });
                if ui.button("Cancel").clicked() { close = true; }
            }); }
            Some(Dlg::NewScene { dir, name, root }) => { egui::Window::new("New scene").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                ui.add(egui::TextEdit::singleline(name).hint_text("scene name").desired_width(260.0)); let roots = ["Node2D", "Node3D", "Control", "Node"];
                egui::ComboBox::from_id_salt("newscene_root").selected_text(format!("Root: {}", roots[*root])).show_ui(ui, |ui| { for (i, r) in roots.iter().enumerate() { ui.selectable_value(root, i, *r); } });
                let file = format!("{}.tscn", name.trim().trim_end_matches(".tscn")); let ok = !name.trim().is_empty() && !dir.join(&file).exists();
                ui.label(egui::RichText::new(res_path(&proj, &dir.join(&file))).color(theme::BONE3).size(11.5));
                ui.horizontal(|ui| { ui.add_enabled_ui(ok, |ui| { if theme::primary_button(ui, "", "Create", "").clicked() { let res = res_path(&proj, &dir.join(&file)); let rn: String = name.trim().trim_end_matches(".tscn").split('_').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect(); unsaved = Some((format!("{res}|{}|{}", roots[*root], if rn.is_empty() { "Root".to_string() } else { rn }), 9)); close = true; } }); if ui.button("Cancel").clicked() { close = true; } });
            }); }
            Some(Dlg::NewScript { dir, name, attach }) => { egui::Window::new("New script").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                ui.add(egui::TextEdit::singleline(name).hint_text("script name").desired_width(260.0)); let file = format!("{}.gd", name.trim().trim_end_matches(".gd")); let ok = !name.trim().is_empty() && !dir.join(&file).exists();
                if let Some((p, c)) = attach { ui.label(egui::RichText::new(format!("Will be attached to {} ({c})", if p == "." { "the root" } else { p })).color(theme::BONE3)); }
                ui.horizontal(|ui| { ui.add_enabled_ui(ok, |ui| { if theme::primary_button(ui, "", "Create", "").clicked() { let base = attach.as_ref().map(|a| a.1.clone()).unwrap_or_else(|| "Node".into()); let text = format!("extends {base}\n\n\nfunc _ready() -> void:\n\tpass\n\n\nfunc _process(delta: float) -> void:\n\tpass\n"); let path = dir.join(&file); if std::fs::write(&path, text).is_ok() { let res = res_path(&proj, &path); if let Some((p, _)) = attach { acts.push(Act::Select(p.clone())); acts.push(Act::SetProp("script".into(), res)); } acts.push(Act::OpenFile(path)); acts.push(Act::RefreshFiles); } close = true; } }); if ui.button("Cancel").clicked() { close = true; } });
            }); }
            Some(Dlg::NewFolder { dir, name }) => { egui::Window::new("New folder").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { ui.add(egui::TextEdit::singleline(name).desired_width(240.0)); ui.horizontal(|ui| { if theme::primary_button(ui, "", "Create", "").clicked() && !name.trim().is_empty() { let _ = std::fs::create_dir_all(dir.join(name.trim())); acts.push(Act::RefreshFiles); close = true; } if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::RenameFile { path, name }) => { egui::Window::new("Rename").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { ui.add(egui::TextEdit::singleline(name).desired_width(260.0)); ui.label(egui::RichText::new("Scenes that use this file keep the old path: fix them by hand.").color(theme::BONE3).size(11.0)); ui.horizontal(|ui| { if theme::primary_button(ui, "", "Rename", "").clicked() && !name.trim().is_empty() { let to = path.with_file_name(name.trim()); if !to.exists() && std::fs::rename(&*path, &to).is_ok() { acts.push(Act::RefreshFiles); } else { notify(Level::Error, "Could not rename"); } close = true; } if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::DeleteFile(path)) => { egui::Window::new("Delete").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { ui.label(format!("Delete {} for good?", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())); ui.horizontal(|ui| { if ui.button("Delete").clicked() { let r = if path.is_dir() { std::fs::remove_dir_all(&*path) } else { std::fs::remove_file(&*path) }; if r.is_err() { notify(Level::Error, "Could not delete"); } acts.push(Act::RefreshFiles); close = true; } if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::Unsaved(target)) => { egui::Window::new("Unsaved changes").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { ui.label("The open scene has changes."); ui.horizontal(|ui| { if theme::primary_button(ui, "", "Save and open", "").clicked() { unsaved = Some((target.clone(), 1)); close = true; } if ui.button("Discard").clicked() { unsaved = Some((target.clone(), 2)); close = true; } if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::Settings(rows)) => { egui::Window::new("Project settings").collapsible(false).anchor(anchor, [0.0, 0.0]).default_width(420.0).show(ctx, |ui| {
                for (k, label) in SETTINGS { if let Some(r) = rows.iter_mut().find(|r| r.0 == *k) { ui.horizontal(|ui| { ui.add_sized([130.0, 18.0], egui::Label::new(egui::RichText::new(*label).color(theme::BONE2))); let id = egui::Id::new(("setting", *k)); if let Some(t) = text_field(ui, id, &r.1, false) { r.1 = t.clone(); settings_apply.push((k.to_string(), t)); } }); } }
                ui.label(egui::RichText::new("Press Enter in a box to save it to project.godot. Renderer and stretch take effect the next time the project starts.").color(theme::BONE3).size(11.0)); if ui.button("Close").clicked() { close = true; }
            }); }
        }
        for (k, v) in settings_apply { acts.push(Act::Call("setting_set", json!([k, v]), Rk::Quiet)); }
        if let Some((t, mode)) = unsaved { match mode { 1 => { acts.push(Act::Call("save", json!([]), Rk::Saved(false))); acts.push(Act::Call("open", json!([t.clone()]), Rk::Open(t))); } 2 => { acts.push(Act::Call("open", json!([t.clone()]), Rk::Open(t))); } _ => { let mut p = t.split('|'); if let (Some(res), Some(cls), Some(nm)) = (p.next(), p.next(), p.next()) { if self.scene.as_ref().is_some_and(|s| s.dirty) { acts.push(Act::Call("save", json!([]), Rk::Saved(false))); } acts.push(Act::Call("new", json!([res, cls, nm]), Rk::Open(res.to_string()))); acts.push(Act::RefreshFiles); } } } }
        if close { self.dlg = None; }
        let _ = sel_class;
    }
}

pub(super) fn scenes_in(root: &Path) -> Vec<String> {
    fn walk(d: &Path, root: &Path, out: &mut Vec<String>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { continue; } if p.is_dir() { walk(&p, root, out); } else if p.extension().is_some_and(|x| x == "tscn") && out.len() < 2000 { out.push(res_path(root, &p)); } } }
    let mut v = vec![]; walk(root, root, &mut v); v.sort(); v
}
