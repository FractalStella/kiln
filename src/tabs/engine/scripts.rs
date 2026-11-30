use super::kind_glyphs;
use super::kinds::{self, Glyph};
use super::traits_card::card;
use super::*;
use eframe::egui::{vec2, Align2, FontId, Rect, RichText, Stroke, StrokeKind};

pub const LANGUAGES: [(u8, &str, &str); 3] = [
    (2, "Ember, C#-style", "Class and brace syntax. Compiles for every export platform."),
    (1, "Ember, GDScript-style", "Indentation-based syntax. Compiles for every export platform."),
    (0, "GDScript", "The engine's native scripting language."),
];

pub const SHARP: u8 = 3;

pub const TEMPLATES: [(&str, &str); 5] = [
    ("Empty", "Just the class"),
    ("Every frame", "Runs when the node is ready and on every frame"),
    ("Input", "Reacts to a button press"),
    ("Movement", "Moves the node with the arrow keys or a gamepad"),
    ("Timer and signal", "Waits, then emits a signal"),
];

pub fn gd_template(base: &str, template: u8) -> String {
    let two_d: bool = kinds::family(base) == kinds::Family::TwoD || base == "CharacterBody2D";
    let three_d: bool = kinds::family(base) == kinds::Family::ThreeD || base == "CharacterBody3D";
    match template {
        1 => format!("extends {base}\n\n\nfunc _ready() -> void:\n\tpass\n\n\nfunc _process(delta: float) -> void:\n\tpass\n"),
        2 => format!("extends {base}\n\n\nfunc _process(delta: float) -> void:\n\tif Input.is_action_just_pressed(\"ui_accept\"):\n\t\tprint(\"pressed\")\n"),
        3 => {
            if base == "CharacterBody2D" {
                "extends CharacterBody2D\n\n@export var speed: float = 220.0\n\n\nfunc _physics_process(delta: float) -> void:\n\tvar direction: Vector2 = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")\n\tvelocity = direction * speed\n\tmove_and_slide()\n".to_string()
            } else if base == "CharacterBody3D" {
                "extends CharacterBody3D\n\n@export var speed: float = 4.0\n\n\nfunc _physics_process(delta: float) -> void:\n\tvar direction: Vector2 = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")\n\tvelocity = Vector3(direction.x, 0.0, direction.y) * speed\n\tmove_and_slide()\n".to_string()
            } else if two_d {
                format!("extends {base}\n\n@export var speed: float = 220.0\n\n\nfunc _process(delta: float) -> void:\n\tvar direction: Vector2 = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")\n\tposition += direction * speed * delta\n")
            } else if three_d {
                format!("extends {base}\n\n@export var speed: float = 4.0\n\n\nfunc _process(delta: float) -> void:\n\tvar direction: Vector2 = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")\n\tposition += Vector3(direction.x, 0.0, direction.y) * speed * delta\n")
            } else {
                format!("extends {base}\n\n\nfunc _process(delta: float) -> void:\n\tpass\n")
            }
        }
        4 => format!("extends {base}\n\nsignal finished\n\n@export var wait_time: float = 1.0\n\n\nfunc _ready() -> void:\n\tawait get_tree().create_timer(wait_time).timeout\n\tfinished.emit()\n"),
        _ => format!("extends {base}\n"),
    }
}

pub fn script_text(base: &str, template: u8, kind: u8, class_hint: &str) -> String {
    let gd: String = gd_template(base, template);
    if kind == 2 {
        crate::ember::convert(&gd, crate::ember::Style::Gd, class_hint).unwrap_or(gd)
    } else {
        gd
    }
}

pub fn safe_stem(name: &str) -> String {
    let stem: String = name.trim().trim_end_matches(".gd").trim_end_matches(".kn").chars().map(|letter| if letter.is_alphanumeric() || letter == '_' { letter } else { '_' }).collect();
    stem.trim_matches('_').to_string()
}

pub fn uid_text(id: u64) -> String {
    const DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxy012345678";
    let mut left: u64 = id & 0x7FFF_FFFF_FFFF_FFFF;
    let mut reversed: Vec<char> = vec![];
    loop {
        reversed.push(DIGITS[(left % DIGITS.len() as u64) as usize] as char);
        left /= DIGITS.len() as u64;
        if left == 0 {
            break;
        }
    }
    format!("uid://{}", reversed.into_iter().rev().collect::<String>())
}

