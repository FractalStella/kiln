use super::*;
use eframe::egui::{pos2, vec2, Rect, Stroke};
use crate::ember::ide as eide;

fn open_path(p: &Path) { let s = p.to_string_lossy().to_string(); let _ = if cfg!(windows) { std::process::Command::new("explorer").arg(&s).spawn() } else if cfg!(target_os = "macos") { std::process::Command::new("open").arg(&s).spawn() } else { std::process::Command::new("xdg-open").arg(&s).spawn() }; }
fn kind_of(p: &Path) -> &'static str { match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() { "tscn" | "scn" => "scene", "gd" | "gdshader" | "gdshaderinc" | "cfg" | "json" | "md" | "txt" | "csv" | "tres" | "godot" | "ini" | "import" => "text", "png" | "jpg" | "jpeg" | "webp" | "svg" | "bmp" => "image", "glb" | "gltf" | "fbx" => "model", _ => "other" } }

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
    if ui.button("New script…").clicked() { acts.push(Act::Dlg(Dlg::NewScript { dir: dir.to_path_buf(), name: "new_script".into(), attach: None, kind: 0 })); ui.close(); }
    if ui.button("New folder…").clicked() { acts.push(Act::Dlg(Dlg::NewFolder { dir: dir.to_path_buf(), name: "folder".into() })); ui.close(); }
    if ui.button("Show in file manager").clicked() { open_path(dir); ui.close(); }
}

enum Out { None, Set(String), Push, Clear, NewRes(String) }

pub(super) struct Pk<'a> { pub files: &'a [(PathBuf, usize, bool)], pub proj: &'a Path, pub tree: Option<&'a Value>, pub sel: &'a str }

fn flat_nodes(n: &Value, out: &mut Vec<String>) { if let Some(p) = n["p"].as_str() { out.push(p.to_string()); } for k in n["k"].as_array().into_iter().flatten() { flat_nodes(k, out); } }
pub(super) fn relative_path(from: &str, to: &str) -> String {
    let f: Vec<&str> = if from == "." { vec![] } else { from.split('/').collect() }; let t: Vec<&str> = if to == "." { vec![] } else { to.split('/').collect() };
    let c = f.iter().zip(&t).take_while(|(a, b)| a == b).count(); let mut parts: Vec<&str> = vec![".."; f.len() - c]; parts.extend(&t[c..]); if parts.is_empty() { ".".into() } else { parts.join("/") }
}
fn class_exts(hs: &str) -> Vec<&'static str> {
    let mut v = vec![]; for c in hs.split(',') { v.extend(match c.trim() { "Texture2D" | "Texture" | "CompressedTexture2D" | "ImageTexture" => vec!["png", "jpg", "jpeg", "webp", "svg"], "PackedScene" => vec!["tscn", "scn", "glb", "gltf"], "AudioStream" => vec!["ogg", "wav", "mp3"], "Script" | "GDScript" => vec!["gd"], "Font" | "FontFile" => vec!["ttf", "otf", "woff"], "Shader" => vec!["gdshader"], "Mesh" | "ArrayMesh" => vec!["glb", "tres", "res"], "Material" | "ShaderMaterial" | "StandardMaterial3D" => vec!["tres", "res"], "Theme" | "StyleBox" | "Resource" => vec!["tres", "res"], _ => vec![] }); } v
}