pub fn ensure_uid(path: &Path) {
    if !path.extension().is_some_and(|extension| extension == "gd" || extension == "gdshader") {
        return;
    }
    let sidecar: PathBuf = PathBuf::from(format!("{}.uid", path.display()));
    let mut bytes: [u8; 8] = [0; 8];
    if sidecar.exists() || getrandom::fill(&mut bytes).is_err() {
        return;
    }
    let _ = std::fs::write(sidecar, format!("{}\n", uid_text(u64::from_le_bytes(bytes))));
}

pub fn create_script(dir: &Path, name: &str, kind: u8, template: u8, base: &str) -> Result<(PathBuf, PathBuf), String> {
    let stem: String = safe_stem(name);
    if stem.is_empty() {
        return Err("Enter a script name".into());
    }
    let extension: &str = if kind == 0 { "gd" } else { "kn" };
    let source: PathBuf = dir.join(format!("{stem}.{extension}"));
    if source.exists() || dir.join(format!("{stem}.gd")).exists() {
        return Err("A script with that name already exists".into());
    }
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let text: String = script_text(base, template, kind, &crate::ember::names::to_pascal(&stem));
    std::fs::write(&source, &text).map_err(|error| error.to_string())?;
    if kind == 0 {
        ensure_uid(&source);
        return Ok((source.clone(), source));
    }
    let runtime: PathBuf = write_runtime(&source, &text)?;
    Ok((source, runtime))
}

fn write_runtime(source: &Path, text: &str) -> Result<PathBuf, String> {
    let style: crate::ember::Style = crate::ember::detect(text);
    let (generated, _) = crate::ember::compile(text, style).map_err(|diag| format!("{diag:?}"))?;
    let file: String = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let runtime: PathBuf = source.with_extension("gd");
    std::fs::write(&runtime, format!("{}\n# kiln-generated-from: {file}\n", generated.trim_end())).map_err(|error| error.to_string())?;
    ensure_uid(&runtime);
    Ok(runtime)
}

pub fn runtime_for(source: &Path) -> Result<PathBuf, String> {
    if source.extension().is_some_and(|extension| extension == "kn") {
        let runtime: PathBuf = source.with_extension("gd");
        if !runtime.exists() {
            let text: String = std::fs::read_to_string(source).map_err(|error| error.to_string())?;
            return write_runtime(source, &text);
        }
        return Ok(runtime);
    }
    Ok(source.to_path_buf())
}

pub fn source_for(runtime: &Path) -> PathBuf {
    let ember: PathBuf = runtime.with_extension("kn");
    if runtime.extension().is_some_and(|extension| extension == "gd") && ember.exists() {
        ember
    } else {
        runtime.to_path_buf()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScriptEntry {
    pub path: PathBuf,
    pub ember: bool,
}

pub fn script_entries(files: &[(PathBuf, usize, bool)]) -> Vec<ScriptEntry> {
    let mut out: Vec<ScriptEntry> = files
        .iter()
        .filter(|(_, _, is_dir)| !*is_dir)
        .filter_map(|(path, _, _)| {
            let extension: &str = path.extension().and_then(|e| e.to_str())?;
            match extension {
                "kn" => Some(ScriptEntry { path: path.clone(), ember: true }),
                "cs" if !path.components().any(|part| part.as_os_str() == ".godot") => Some(ScriptEntry { path: path.clone(), ember: false }),
                "gd" if !path.with_extension("kn").exists() => Some(ScriptEntry { path: path.clone(), ember: false }),
                _ => None,
            }
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

pub fn language_label(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) { Some("kn") => "Ember", Some("cs") => "C#", _ => "GDScript" }
}

pub(super) fn new_script_window(ctx: &egui::Context, dir: &Path, name: &mut String, attach: &mut Option<(String, String)>, kind: &mut u8, template: &mut u8, project: &Path, acts: &mut Vec<Act>) -> bool {
    let mut close: bool = false;
    egui::Window::new("Add a script").collapsible(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).default_width(560.0).show(ctx, |ui| { theme::dialog_look(ui); ui.set_width(560.0f32.min(ctx.content_rect().width() - 60.0));
        ui.label(RichText::new("Name").color(theme::BONE3).size(11.5));
        let name_box = ui.add(egui::TextEdit::singleline(name).hint_text("mover").desired_width(f32::INFINITY));
        theme::autofocus(&name_box);
        ui.add_space(theme::GAP);
        ui.label(RichText::new("Language").color(theme::BONE3).size(11.5));
        let sharp_ready = crate::csharp::setup().is_some_and(|s| s.ready());
        let mut languages: Vec<(u8, &str, &str)> = LANGUAGES.to_vec();
        if sharp_ready { languages.push((SHARP, "C#", "Real C#, with completion and error checking as you type. Desktop only: C# games cannot be exported to the web.")); }
        else if *kind == SHARP { *kind = LANGUAGES[0].0; }
        let items: Vec<crate::forge_ui::Brick> = languages.iter().map(|(_, label, blurb)| crate::forge_ui::Brick { title: label, tagline: "", icon: "text", glaze: theme::EMBER, tip_title: label, tip_body: blurb }).collect();
        let current: Option<usize> = languages.iter().position(|(value, _, _)| value == kind);
        if let Some(i) = crate::forge_ui::bricks(ui, 190.0, &items, current) { *kind = languages[i].0; }
        if *kind == SHARP && !matches!(*template, 0 | 1 | 3) { *template = 1; }
        if let Some(i) = current { ui.label(RichText::new(languages[i].2).color(theme::BONE3).size(11.5)); }
        ui.add_space(6.0);
        ui.label(RichText::new("Start from").color(theme::BONE3).size(11.5));
        ui.horizontal_wrapped(|ui| {
            for (index, (label, blurb)) in TEMPLATES.iter().enumerate() {
                if *kind == SHARP && !matches!(index, 0 | 1 | 3) { continue; }
                ui.selectable_value(template, index as u8, *label).on_hover_text(*blurb);
            }
        });
        ui.label(RichText::new(TEMPLATES[(*template as usize).min(TEMPLATES.len() - 1)].1).color(theme::BONE3).size(11.5));
        {
            let base: &str = attach.as_ref().map_or("Node", |entry| entry.1.as_str());
            let shown: String = if *kind == SHARP { let class = crate::csharp::identifier(name); super::csharp_ui::preview(if name.trim().is_empty() { "Mover" } else { &class }, base, *template) } else { let stem = safe_stem(name); script_text(base, *template, *kind, &crate::ember::names::to_pascal(if stem.is_empty() { "mover" } else { &stem })) };
            ui.add_space(4.0);
            ui.label(RichText::new("What you get").color(theme::BONE3).size(11.5));
            egui::Frame::NONE.fill(theme::INK0).stroke(egui::Stroke::new(1.0, theme::INK3)).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                egui::ScrollArea::both().id_salt("script_preview").max_height(190.0).min_scrolled_height(190.0).auto_shrink([false, false]).show(ui, |ui| { ui.add(egui::Label::new(RichText::new(shown.trim_end()).monospace().size(11.5).color(theme::BONE2)).extend()); });
            });
            if *kind == SHARP { ui.add(egui::Label::new(RichText::new("\"partial\" has to stay: Godot writes the other half of the class itself, for signals and exported values. Without it the game does not build.").color(theme::BONE3).size(11.5)).wrap()); }
        }
        let stem: String = safe_stem(name);
        let extension: &str = if *kind == SHARP { "cs" } else if *kind == 0 { "gd" } else { "kn" };
        let stem: String = if *kind == SHARP && !stem.is_empty() { crate::csharp::identifier(name) } else { stem };
        let relative: String = dir.strip_prefix(project).unwrap_or(dir).join(format!("{stem}.{extension}")).to_string_lossy().into_owned();
        let clash: bool = !stem.is_empty() && (dir.join(format!("{stem}.{extension}")).exists() || dir.join(format!("{stem}.gd")).exists());
        ui.add_space(4.0);
        ui.label(RichText::new(if stem.is_empty() { "Saved in the project.".to_string() } else { format!("It will be saved as {relative}") }).color(theme::BONE3).size(11.5));
        let mut loose = false;
        if let Some((part, class)) = attach.as_ref() {
            ui.horizontal_wrapped(|ui| { ui.label(RichText::new(format!("It will be attached to {} ({})", if part == "." { "the scene root" } else { part.as_str() }, kinds::label(class))).color(theme::EMBER_HI).size(11.5)); if ui.small_button("Don't attach").clicked() { loose = true; } });
        }
        if clash {
            ui.label(RichText::new("A script with that name already exists.").color(crate::theme::DANGER));
        }
        if loose { *attach = None; }
        ui.add_space(8.0);
        let enter: bool = theme::enter_ctx(ctx) && !stem.is_empty() && !clash;
        if theme::esc_pressed(ctx) { close = true; }
        theme::row(ui, |ui| {
            ui.add_enabled_ui(!stem.is_empty() && !clash, |ui| {
                if theme::primary_button(ui, "", "Create", "Create the file and open it (Enter)").clicked() || enter {
                    let base: String = attach.as_ref().map(|entry| entry.1.clone()).unwrap_or_else(|| "Node".into());
                    let made = if *kind == SHARP { super::csharp_ui::add_script(project, dir, name, *template, &base).map(|source| (source.clone(), source)) } else { create_script(dir, name, *kind, *template, &base) };
                    match made {
                        Ok((source, runtime)) => {
                            if let Some((part, _)) = attach.as_ref() {
                                acts.push(Act::Select(part.clone()));
                                acts.push(Act::SetProp("script".into(), res_path(project, &runtime)));
                            }
                            acts.push(Act::Created(vec![source.clone(), runtime.clone()]));
                            acts.push(Act::OpenFile(source));
                            acts.push(Act::RefreshFiles);
                            close = true;
                        }
                        Err(error) => notify(Level::Error, error),
                    }
                }
            });
            if ui.button("Cancel").clicked() {
                close = true;
            }
        });
    });
    close
}

impl Engine {
    pub(super) fn scripts_dir(&self) -> PathBuf {
        self.project().map(|project| project.join("scripts")).unwrap_or_default()
    }

    pub(super) fn open_new_script(&mut self, attach: Option<(String, String)>) {
        let attach = attach.or_else(|| { if self.sel.is_empty() || self.sel == "." { return None; } let free = self.props.iter().any(|p| p.n == "script" && p.cat.is_empty() && p.group.is_empty() && p.rp.is_empty()); free.then(|| self.selected_part_attach()) });
        let stem: String = attach.as_ref().map(|entry| if entry.0 == "." { "main".to_string() } else { entry.0.rsplit('/').next().unwrap_or("script").to_lowercase().replace(' ', "_") }).unwrap_or_else(|| "new_script".into());
        let template: u8 = if attach.is_some() { 1 } else { 0 };
        self.dlg = Some(Dlg::NewScript { dir: self.scripts_dir(), name: stem, attach, kind: 2, template });
    }

    pub(super) fn selected_part_attach(&self) -> (String, String) {
        (if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() }, if self.props_cls.is_empty() { "Node".to_string() } else { self.props_cls.clone() })
    }

    pub(super) fn script_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(item) = self.props.iter().find(|entry| entry.n == "script" && entry.cat.is_empty() && entry.group.is_empty()) else { return };
        let project: PathBuf = self.project().unwrap_or_default();
        let (part, class): (String, String) = self.selected_part_attach();
        card(ui, "Script", Glyph::Script, |ui| {
            if item.rp.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    if theme::primary_button(ui, "", "+ New script", "Create a script and attach it to this node").clicked() {
                        acts.push(Act::NewScript(Some((part.clone(), class.clone()))));
                    }
                    self.attach_menu(ui, acts, &project);
                });
                return;
            }
            let runtime: PathBuf = project.join(item.rp.trim_start_matches("res://"));
            let source: PathBuf = source_for(&runtime);
            let file: String = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            theme::row(ui, |ui| {
                ui.label(RichText::new(file).strong().color(theme::BONE));
                ui.label(RichText::new(language_label(&source)).size(11.0).color(theme::EMBER_HI));
            });
            ui.add(egui::Label::new(RichText::new(item.rp.clone()).size(10.5).color(theme::BONE3)).truncate());
            ui.horizontal_wrapped(|ui| {
                if theme::primary_button(ui, "", "Edit", "Open the script in the editor").clicked() {
                    acts.push(Act::OpenFile(source.clone()));
                }
                self.attach_menu(ui, acts, &project);
                if ui.button("Detach").on_hover_text("Remove the script from this node (the file is kept)").clicked() {
                    acts.push(Act::SetProp("script".into(), String::new()));
                }
            });
        });
    }

    fn attach_menu(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, project: &Path) {
        let entries: Vec<ScriptEntry> = script_entries(&self.files);
        ui.menu_button("Attach existing", |ui| {
            if entries.is_empty() {
                crate::forge_ui::empty(ui, "text", "No scripts in the project yet", "");
            }
            egui::ScrollArea::vertical().max_height(260.0).min_scrolled_height(240.0).show(ui, |ui| {
                for entry in &entries {
                    let relative: String = entry.path.strip_prefix(project).unwrap_or(&entry.path).to_string_lossy().into_owned();
                    if ui.button(format!("{relative}   {}", language_label(&entry.path))).clicked() {
                        match runtime_for(&entry.path) {
                            Ok(runtime) => acts.push(Act::SetProp("script".into(), res_path(project, &runtime))),
                            Err(error) => notify(Level::Error, error),
                        }
                        ui.close();
                    }
                }
            });
        });
    }

    pub(super) fn code_welcome(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        crate::wallpaper::draw_here(ui, ui.max_rect());
        egui::Frame::NONE.inner_margin(egui::Margin::same(28)).show(ui, |ui| {
            ui.label(RichText::new("Scripts").size(26.0).strong().color(theme::BONE));
            ui.add_space(14.0);
            for (kind, label, blurb) in LANGUAGES {
                let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(ui.available_width().min(560.0), 62.0), egui::Sense::click());
                let painter: egui::Painter = ui.painter().clone();
                painter.rect_filled(rect, 10.0, if response.hovered() { theme::INK3 } else { theme::INK2 });
                painter.rect_stroke(rect, 10.0, Stroke::new(1.0, if response.hovered() { theme::EMBER_DIM } else { theme::INK3 }), StrokeKind::Inside);
                kind_glyphs::paint(&painter, rect.left_center() + vec2(28.0, 0.0), Glyph::Script, theme::EMBER_HI);
                painter.text(rect.left_center() + vec2(56.0, -9.0), Align2::LEFT_CENTER, format!("New {label} script"), FontId::proportional(14.5), theme::BONE);
                painter.text(rect.left_center() + vec2(56.0, 11.0), Align2::LEFT_CENTER, blurb, FontId::proportional(11.5), theme::BONE3);
                if response.clicked() {
                    self.dlg = Some(Dlg::NewScript { dir: self.scripts_dir(), name: "new_script".into(), attach: None, kind, template: 0 });
                }
                ui.add_space(6.0);
            }
            ui.add_space(10.0);
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Select a node, then use Script in Traits.");
            if theme::primary_button(ui, "", "Go to the Stage", "Back to the Stage").clicked() {
                self.xf.station = forge::Station::Stage;
            }
        });
        let _ = acts;
    }

    pub(super) fn code_files(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let project: PathBuf = self.project().unwrap_or_default();
        let entries: Vec<ScriptEntry> = script_entries(&self.files);
        let selected: Option<PathBuf> = self.open_files.get(self.center.saturating_sub(1)).map(|file| file.path.clone());
        let (part, class): (String, String) = self.selected_part_attach();
        let has_part: bool = !self.sel.is_empty() && self.scene.is_some();
        egui::Panel::left("code_files").default_size(270.0).size_range(200.0..=480.0).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::section(ui, "Scripts");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::primary_button(ui, "", "+ New", "Write a new script").clicked() {
                            acts.push(Act::NewScript(None));
                        }
                    });
                });
                ui.add(egui::TextEdit::singleline(&mut self.xf.x.code_q).hint_text("Find a script").desired_width(f32::INFINITY));
                let needle: String = self.xf.x.code_q.to_lowercase();
                if entries.is_empty() {
                    ui.add_space(10.0);
                    crate::forge_ui::empty(ui, "text", "No scripts yet", "");
                }
                egui::ScrollArea::vertical().id_salt("code_files_scroll").auto_shrink([false, false]).show(ui, |ui| {
                    for entry in entries.iter().filter(|entry| needle.is_empty() || entry.path.to_string_lossy().to_lowercase().contains(&needle)) {
                        let relative: String = entry.path.strip_prefix(&project).unwrap_or(&entry.path).to_string_lossy().into_owned();
                        let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), egui::Sense::click());
                        let painter: egui::Painter = ui.painter().clone();
                        let active: bool = selected.as_ref() == Some(&entry.path);
                        painter.rect_filled(rect, 6.0, if active { theme::INK3 } else if response.hovered() { theme::INK2 } else { theme::INK1 });
                        if active {
                            painter.rect_stroke(rect, 6.0, Stroke::new(1.0, theme::EMBER_DIM), StrokeKind::Inside);
                        }
                        kind_glyphs::paint(&painter, rect.left_center() + vec2(16.0, 0.0), Glyph::Script, super::file_kinds::tint(&entry.path));
                        painter.rect_filled(Rect::from_min_size(rect.left_top() + vec2(1.0, 4.0), vec2(3.0, rect.height() - 8.0)), 1.0, super::file_kinds::tint(&entry.path));
                        let badge: String = language_label(&entry.path).to_string();
                        let badge_font: FontId = FontId::proportional(10.0);
                        let badge_w: f32 = painter.layout_no_wrap(badge.clone(), badge_font.clone(), theme::BONE3).size().x;
                        let name_font: FontId = FontId::proportional(12.0);
                        let max_w: f32 = (rect.width() - 36.0 - badge_w - 20.0).max(40.0);
                        let (folder_part, file_part): (String, String) = match relative.rsplit_once('/') { Some((d, f)) => (d.to_string(), f.to_string()), None => (String::new(), relative.clone()) };
                        let name: String = theme::elide(&painter, &file_part, &name_font, max_w, true);
                        if folder_part.is_empty() { painter.text(rect.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, name, name_font, theme::BONE); }
                        else {
                            let small: FontId = FontId::proportional(10.0);
                            let folder_text: String = theme::elide(&painter, &folder_part, &small, max_w, true);
                            painter.text(rect.left_center() + vec2(36.0, -6.0), Align2::LEFT_CENTER, name, name_font, theme::BONE);
                            painter.text(rect.left_center() + vec2(36.0, 8.0), Align2::LEFT_CENTER, folder_text, small, theme::BONE3);
                        }
                        painter.text(rect.right_center() + vec2(-8.0, 0.0), Align2::RIGHT_CENTER, badge, badge_font, theme::BONE3);
                        if response.clicked() || response.secondary_clicked() { self.files_pick(&entry.path); }
                        if response.clicked() {
                            acts.push(Act::OpenFile(entry.path.clone()));
                        }
                        let response = response.on_hover_ui(|ui| super::file_kinds::hover_preview(ui, &entry.path));
                        response.context_menu(|ui| {
                            if ui.button("Open").clicked() {
                                acts.push(Act::OpenFile(entry.path.clone()));
                                ui.close();
                            }
                            if ui.add_enabled(has_part, egui::Button::new("Attach to the selected node")).on_disabled_hover_text("Select a node in the scene first").clicked() {
                                match runtime_for(&entry.path) {
                                    Ok(runtime) => acts.push(Act::SetProp("script".into(), res_path(&project, &runtime))),
                                    Err(error) => notify(Level::Error, error),
                                }
                                ui.close();
                            }
                            if ui.button("Rename...").clicked() {
                                acts.push(Act::Dlg(Dlg::RenameFile { path: entry.path.clone(), name: entry.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }));
                                ui.close();
                            }
                            if ui.button("Find where it is used").clicked() {
                                acts.push(Act::FindUses(res_path(&project, &runtime_for(&entry.path).unwrap_or_else(|_| entry.path.clone()))));
                                ui.close();
                            }
                            if ui.button(eframe::egui::RichText::new("Delete...").color(crate::theme::DANGER)).clicked() {
                                acts.push(Act::Dlg(Dlg::DeleteFile(entry.path.clone())));
                                ui.close();
                            }
                        });
                    }
                });
                let _ = (&part, &class);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(label: &str) -> PathBuf {
        let dir: PathBuf = std::env::temp_dir().join(format!("kiln-scripts-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn names_become_script_stems() {
        assert_eq!(safe_stem(" Player Mover.kn "), "Player_Mover");
        assert_eq!(safe_stem("???"), "");
    }

    #[test]
    fn every_template_compiles_in_every_language() {
        for base in ["Node", "Node2D", "Node3D", "CharacterBody2D", "CharacterBody3D", "Sprite2D", "Control"] {
            for template in 0..TEMPLATES.len() as u8 {
                let gd: String = gd_template(base, template);
                assert!(gd.starts_with(&format!("extends {}", if base == "Node" { "Node" } else { base })), "{base} {template}");
                crate::ember::compile(&gd, crate::ember::Style::Gd).unwrap_or_else(|diag| panic!("{base} template {template} does not compile: {diag:?}"));
                for kind in [1_u8, 2] {
                    let text: String = script_text(base, template, kind, "Thing");
                    let style: crate::ember::Style = crate::ember::detect(&text);
                    crate::ember::compile(&text, style).unwrap_or_else(|diag| panic!("{base} template {template} kind {kind}: {diag:?}"));
                }
            }
        }
    }

    #[test]
    fn braced_light_script_compiles_to_lifecycle_functions() {
        let source: &str = "public partial class Sun : DirectionalLight3D {\n    int myApple;\n    public void _Ready() { myApple = 1; }\n    public void _Process(float delta) { print(myApple); }\n}\n";
        let style: crate::ember::Style = crate::ember::detect(source);
        let (gd, _lines): (String, Vec<u32>) = crate::ember::compile(source, style).unwrap_or_else(|diag| panic!("{diag:?}"));
        assert!(gd.contains("extends DirectionalLight3D"), "{gd}");
        assert!(gd.contains("func _ready()"), "{gd}");
        assert!(gd.contains("func _process(delta: float)"), "{gd}");
        assert!(gd.contains("print(my_apple)") || gd.contains("print(myApple)"), "{gd}");
    }

    #[test]
    fn creating_scripts_writes_source_and_runtime() {
        let dir: PathBuf = temp("create").join("scripts");
        for (kind, name) in [(0_u8, "plain"), (1, "light"), (2, "braces")] {
            let (source, runtime) = create_script(&dir, name, kind, 1, "Node2D").unwrap();
            assert!(source.is_file() && runtime.is_file(), "{name}");
            assert_eq!(source.extension().unwrap() == "gd", kind == 0);
            assert_eq!(runtime.extension().unwrap(), "gd");
            if kind > 0 {
                assert!(std::fs::read_to_string(&runtime).unwrap().contains("kiln-generated-from"));
            }
        }
        assert!(create_script(&dir, "plain", 0, 0, "Node").is_err());
        assert!(create_script(&dir, "braces", 0, 0, "Node").is_err());
        assert!(create_script(&dir, "  ", 0, 0, "Node").is_err());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn the_runtime_file_follows_the_ember_source() {
        let dir: PathBuf = temp("runtime");
        let (source, runtime) = create_script(&dir, "thing", 2, 0, "Node").unwrap();
        assert_eq!(runtime_for(&source).unwrap(), runtime);
        assert_eq!(source_for(&runtime), source);
        std::fs::remove_file(&runtime).unwrap();
        assert!(runtime_for(&source).unwrap().is_file());
        let plain: PathBuf = dir.join("plain.gd");
        std::fs::write(&plain, "extends Node\n").unwrap();
        assert_eq!(source_for(&plain), plain);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn generated_files_are_hidden_from_the_list() {
        let dir: PathBuf = temp("list");
        create_script(&dir, "a", 2, 0, "Node").unwrap();
        create_script(&dir, "b", 0, 0, "Node").unwrap();
        let files: Vec<(PathBuf, usize, bool)> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| (entry.path(), 0, false)).collect();
        let entries: Vec<ScriptEntry> = script_entries(&files);
        assert_eq!(entries.len(), 2);
        assert!(entries[0].ember && entries[0].path.extension().unwrap() == "kn");
        assert!(!entries[1].ember);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