fn prop_edit(ui: &mut egui::Ui, it: &PropItem, salt: &str, resclasses: &HashMap<String, Vec<String>>, want_classes: &mut Option<String>, pk: &Pk) -> Out {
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
        22 => { ui.horizontal(|ui| { if let Some(t) = text_field(ui, id, &it.s, false) { out = Out::Set(t); } ui.menu_button("⌖", |ui| { let mut all = vec![]; if let Some(t) = pk.tree { flat_nodes(t, &mut all); } egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| { for n in all { if ui.button(&n).clicked() { out = Out::Set(relative_path(pk.sel, &n)); ui.close(); } } }); }).response.on_hover_text("Pick a node in this scene"); }); }
        27 | 28 | 29..=38 => { if let Some(t) = text_field(ui, id, &it.s, true) { out = Out::Set(t); } }
        4 | 21 => { let ml = it.t == 4 && it.h == 18; if let Some(t) = text_field(ui, id, &it.s, ml) { out = Out::Set(t); } }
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
                    let exts = class_exts(&it.hs); ui.menu_button("…", |ui| { egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| { for (p, _, d) in pk.files { if *d { continue; } let e = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase(); if !exts.is_empty() && !exts.contains(&e.as_str()) { continue; } let r = res_path(pk.proj, p); if ui.button(&r).clicked() { out = Out::Set(r); ui.close(); } } }); }).response.on_hover_text("Pick a file from the project");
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
            ui.horizontal(|ui| { theme::section(ui, "Parts"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::quiet_button(ui, "+ Part", "Add a part under the selected one").clicked() { acts.push(Act::Dlg(Dlg::AddNode { parent: if self.sel.is_empty() { ".".into() } else { self.sel.clone() }, q: String::new(), name: String::new() })); }
            }); });
            ui.add(egui::TextEdit::singleline(&mut self.xf.filter).hint_text("Find a part (name or type)").desired_width(f32::INFINITY));
            egui::ScrollArea::vertical().id_salt("eng_tree").max_height(h * 0.5).auto_shrink([false, false]).show(ui, |ui| { match &self.scene { Some(s) if !s.tree.is_null() => self.tree_row(ui, &s.tree, 0, 0, 1, acts), _ => { ui.label(egui::RichText::new("No scene open. Double-click one in Files, or make a new scene.").color(theme::BONE3)); } } });
            ui.add_space(6.0);
            ui.horizontal(|ui| { theme::section(ui, "Library"); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::quiet_button(ui, "Import", "Import new pictures and sounds ").clicked() { acts.push(Act::Reimport); }
                if theme::quiet_button(ui, "Rescan", "Look at the folder again").clicked() { acts.push(Act::RefreshFiles); }
                if theme::quiet_button(ui, "Search", "Find text in every script and scene (Ctrl+Shift+F)").clicked() { acts.push(Act::Dlg(Dlg::FindFiles { q: String::new(), results: vec![] })); }
            }); });
            let Some(proj) = self.project() else { return }; self.fcol.ensure(&proj); let fcol_snapshot = self.fcol.map.clone(); let mut fcol = icons::FolderColors::default(); fcol.map = fcol_snapshot; let mut fcol_set: Option<(PathBuf, Option<&'static str>)> = None;
            egui::ScrollArea::vertical().id_salt("eng_files").auto_shrink([false, false]).show(ui, |ui| {
                let root_resp = ui.add(egui::Label::new(egui::RichText::new("res://").color(theme::BONE2)).sense(egui::Sense::click())); root_resp.context_menu(|ui| dir_menu(ui, &proj, acts));
                for (p, depth, is_dir) in &self.files {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let sel = self.file_sel.as_ref() == Some(p); let kind = kind_of(p);
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), egui::Sense::click_and_drag()); let pa = ui.painter();
                    if sel || resp.hovered() { pa.rect_filled(rect, 3.0, if sel { theme::INK3 } else { theme::INK2 }); }
                    let x = rect.left() + 4.0 + *depth as f32 * 12.0; let collapsed = self.collapsed.contains(p);
                    let cy = rect.center().y; let ctx = ui.ctx().clone();
                    if *is_dir { icons::paint(&ctx, pa, Rect::from_center_size(pos2(x + 5.0, cy), vec2(14.0, 14.0)), if collapsed { "GuiTreeArrowRight" } else { "GuiTreeArrowDown" }, theme::BONE2); icons::paint(&ctx, pa, Rect::from_center_size(pos2(x + 23.0, cy), vec2(16.0, 16.0)), "Folder", fcol.color_of(&proj, p)); }
                    else { icons::paint(&ctx, pa, Rect::from_center_size(pos2(x + 23.0, cy), vec2(16.0, 16.0)), icons::file_icon(p), Color32::WHITE); }
                    pa.text(pos2(x + 36.0, cy), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(12.5), theme::BONE);
                    if resp.drag_started() && !*is_dir { resp.dnd_set_drag_payload(res_path(&proj, p)); }
                    if resp.clicked() { acts.push(if *is_dir { Act::ToggleDir(p.clone()) } else { Act::FileSel(p.clone()) }); }
                    if resp.double_clicked() && !*is_dir { acts.push(match kind { "scene" => Act::OpenScene(res_path(&proj, p)), "text" => Act::OpenFile(p.clone()), _ => Act::FileSel(p.clone()) }); }
                    resp.context_menu(|ui| {
                        if *is_dir { dir_menu(ui, p, acts); ui.separator(); ui.menu_button("Set folder color", |ui| { for (n, c) in icons::FOLDER_PALETTE { let r = ui.button(egui::RichText::new(format!("● {n}")).color(Color32::from_rgb(c[0], c[1], c[2]))); if r.clicked() { fcol_set = Some((p.clone(), Some(n))); ui.close(); } } if ui.button("Default").clicked() { fcol_set = Some((p.clone(), None)); ui.close(); } }); } else {
                            if kind == "scene" { if ui.button("Open").clicked() { acts.push(Act::OpenScene(res_path(&proj, p))); ui.close(); } if ui.button("Add to scene").clicked() { acts.push(Act::Call("instance", json!([if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() }, res_path(&proj, p)]), Rk::Mut)); ui.close(); } }
                            if kind == "text" && ui.button("Open").clicked() { acts.push(Act::OpenFile(p.clone())); ui.close(); }
                            if kind == "model" && ui.button("Add to scene as 3D model").clicked() { acts.push(Act::Call("instance", json!([if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() }, res_path(&proj, p)]), Rk::Mut)); ui.close(); }
                            if kind == "image" && ui.button("Add to scene as sprite").clicked() { acts.push(Act::Call("add_image", json!([if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() }, res_path(&proj, p)]), Rk::Mut)); ui.close(); }
                        }
                        if ui.button("Copy res:// path").clicked() { ui.ctx().copy_text(res_path(&proj, p)); ui.close(); }
                        if ui.button("Rename…").clicked() { acts.push(Act::Dlg(Dlg::RenameFile { path: p.clone(), name: name.clone() })); ui.close(); }
                        if ui.button("Delete…").clicked() { acts.push(Act::Dlg(Dlg::DeleteFile(p.clone()))); ui.close(); }
                        if ui.button("Show in file manager").clicked() { open_path(p.parent().unwrap_or(p)); ui.close(); }
                    });
                }
            });
            if let Some((d, c)) = fcol_set { self.fcol.set(&d, c); }
        }));
    }

    fn image_files(&self) -> Vec<String> { let proj = self.project().unwrap_or_default(); self.files.iter().filter(|(p, _, d)| !*d && p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_ascii_lowercase().as_str()))).map(|(p, _, _)| res_path(&proj, p)).collect() }

    fn img_combo(&mut self, ui: &mut egui::Ui, salt: &str) { let imgs = self.image_files(); let cur = self.xf.pick_img.clone(); egui::ComboBox::from_id_salt(salt).selected_text(if cur.is_empty() { "choose a picture".to_string() } else { cur.clone() }).width(240.0).show_ui(ui, |ui| { for i in imgs { if ui.selectable_label(cur == i, &i).clicked() { self.xf.pick_img = i; } } }); }

    fn tiles_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.sel_class() != "TileMapLayer" { ui.label(egui::RichText::new("Select a TileMapLayer node in the scene tree (add one with + Node).").color(theme::BONE3)); return; }
        let sel = self.sel.clone(); let has = self.xf.tinfo["has_set"].as_bool().unwrap_or(false);
        if !has {
            ui.label(egui::RichText::new("This layer has no tiles yet. Pick a sprite sheet and the size of one tile.").color(theme::BONE2));
            ui.horizontal(|ui| { self.img_combo(ui, "tile_img"); ui.add(egui::DragValue::new(&mut self.xf.tw.0).range(1..=512).prefix("w ")); ui.add(egui::DragValue::new(&mut self.xf.tw.1).range(1..=512).prefix("h ")); if theme::primary_button(ui, "", "Make tile set", "Cut the picture into tiles").clicked() && !self.xf.pick_img.is_empty() { acts.push(Act::Call("tileset_make", json!([sel.clone(), self.xf.pick_img.clone(), self.xf.tw.0, self.xf.tw.1]), Rk::Mut)); } });
            return;
        }
        let tex_path = self.xf.tinfo["texture"].as_str().unwrap_or("").to_string(); let grid = (self.xf.tinfo["grid"][0].as_i64().unwrap_or(1).max(1), self.xf.tinfo["grid"][1].as_i64().unwrap_or(1).max(1));
        ui.horizontal(|ui| { ui.checkbox(&mut self.xf.paint, "Paint in the view").on_hover_text("Drag in the scene view to paint; hold Shift to erase"); ui.label(egui::RichText::new(format!("tile {},{}   ·   {} painted cells", self.xf.tsel.0, self.xf.tsel.1, self.xf.tinfo["cells"].as_i64().unwrap_or(0))).color(theme::BONE3).size(11.5)); });
        if self.xf.ttex.as_ref().map(|t| t.0.as_str()) != Some(tex_path.as_str()) && !tex_path.is_empty() { if let Some(proj) = self.project() { if let Ok(img) = image::open(proj.join(tex_path.trim_start_matches("res://"))) { let rgba = img.to_rgba8(); let t = ui.ctx().load_texture("tile_palette", egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()), egui::TextureOptions::NEAREST); self.xf.ttex = Some((tex_path.clone(), t)); } } }
        if let Some((_, t)) = &self.xf.ttex { let avail = vec2(ui.available_width().min(520.0), 170.0); let ts = t.size_vec2(); let sc = (avail.x / ts.x).min(avail.y / ts.y).min(4.0); let size = ts * sc; let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click()); ui.painter().image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            let (cw, ch) = (size.x / grid.0 as f32, size.y / grid.1 as f32); for x in 0..=grid.0 { ui.painter().line_segment([pos2(rect.left() + x as f32 * cw, rect.top()), pos2(rect.left() + x as f32 * cw, rect.bottom())], Stroke::new(0.5, Color32::from_white_alpha(50))); } for y in 0..=grid.1 { ui.painter().line_segment([pos2(rect.left(), rect.top() + y as f32 * ch), pos2(rect.right(), rect.top() + y as f32 * ch)], Stroke::new(0.5, Color32::from_white_alpha(50))); }
            let sr = Rect::from_min_size(pos2(rect.left() + self.xf.tsel.0 as f32 * cw, rect.top() + self.xf.tsel.1 as f32 * ch), vec2(cw, ch)); ui.painter().rect_stroke(sr, 0.0, Stroke::new(2.0, theme::EMBER), egui::StrokeKind::Inside);
            if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.clicked()) { self.xf.tsel = ((((p.x - rect.left()) / cw) as i64).clamp(0, grid.0 - 1), (((p.y - rect.top()) / ch) as i64).clamp(0, grid.1 - 1)); self.xf.paint = true; } }
    }

    fn audio_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let buses: Vec<Value> = self.xf.ainfo["buses"].as_array().cloned().unwrap_or_default();
        egui::ScrollArea::vertical().id_salt("eng_audio").max_height(180.0).show(ui, |ui| { for (i, b) in buses.iter().enumerate() { ui.horizontal(|ui| {
            ui.add_sized([100.0, 18.0], egui::Label::new(egui::RichText::new(b["n"].as_str().unwrap_or("")).strong().color(theme::EMBER_HI)));
            let mut db = b["db"].as_f64().unwrap_or(0.0); if ui.add(egui::Slider::new(&mut db, -60.0..=12.0).suffix(" dB").fixed_decimals(1)).changed() { acts.push(Act::Call("bus_set", json!([i, "db", db]), Rk::Quiet)); }
            let mut m = b["mute"].as_bool().unwrap_or(false); if ui.checkbox(&mut m, "mute").changed() { acts.push(Act::Call("bus_set", json!([i, "mute", m]), Rk::Quiet)); } let mut so = b["solo"].as_bool().unwrap_or(false); if ui.checkbox(&mut so, "solo").changed() { acts.push(Act::Call("bus_set", json!([i, "solo", so]), Rk::Quiet)); }
            ui.label(egui::RichText::new(format!("→ {}", b["send"].as_str().unwrap_or(""))).color(theme::BONE3).size(11.0));
            for (k, f) in b["fx"].as_array().into_iter().flatten().enumerate() { if ui.small_button(format!("{} ×", f.as_str().unwrap_or("").trim_start_matches("AudioEffect"))).on_hover_text("Remove effect").clicked() { acts.push(Act::Call("bus_set", json!([i, "fx_remove", k]), Rk::Quiet)); } }
            ui.menu_button("+ effect", |ui| { for e in ["Reverb", "Delay", "Chorus", "Compressor", "Limiter", "Distortion", "LowPassFilter", "HighPassFilter", "Amplify", "PitchShift"] { if ui.button(e).clicked() { acts.push(Act::Call("bus_set", json!([i, "fx_add", format!("AudioEffect{e}")]), Rk::Quiet)); ui.close(); } } });
            if i > 0 && ui.small_button("Delete").clicked() { acts.push(Act::Call("bus_set", json!([i, "remove", 0]), Rk::Quiet)); } }); } });
        ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut self.xf.new_bus).hint_text("Music, Voice, Effects…").desired_width(160.0)); if ui.button("Add bus").clicked() && !self.xf.new_bus.trim().is_empty() { acts.push(Act::Call("bus_add", json!([self.xf.new_bus.trim()]), Rk::Quiet)); self.xf.new_bus.clear(); } if theme::primary_button(ui, "", "Save layout", "Write default_bus_layout.tres and use it in the game").clicked() { acts.push(Act::Call("bus_save", Value::Null, Rk::Quiet)); } });
    }

    fn frames_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.sel_class() != "AnimatedSprite2D" { ui.label(egui::RichText::new("Select an AnimatedSprite2D node in the scene tree.").color(theme::BONE3)); return; }
        let sel = self.sel.clone();
        ui.horizontal(|ui| { self.img_combo(ui, "frames_img"); ui.add(egui::DragValue::new(&mut self.xf.fcols.0).range(1..=64).prefix("columns ")); ui.add(egui::DragValue::new(&mut self.xf.fcols.1).range(1..=64).prefix("rows ")); ui.add(egui::TextEdit::singleline(&mut self.xf.fname).desired_width(80.0)); ui.add(egui::DragValue::new(&mut self.xf.ffps).range(1.0..=120.0).suffix(" fps")); if theme::primary_button(ui, "", "Make animation", "Cut the sheet into frames").clicked() && !self.xf.pick_img.is_empty() && !self.xf.fname.trim().is_empty() { acts.push(Act::Call("frames_make", json!([sel.clone(), self.xf.pick_img.clone(), self.xf.fcols.0, self.xf.fcols.1, self.xf.fname.trim(), self.xf.ffps]), Rk::Quiet)); } });
        let anims: Vec<Value> = self.xf.finfo["anims"].as_array().cloned().unwrap_or_default();
        for a in anims { let name = a["n"].as_str().unwrap_or("").to_string(); ui.horizontal(|ui| {
            ui.add_sized([110.0, 18.0], egui::Label::new(egui::RichText::new(&name).monospace().color(theme::EMBER_HI))); ui.label(egui::RichText::new(format!("{} frames", a["frames"].as_i64().unwrap_or(0))).color(theme::BONE3).size(11.5));
            let mut fps = a["fps"].as_f64().unwrap_or(8.0); if ui.add(egui::DragValue::new(&mut fps).range(1.0..=120.0).suffix(" fps")).changed() { acts.push(Act::Call("frames_set", json!([sel.clone(), name.clone(), "fps", fps]), Rk::Quiet)); }
            let mut lp = a["loop"].as_bool().unwrap_or(true); if ui.checkbox(&mut lp, "loop").changed() { acts.push(Act::Call("frames_set", json!([sel.clone(), name.clone(), "loop", lp]), Rk::Quiet)); }
            if ui.small_button("Use").clicked() { acts.push(Act::Call("frames_set", json!([sel.clone(), name.clone(), "use", 0]), Rk::Quiet)); } if ui.small_button("Play").clicked() { acts.push(Act::Call("frames_set", json!([sel.clone(), name.clone(), "play", 0]), Rk::Quiet)); } if ui.small_button("Stop").clicked() { acts.push(Act::Call("frames_set", json!([sel.clone(), name.clone(), "stop", 0]), Rk::Quiet)); } if ui.small_button("Delete").clicked() { acts.push(Act::Call("frames_set", json!([sel.clone(), name.clone(), "delete", 0]), Rk::Quiet)); } }); }
    }

    fn tree_row(&self, ui: &mut egui::Ui, n: &Value, depth: usize, idx: usize, count: usize, acts: &mut Vec<Act>) {
        let path = n["p"].as_str().unwrap_or(".").to_string(); let name = n["n"].as_str().unwrap_or("").to_string(); let class = n["c"].as_str().unwrap_or("").to_string();
        if !self.xf.filter.is_empty() && !subtree_matches(n, &self.xf.filter.to_lowercase()) { return; }
        let kids: Vec<&Value> = n["k"].as_array().map(|a| a.iter().collect()).unwrap_or_default(); let filtering = !self.xf.filter.is_empty(); let open = self.expanded.contains(&path) || filtering; let sel = self.sel == path || self.xf.multi.contains(&path);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), egui::Sense::click_and_drag()); let pa = ui.painter();
        let drop_hover = resp.dnd_hover_payload::<String>().is_some();
        if sel || resp.hovered() || drop_hover { pa.rect_filled(rect, 3.0, if drop_hover { theme::EMBER_DIM } else if sel { theme::INK3 } else { theme::INK2 }); }
        let x = rect.left() + 4.0 + depth as f32 * 14.0;
        if !kids.is_empty() { icons::paint(ui.ctx(), pa, Rect::from_center_size(pos2(x + 4.0, rect.center().y), vec2(14.0, 14.0)), if open { "GuiTreeArrowDown" } else { "GuiTreeArrowRight" }, theme::BONE2); }
        icons::paint(ui.ctx(), pa, Rect::from_center_size(pos2(x + 21.0, rect.center().y), vec2(16.0, 16.0)), icons::class_icon(&class), Color32::WHITE);
        let mut right = rect.right() - 6.0;
        if let Some(v) = n["v"].as_bool() { let er = Rect::from_center_size(pos2(right - 6.0, rect.center().y), vec2(16.0, 16.0)); let er_resp = ui.interact(er, ui.id().with(("eye", &path)), egui::Sense::click()); icons::paint(ui.ctx(), ui.painter(), er.shrink(1.0), if v { "GuiVisibilityVisible" } else { "GuiVisibilityHidden" }, if v { theme::BONE2 } else { theme::BONE3 }); if er_resp.clicked() { acts.push(Act::Call("set", json!([path.clone(), [], "visible", (!v).to_string()]), Rk::Mut)); } right -= 20.0; }
        if n["s"].as_bool() == Some(true) { ui.painter().text(pos2(right, rect.center().y), egui::Align2::RIGHT_CENTER, "S", egui::FontId::monospace(11.0), theme::EMBER_HI); right -= 14.0; }
        if n["i"].as_bool() == Some(true) { ui.painter().text(pos2(right, rect.center().y), egui::Align2::RIGHT_CENTER, "⧉", egui::FontId::proportional(11.0), theme::BONE3); }
        if self.rename.as_deref() == Some(path.as_str()) {
            let id = egui::Id::new(("rename", &path)); let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| name.clone());
            let er = Rect::from_min_max(pos2(x + 30.0, rect.top() + 1.0), pos2(rect.right() - 40.0, rect.bottom() - 1.0)); let r = ui.put(er, egui::TextEdit::singleline(&mut buf).id(id)); ui.data_mut(|d| d.insert_temp(id, buf.clone())); if !r.has_focus() && !r.lost_focus() { r.request_focus(); }
            if r.lost_focus() { if ui.input(|i| i.key_pressed(egui::Key::Enter)) && buf != name && !buf.trim().is_empty() { acts.push(Act::Call("rename", json!([path.clone(), buf.trim()]), Rk::Mut)); } ui.data_mut(|d| d.remove::<String>(id)); acts.push(Act::EndRename); }
        } else { ui.painter().text(pos2(x + 30.0, rect.center().y), egui::Align2::LEFT_CENTER, format!("{name}"), egui::FontId::proportional(13.0), theme::BONE); ui.painter().text(pos2(x + 30.0 + name.len() as f32 * 7.2 + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, &class, egui::FontId::proportional(10.5), theme::BONE3); }
        if resp.clicked() { if !kids.is_empty() && ui.input(|i| i.pointer.interact_pos().is_some_and(|p| p.x < x + 14.0)) { acts.push(Act::Toggle(path.clone())); } if ui.input(|i| i.modifiers.command || i.modifiers.shift) { acts.push(Act::Multi(path.clone())); } else { acts.push(Act::Select(path.clone())); } }
        if resp.double_clicked() { acts.push(Act::StartRename(path.clone())); }
        if resp.drag_started() && path != "." { resp.dnd_set_drag_payload(path.clone()); }
        if let Some(p) = resp.dnd_release_payload::<String>() { if p.starts_with("res://") { if p.ends_with(".tscn") || p.ends_with(".scn") { acts.push(Act::Call("instance", json!([path.clone(), (*p).clone()]), Rk::Mut)); } else if [".png", ".jpg", ".jpeg", ".webp", ".svg"].iter().any(|e| p.ends_with(e)) { acts.push(Act::Call("add_image", json!([path.clone(), (*p).clone()]), Rk::Mut)); } else if [".glb", ".gltf", ".fbx"].iter().any(|e| p.ends_with(e)) { acts.push(Act::Call("instance", json!([path.clone(), (*p).clone()]), Rk::Mut)); } } else if *p != path { acts.push(Act::Reparent((*p).clone(), path.clone())); } }
        resp.context_menu(|ui| {
            if ui.button("Add child node…").clicked() { acts.push(Act::Dlg(Dlg::AddNode { parent: path.clone(), q: String::new(), name: String::new() })); ui.close(); }
            if ui.button("Instance scene…").clicked() { let list = self.project().map(|p| scenes_in(&p)).unwrap_or_default(); acts.push(Act::Dlg(Dlg::Instance { parent: path.clone(), q: String::new(), list })); ui.close(); }
            if ui.button("New script…").clicked() { if let Some(p) = self.project() { acts.push(Act::Dlg(Dlg::NewScript { dir: p, name: name.to_lowercase().replace(' ', "_"), attach: Some((path.clone(), class.clone())), kind: 0 })); } ui.close(); }
            ui.separator();
            if ui.button("Rename").clicked() { acts.push(Act::StartRename(path.clone())); ui.close(); }
            if path != "." {
                if ui.button("Duplicate").clicked() { acts.push(Act::Call("dup", json!([path.clone()]), Rk::Mut)); ui.close(); }
                if idx > 0 && ui.button("Move up").clicked() { acts.push(Act::Call("move", json!([path.clone(), idx - 1]), Rk::Mut)); ui.close(); }
                if idx + 1 < count && ui.button("Move down").clicked() { acts.push(Act::Call("move", json!([path.clone(), idx + 1]), Rk::Mut)); ui.close(); }
                if ui.button("Delete").clicked() { acts.push(Act::Call("delete", json!([path.clone()]), Rk::Mut)); acts.push(Act::Select(".".into())); ui.close(); }
            }
            if !kids.is_empty() && path != "." && ui.button("Ungroup (move children up)").clicked() { acts.push(Act::Call("ungroup", json!([path.clone()]), Rk::Mut)); acts.push(Act::Select(".".into())); ui.close(); }
            if ui.button("Focus in view").clicked() { acts.push(Act::Select(path.clone())); acts.push(Act::Call("focus", json!([path.clone()]), Rk::Focus)); ui.close(); }
            if ui.button("Copy node path").clicked() { ui.ctx().copy_text(path.clone()); ui.close(); }
        });
        if open { let c = kids.len(); for (i, k) in kids.iter().enumerate() { self.tree_row(ui, k, depth + 1, i, c, acts); } }
    }

    pub(super) fn draw_right(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        egui::Panel::right("eng_right").default_size(340.0).size_range(260.0..=560.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            let mut tab = self.insp_tab; theme::segmented(ui, &mut tab, &[(InspTab::Props, "Traits", "Properties of the selected part"), (InspTab::Node, "Wiring", "Groups and signals")]); self.insp_tab = tab;
            ui.add_space(4.0);
            if self.sel.is_empty() || self.scene.is_none() { ui.label(egui::RichText::new("Select a node.").color(theme::BONE3)); return; }
            if self.insp_tab == InspTab::Node { self.node_tab(ui, acts); return; }
            ui.horizontal_wrapped(|ui| { let sel_name = self.sel.rsplit('/').next().unwrap_or(".").to_string(); if ui.link(format!("{} ({})", if self.sel == "." { "root".to_string() } else { sel_name }, if self.sub.is_empty() { self.props_cls.clone() } else { "node".into() })).clicked() { acts.push(Act::PopSub(0)); } for (i, s) in self.sub.iter().enumerate() { ui.label("›"); if ui.link(s).clicked() { acts.push(Act::PopSub(i + 1)); } } });
            ui.add(egui::TextEdit::singleline(&mut self.prop_filter).hint_text("Filter properties").desired_width(f32::INFINITY));
            let q = self.prop_filter.to_lowercase(); let salt = format!("{}|{:?}", self.sel, self.sub); let mut want_classes: Option<String> = None; let mut skip_group = false; let proj_dir = self.project().unwrap_or_default(); let sel_now = self.sel.clone(); let pk = Pk { files: &self.files, proj: &proj_dir, tree: self.scene.as_ref().map(|s| &s.tree), sel: &sel_now };
            egui::ScrollArea::vertical().id_salt("eng_props").auto_shrink([false, false]).show(ui, |ui| {
                for it in &self.props {
                    if !it.cat.is_empty() { ui.add_space(4.0); ui.label(egui::RichText::new(&it.cat).strong().color(theme::EMBER_HI)); skip_group = false; continue; }
                    if !it.group.is_empty() { ui.label(egui::RichText::new(&it.group).color(theme::BONE2).size(11.5)); continue; }
                    if !q.is_empty() && !it.n.to_lowercase().contains(&q) { continue; } if skip_group { continue; }
                    let mut out = Out::None;
                    ui.horizontal(|ui| { ui.add_sized([118.0, 18.0], egui::Label::new(egui::RichText::new(it.n.replace('_', " ")).color(theme::BONE2).size(12.0)).truncate()); out = prop_edit(ui, it, &salt, &self.resclasses, &mut want_classes, &pk); });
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
            let mut b = self.bottom; theme::segmented(ui, &mut b, &[(Bottom::Output, "Output", "What the engine and your game print"), (Bottom::Problems, "Problems", "Errors and warnings in your scripts"), (Bottom::Anim, "Animation", "AnimationPlayer timelines"), (Bottom::Tiles, "Tiles", "Make a tile set from a picture and paint tiles"), (Bottom::Frames, "Frames", "Sprite animations from a sprite sheet"), (Bottom::Audio, "Audio", "Buses, volume and effects"), (Bottom::Debug, "Debugger", "Breakpoints, call stack, variables, the running game"), (Bottom::Git, "Source control", "Changes and commits")]); self.bottom = b; ui.add_space(4.0);
            match self.bottom {
                Bottom::Output => { let lines: Vec<String> = self.host.as_ref().and_then(|h| h.log.lock().ok().map(|l| l.iter().rev().take(300).rev().cloned().collect())).unwrap_or_default(); egui::ScrollArea::vertical().id_salt("eng_out").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| { for l in &lines { let c = if l.contains("ERROR") { Color32::from_rgb(230, 100, 90) } else if l.contains("WARNING") { Color32::from_rgb(232, 180, 80) } else { theme::BONE2 }; ui.label(egui::RichText::new(l).monospace().size(11.5).color(c)); } }); }
                Bottom::Tiles => self.tiles_panel(ui, acts),
                Bottom::Frames => self.frames_panel(ui, acts),
                Bottom::Audio => self.audio_panel(ui, acts),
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
                Bottom::Problems => {
                    ui.horizontal(|ui| { if theme::quiet_button(ui, "Check whole project", "Lint every script in the project").clicked() { acts.push(Act::CheckProject); } ui.label(egui::RichText::new("Open scripts update as you type.").color(theme::BONE3).size(11.5)); });
                    let mut rows: Vec<(PathBuf, Diag)> = vec![]; for f in &self.open_files { for d in &f.diags { rows.push((f.path.clone(), d.clone())); } } for (p, d) in &self.project_diags { if !self.open_files.iter().any(|f| &f.path == p) { rows.push((p.clone(), d.clone())); } }
                    rows.sort_by_key(|(p, d)| (d.warn, p.clone(), d.line));
                    egui::ScrollArea::vertical().id_salt("eng_problems").auto_shrink([false, false]).show(ui, |ui| { if rows.is_empty() { ui.label(egui::RichText::new("No problems.").color(theme::BONE3)); } for (p, d) in &rows { ui.horizontal(|ui| { ui.label(egui::RichText::new(if d.warn { "▲" } else { "●" }).color(if d.warn { Color32::from_rgb(232, 180, 80) } else { Color32::from_rgb(230, 90, 80) })); if ui.link(format!("{}:{}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), d.line + 1)).clicked() { acts.push(Act::OpenAt(p.clone(), d.line, d.col)); } ui.label(egui::RichText::new(&d.msg).size(12.0)); }); } });
                }
                Bottom::Git => {
                    let Some(proj) = self.project() else { return };
                    ui.columns(2, |cols| {
                        cols[0].label(egui::RichText::new(format!("{} changed file{}", self.git_changes.len(), if self.git_changes.len() == 1 { "" } else { "s" })).color(theme::BONE2));
                        egui::ScrollArea::vertical().id_salt("eng_git_changes").max_height(70.0).auto_shrink([false, false]).show(&mut cols[0], |ui| { for (c, f) in self.git_changes.iter().take(200) { ui.horizontal(|ui| { ui.label(egui::RichText::new(c.to_string()).monospace().color(match c { 'A' => Color32::from_rgb(130, 196, 100), 'D' => Color32::from_rgb(220, 90, 80), _ => Color32::from_rgb(232, 180, 80) })); if ui.link(egui::RichText::new(f).size(12.0)).clicked() { let p = proj.join(f); if p.is_file() { acts.push(Act::OpenFile(p)); } } }); } });
                        cols[0].add(egui::TextEdit::singleline(&mut self.git_msg).hint_text("Commit message").desired_width(f32::INFINITY));
                        cols[0].horizontal(|ui| { if theme::quiet_button(ui, "Suggest", "Write a message from the changes").clicked() { self.git_msg = crate::tabs::projects::core::suggest_message(&proj); } ui.add_enabled_ui(!self.git_changes.is_empty() && !self.git_msg.trim().is_empty(), |ui| { if theme::primary_button(ui, "", "Commit all", "Stage everything and commit").clicked() { match crate::tabs::projects::core::commit_all(&proj, self.git_msg.trim()) { Ok(h) => { notify(Level::Success, format!("Committed {h}")); self.git_msg.clear(); self.git_at = Instant::now() - Duration::from_secs(10); } Err(e) => notify(Level::Error, e) } } }); });
                        cols[1].label(egui::RichText::new("History").color(theme::BONE2));
                        egui::ScrollArea::vertical().id_salt("eng_git_log").auto_shrink([false, false]).show(&mut cols[1], |ui| { for r in &self.git_rows { ui.horizontal(|ui| { ui.label(egui::RichText::new(&r.hash).monospace().color(theme::EMBER_HI).size(11.5)); for n in &r.refs { ui.label(egui::RichText::new(n).size(10.5).color(theme::BONE3)); } ui.label(egui::RichText::new(&r.subject).size(12.0)); ui.label(egui::RichText::new(format!("{} · {}", r.author, r.when)).size(10.5).color(theme::BONE3)); }); } });
                    });
                }
                Bottom::Debug if self.paused.is_some() => {
                    let p = self.paused.clone().unwrap_or_default(); let mut sel_frame: Option<usize> = None;
                    ui.horizontal(|ui| { ui.label(egui::RichText::new(format!("Paused{}", if p.error.is_empty() { String::new() } else { format!(": {}", p.error) })).color(theme::EMBER_HI)); if theme::primary_button(ui, "", "Continue", "F5").clicked() { acts.push(Act::Debug("continue")); } if theme::quiet_button(ui, "Step into", "F11").clicked() { acts.push(Act::Debug("step")); } if theme::quiet_button(ui, "Step over", "F10").clicked() { acts.push(Act::Debug("next")); } if theme::quiet_button(ui, "Step out", "Shift+F11").clicked() { acts.push(Act::Debug("out")); } });
                    ui.columns(2, |cols| {
                        cols[0].label(egui::RichText::new("Call stack").color(theme::BONE2));
                        egui::ScrollArea::vertical().id_salt("eng_stack").auto_shrink([false, false]).show(&mut cols[0], |ui| { for (i, (file, line, func)) in p.frames.iter().enumerate() { if ui.selectable_label(i == p.frame_sel, egui::RichText::new(format!("{func}   {}:{line}", file.trim_start_matches("res://"))).monospace().size(11.5)).clicked() { sel_frame = Some(i); } } });
                        cols[1].label(egui::RichText::new("Variables").color(theme::BONE2));
                        egui::ScrollArea::vertical().id_salt("eng_vars").auto_shrink([false, false]).show(&mut cols[1], |ui| { for (title, kind) in [("Locals", 0), ("Members", 1), ("Globals", 2)] { let items: Vec<&(String, i64, String)> = p.vars.iter().filter(|v| v.1 == kind).collect(); if items.is_empty() { continue; } ui.label(egui::RichText::new(title).color(theme::EMBER_HI).size(11.5)); for (n, _, v) in items { ui.horizontal(|ui| { ui.add_sized([120.0, 16.0], egui::Label::new(egui::RichText::new(n).size(11.5).color(theme::BONE2)).truncate()); ui.label(egui::RichText::new(v).monospace().size(11.0)); }); } } });
                    });
                    if let Some(i) = sel_frame { acts.push(Act::Call("noop", Value::Null, Rk::Quiet)); if let Some(pp) = &mut self.paused { pp.frame_sel = i; } if let Some(f) = p.frames.get(i) { let (file, line) = (f.0.clone(), f.1); self.pending_locate = Some((file, line)); } if let Some(d) = &self.dbg { d.send("get_stack_frame_vars", vec![super::dbg::Var::Int(i as i64)]); } }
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
        let classes = self.classes.clone(); let sel_class = self.scene.as_ref().and_then(|s| find(&s.tree, &self.sel)).and_then(|n| n["c"].as_str()).unwrap_or("Node").to_string(); let mut settings_apply: Vec<(String, String)> = vec![]; let mut unsaved: Option<(String, u8)> = None; let mut rename_req: Option<(PathBuf, String, String, bool, Option<u32>)> = None; let mut goto_req: Option<u32> = None; let mut search_req: Option<String> = None;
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
            Some(Dlg::NewScript { dir, name, attach, kind }) => { egui::Window::new("New script").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                ui.add(egui::TextEdit::singleline(name).hint_text("script name").desired_width(280.0));
                ui.horizontal(|ui| { ui.radio_value(kind, 0, "GDScript"); ui.radio_value(kind, 1, "Ember, GDScript-like"); ui.radio_value(kind, 2, "Ember, C#-like"); });
                let ext = if *kind == 0 { "gd" } else { "kn" }; let stem = name.trim().trim_end_matches(".gd").trim_end_matches(".kn").to_string(); let file = format!("{stem}.{ext}"); let ok = !stem.is_empty() && !dir.join(&file).exists() && !dir.join(format!("{stem}.gd")).exists();
                if let Some((p, c)) = attach { ui.label(egui::RichText::new(format!("Will be attached to {} ({c})", if p == "." { "the root" } else { p })).color(theme::BONE3)); }
                if *kind > 0 { ui.label(egui::RichText::new("Ember scripts are compiled to a .gd file next to them when you save, so scenes and Godot use that file.").color(theme::BONE3).size(11.0)); }
                ui.horizontal(|ui| { ui.add_enabled_ui(ok, |ui| { if theme::primary_button(ui, "", "Create", "").clicked() {
                    let base = attach.as_ref().map(|a| a.1.clone()).unwrap_or_else(|| "Node".into()); let gd_text = format!("extends {base}\n\n\nfunc _ready() -> void:\n\tpass\n\n\nfunc _process(delta: float) -> void:\n\tpass\n");
                    let text = if *kind == 2 { crate::ember::convert(&gd_text, crate::ember::Style::Gd, &crate::ember::names::to_pascal(&stem)).unwrap_or(gd_text.clone()) } else { gd_text };
                    let path = dir.join(&file); if std::fs::write(&path, &text).is_ok() { let genp = if *kind == 0 { path.clone() } else { let st = crate::ember::detect(&text); if let Ok((g, _)) = crate::ember::compile(&text, st) { let _ = std::fs::write(path.with_extension("gd"), format!("{}\n# kiln-generated-from: {file}\n", g.trim_end())); } path.with_extension("gd") }; let res = res_path(&proj, &genp); if let Some((p, _)) = attach { acts.push(Act::Select(p.clone())); acts.push(Act::SetProp("script".into(), res)); } acts.push(Act::OpenFile(path)); acts.push(Act::RefreshFiles); } close = true; } }); if ui.button("Cancel").clicked() { close = true; } });
            }); }
            Some(Dlg::NewFolder { dir, name }) => { egui::Window::new("New folder").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { ui.add(egui::TextEdit::singleline(name).desired_width(240.0)); ui.horizontal(|ui| { if theme::primary_button(ui, "", "Create", "").clicked() && !name.trim().is_empty() { let _ = std::fs::create_dir_all(dir.join(name.trim())); acts.push(Act::RefreshFiles); close = true; } if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::RenameFile { path, name }) => { egui::Window::new("Rename").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { ui.add(egui::TextEdit::singleline(name).desired_width(260.0)); ui.label(egui::RichText::new("Scenes that use this file keep the old path: fix them by hand.").color(theme::BONE3).size(11.0)); ui.horizontal(|ui| { if theme::primary_button(ui, "", "Rename", "").clicked() && !name.trim().is_empty() { let to = path.with_file_name(name.trim()); if !to.exists() && std::fs::rename(&*path, &to).is_ok() { acts.push(Act::RefreshFiles); } else { notify(Level::Error, "Could not rename"); } close = true; } if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::DeleteFile(path)) => { egui::Window::new("Delete").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { ui.label(format!("Delete {} for good?", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())); ui.horizontal(|ui| { if ui.button("Delete").clicked() { let r = if path.is_dir() { std::fs::remove_dir_all(&*path) } else { std::fs::remove_file(&*path) }; if r.is_err() { notify(Level::Error, "Could not delete"); } acts.push(Act::RefreshFiles); close = true; } if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::Unsaved(target)) => { egui::Window::new("Unsaved changes").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { ui.label("The open scene has changes."); ui.horizontal(|ui| { if theme::primary_button(ui, "", "Save and open", "").clicked() { unsaved = Some((target.clone(), 1)); close = true; } if ui.button("Discard").clicked() { unsaved = Some((target.clone(), 2)); close = true; } if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::Refs(title, rows)) => { egui::Window::new(title.clone()).collapsible(false).anchor(anchor, [0.0, 0.0]).default_width(520.0).show(ctx, |ui| { egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| { if rows.is_empty() { ui.label("Nothing found."); } for (p, l, c, t) in rows.iter() { ui.horizontal(|ui| { if ui.link(format!("{}:{}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), l + 1)).clicked() { acts.push(Act::OpenAt(p.clone(), *l, *c)); close = true; } ui.label(egui::RichText::new(t).monospace().size(11.5)); }); } }); if ui.button("Close").clicked() { close = true; } }); }
            Some(Dlg::Rename { path, old, new, project, local_line }) => { egui::Window::new(format!("Rename {old}")).collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { let r = ui.add(egui::TextEdit::singleline(new).desired_width(260.0)); if !r.has_focus() && !r.lost_focus() { r.request_focus(); } if local_line.is_none() { ui.checkbox(project, "Also in the other scripts of the project (text match)"); } else { ui.label(egui::RichText::new("A local name: only this function changes.").color(theme::BONE3).size(11.5)); } let ok = !new.trim().is_empty() && *new != *old && new.chars().all(|c| c.is_alphanumeric() || c == '_'); ui.horizontal(|ui| { ui.add_enabled_ui(ok, |ui| { if theme::primary_button(ui, "", "Rename", "Enter").clicked() || (ok && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) { rename_req = Some((path.clone(), old.clone(), new.trim().to_string(), *project, *local_line)); close = true; } }); if ui.button("Cancel").clicked() { close = true; } }); }); }
            Some(Dlg::GotoLine(t)) => { egui::Window::new("Go to line").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { let r = ui.add(egui::TextEdit::singleline(t).desired_width(120.0)); if !r.has_focus() && !r.lost_focus() { r.request_focus(); } if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { if let Ok(n) = t.trim().parse::<u32>() { goto_req = Some(n.saturating_sub(1)); } close = true; } if ui.button("Cancel").clicked() { close = true; } }); }
            Some(Dlg::FindFiles { q, results }) => { egui::Window::new("Find in files").collapsible(false).anchor(anchor, [0.0, 0.0]).default_width(560.0).show(ctx, |ui| { let r = ui.add(egui::TextEdit::singleline(q).hint_text("Text to find in the project's scripts and scenes").desired_width(f32::INFINITY)); if !r.has_focus() && results.is_empty() && q.is_empty() { r.request_focus(); } if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !q.is_empty() { search_req = Some(q.clone()); }
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| { for (p, l, t) in results.iter() { ui.horizontal(|ui| { if ui.link(format!("{}:{}", p.strip_prefix(&proj).unwrap_or(p).to_string_lossy(), l + 1)).clicked() { acts.push(Act::OpenAt(p.clone(), *l, 0)); close = true; } ui.label(egui::RichText::new(t).monospace().size(11.5)); }); } }); if ui.button("Close").clicked() { close = true; } }); }
            Some(Dlg::Settings(rows)) => { egui::Window::new("Project settings").collapsible(false).anchor(anchor, [0.0, 0.0]).default_width(420.0).show(ctx, |ui| {
                for (k, label) in SETTINGS { if let Some(r) = rows.iter_mut().find(|r| r.0 == *k) { ui.horizontal(|ui| { ui.add_sized([130.0, 18.0], egui::Label::new(egui::RichText::new(*label).color(theme::BONE2))); let id = egui::Id::new(("setting", *k)); if let Some(t) = text_field(ui, id, &r.1, false) { r.1 = t.clone(); settings_apply.push((k.to_string(), t)); } }); } }
                ui.label(egui::RichText::new("Press Enter in a box to save it to project.godot. Renderer and stretch take effect the next time the project starts.").color(theme::BONE3).size(11.0)); if ui.button("Close").clicked() { close = true; }
            }); }
        }
        for (k, v) in settings_apply { acts.push(Act::Call("setting_set", json!([k, v]), Rk::Quiet)); }
        if let Some((t, mode)) = unsaved { match mode { 1 => { acts.push(Act::Call("save", json!([]), Rk::Saved(false))); acts.push(Act::Call("open", json!([t.clone()]), Rk::Open(t))); } 2 => { acts.push(Act::Call("open", json!([t.clone()]), Rk::Open(t))); } _ => { let mut p = t.split('|'); if let (Some(res), Some(cls), Some(nm)) = (p.next(), p.next(), p.next()) { if self.scene.as_ref().is_some_and(|s| s.dirty) { acts.push(Act::Call("save", json!([]), Rk::Saved(false))); } acts.push(Act::Call("new", json!([res, cls, nm]), Rk::Open(res.to_string()))); acts.push(Act::RefreshFiles); } } } }
        if let Some((p, old, new, project, local)) = rename_req { self.apply_rename(&p, &old, &new, project, local); }
        if let Some(l) = goto_req { if self.center > 0 { if let Some(f) = self.open_files.get_mut(self.center - 1) { f.goto = Some((l as usize, 0)); } } }
        if let Some(q) = search_req { let res = self.search_project(&q); if let Some(Dlg::FindFiles { results, .. }) = &mut self.dlg { *results = res; } }
        if close { self.dlg = None; }
        let _ = sel_class;
    }
}

impl Engine {
    fn apply_rename(&mut self, path: &Path, old: &str, new: &str, project: bool, local: Option<u32>) {
        let apply = |text: &str, style: crate::ember::Style, range: Option<(u32, u32)>| -> String { let mut refs = eide::references(text, style, old, range); refs.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1))); let mut lines: Vec<Vec<char>> = text.split('\n').map(|l| l.chars().collect()).collect(); for (l, c, n) in refs { if let Some(line) = lines.get_mut(l as usize) { let (c, n) = (c as usize, n as usize); if c + n <= line.len() { line.splice(c..c + n, new.chars()); } } } lines.into_iter().map(|l| l.into_iter().collect::<String>()).collect::<Vec<_>>().join("\n") };
        if let Some(f) = self.open_files.iter_mut().find(|f| f.path == path) { let st = Self::style_of(f); let range = local.and_then(|l| eide::function_range(&f.text, st, l)); f.text = apply(&f.text, st, range); }
        if project && local.is_none() { let rows = self.project_refs(old, path, crate::ember::Style::Gd); let mut files: Vec<PathBuf> = rows.into_iter().map(|r| r.0).collect(); files.sort(); files.dedup(); for p in files { if let Ok(t) = std::fs::read_to_string(&p) { let st = if p.extension().is_some_and(|x| x == "kn") { crate::ember::detect(&t) } else { crate::ember::Style::Gd }; let nt = apply(&t, st, None); if nt != t { if let Some(f) = self.open_files.iter_mut().find(|f| f.path == p) { f.text = nt.clone(); f.saved = nt.clone(); } let _ = std::fs::write(&p, nt); } } } }
        notify(Level::Success, format!("Renamed {old} to {new}"));
    }
    fn search_project(&self, q: &str) -> Vec<(PathBuf, u32, String)> {
        let Some(root) = self.project() else { return vec![] }; let mut files = vec![]; let ql = q.to_lowercase();
        fn walk(d: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { continue; } if p.is_dir() { walk(&p, out); } else if matches!(p.extension().and_then(|e| e.to_str()), Some("gd" | "kn" | "tscn" | "tres" | "gdshader" | "cfg" | "godot" | "json" | "md" | "txt")) { out.push(p); } } }
        walk(&root, &mut files); let mut out = vec![];
        for p in files { let Ok(t) = std::fs::read_to_string(&p) else { continue }; for (i, l) in t.lines().enumerate() { if l.to_lowercase().contains(&ql) { out.push((p.clone(), i as u32, l.trim().chars().take(140).collect())); if out.len() >= 400 { return out; } } } }
        out
    }
}

pub(super) fn subtree_matches(n: &Value, q: &str) -> bool {
    n["n"].as_str().is_some_and(|x| x.to_lowercase().contains(q)) || n["c"].as_str().is_some_and(|x| x.to_lowercase().contains(q)) || n["k"].as_array().is_some_and(|a| a.iter().any(|k| subtree_matches(k, q)))
}

pub(super) fn scenes_in(root: &Path) -> Vec<String> {
    fn walk(d: &Path, root: &Path, out: &mut Vec<String>) { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { continue; } if p.is_dir() { walk(&p, root, out); } else if p.extension().is_some_and(|x| x == "tscn") && out.len() < 2000 { out.push(res_path(root, &p)); } } }
    let mut v = vec![]; walk(root, root, &mut v); v.sort(); v
}
