use super::kind_glyphs;
use super::kinds::{self, Glyph};
use super::traits_card::card;
use super::*;
use eframe::egui::{Align2, FontId, Rect, RichText, Stroke, StrokeKind, vec2};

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
        1 => format!("extends {base}\n\n\nfunc _ready() -> void:\n\tpass\n\n\nfunc _process(_delta: float) -> void:\n\tpass\n"),
        2 => format!(
            "extends {base}\n\n\nfunc _process(_delta: float) -> void:\n\tif Input.is_action_just_pressed(\"ui_accept\"):\n\t\tprint(\"pressed\")\n"
        ),
        3 => {
            if base == "CharacterBody2D" {
                "extends CharacterBody2D\n\n@export var speed: float = 220.0\n\n\nfunc _physics_process(_delta: float) -> void:\n\tvar direction: Vector2 = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")\n\tvelocity = direction * speed\n\tmove_and_slide()\n".to_string()
            } else if base == "CharacterBody3D" {
                "extends CharacterBody3D\n\n@export var speed: float = 4.0\n@export var jump_velocity: float = 4.5\n\n\nfunc _physics_process(delta: float) -> void:\n\tif not is_on_floor():\n\t\tvelocity += get_gravity() * delta\n\tif Input.is_action_just_pressed(\"ui_accept\") and is_on_floor():\n\t\tvelocity.y = jump_velocity\n\tvar input_dir: Vector2 = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")\n\tvar direction: Vector3 = (transform.basis * Vector3(input_dir.x, 0.0, input_dir.y)).normalized()\n\tvelocity.x = direction.x * speed\n\tvelocity.z = direction.z * speed\n\tmove_and_slide()\n".to_string()
            } else if two_d {
                format!(
                    "extends {base}\n\n@export var speed: float = 220.0\n\n\nfunc _process(delta: float) -> void:\n\tvar direction: Vector2 = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")\n\tposition += direction * speed * delta\n"
                )
            } else if three_d {
                format!(
                    "extends {base}\n\n@export var speed: float = 4.0\n\n\nfunc _process(delta: float) -> void:\n\tvar direction: Vector2 = Input.get_vector(\"ui_left\", \"ui_right\", \"ui_up\", \"ui_down\")\n\tposition += Vector3(direction.x, 0.0, direction.y) * speed * delta\n"
                )
            } else {
                format!("extends {base}\n\n\nfunc _process(_delta: float) -> void:\n\tpass\n")
            }
        }
        4 => format!(
            "extends {base}\n\nsignal finished\n\n@export var wait_time: float = 1.0\n\n\nfunc _ready() -> void:\n\tawait get_tree().create_timer(wait_time).timeout\n\tfinished.emit()\n"
        ),
        _ => format!("extends {base}\n"),
    }
}

pub fn script_text(base: &str, template: u8, kind: u8, class_hint: &str) -> String {
    let gd: String = gd_template(base, template);
    if kind == 2 { crate::ember::convert(&gd, crate::ember::Style::Gd, class_hint).unwrap_or(gd) } else { gd }
}

pub fn safe_stem(name: &str) -> String {
    let stem: String = name
        .trim()
        .trim_end_matches(".gd")
        .trim_end_matches(".kn")
        .chars()
        .map(|letter| if letter.is_alphanumeric() || letter == '_' { letter } else { '_' })
        .collect();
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

pub fn create_script(dir: &Path, name: &str, kind: u8, template: u8, base: &str) -> anyhow::Result<(PathBuf, PathBuf)> {
    let stem: String = safe_stem(name);
    if stem.is_empty() {
        return Err(anyhow::anyhow!("Enter a script name"));
    }
    let extension: &str = if kind == 0 { "gd" } else { "kn" };
    let source: PathBuf = dir.join(format!("{stem}.{extension}"));
    if source.exists() || dir.join(format!("{stem}.gd")).exists() {
        return Err(anyhow::anyhow!("A script with that name already exists"));
    }
    std::fs::create_dir_all(dir)?;
    let text: String = script_text(base, template, kind, &crate::ember::names::to_pascal(&stem));
    std::fs::write(&source, &text)?;
    if kind == 0 {
        ensure_uid(&source);
        return Ok((source.clone(), source));
    }
    let runtime: PathBuf = write_runtime(&source, &text)?;
    Ok((source, runtime))
}

fn write_runtime(source: &Path, text: &str) -> anyhow::Result<PathBuf> {
    let style: crate::ember::Style = crate::ember::detect(text);
    let (generated, _) = crate::ember::compile(text, style).map_err(|diag| anyhow::anyhow!("{diag:?}"))?;
    let file: String = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let runtime: PathBuf = source.with_extension("gd");
    std::fs::write(&runtime, format!("{}\n# kiln-generated-from: {file}\n", generated.trim_end()))?;
    ensure_uid(&runtime);
    Ok(runtime)
}

pub fn runtime_for(source: &Path) -> anyhow::Result<PathBuf> {
    if source.extension().is_some_and(|extension| extension == "kn") {
        let runtime: PathBuf = source.with_extension("gd");
        if !runtime.exists() {
            let text: String = std::fs::read_to_string(source)?;
            return write_runtime(source, &text);
        }
        return Ok(runtime);
    }
    Ok(source.to_path_buf())
}

pub fn source_for(runtime: &Path) -> PathBuf {
    let ember: PathBuf = runtime.with_extension("kn");
    if runtime.extension().is_some_and(|extension| extension == "gd") && ember.exists() { ember } else { runtime.to_path_buf() }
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
                "cs" if !path.components().any(|part| part.as_os_str() == ".godot") => {
                    Some(ScriptEntry { path: path.clone(), ember: false })
                }
                "gd" if !path.with_extension("kn").exists() => Some(ScriptEntry { path: path.clone(), ember: false }),
                _ => None,
            }
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

pub fn is_addon(project: &Path, path: &Path) -> bool {
    path.strip_prefix(project).unwrap_or(path).components().next().is_some_and(|c| c.as_os_str() == "addons")
}

pub fn user_scripts(project: &Path, entries: Vec<ScriptEntry>, with_addons: bool) -> Vec<ScriptEntry> {
    if with_addons { entries } else { entries.into_iter().filter(|e| !is_addon(project, &e.path)).collect() }
}

pub(super) fn script_variables(path: &Path, text: &str) -> Vec<(String, String, u32)> {
    if path.extension().is_some_and(|e| e == "cs") {
        return vec![];
    }
    let style = if path.extension().is_some_and(|e| e == "kn") { crate::ember::detect(text) } else { crate::ember::Style::Gd };
    let found = super::code_extras::symbols_of(text, style, false);
    found
        .members
        .iter()
        .filter(|m| matches!(m.kind, crate::ember::ide::SymKind::Var))
        .map(|m| (m.name.clone(), m.ty.clone().filter(|t| !t.is_empty() && t != ":=").unwrap_or_else(|| "no declared type".into()), m.line))
        .collect()
}

pub fn language_label(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("kn") => "Ember",
        Some("cs") => "C#",
        _ => "GDScript",
    }
}

fn language_file() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("script_language.txt"))
}
pub(super) fn last_language() -> u8 {
    language_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| t.trim().parse().ok()).filter(|k| *k <= SHARP).unwrap_or(2)
}
fn remember_language(kind: u8) {
    if let Some(f) = language_file() {
        let _ = std::fs::write(f, kind.to_string());
    }
}

pub(super) fn new_script_window(
    ctx: &egui::Context,
    dir: &Path,
    name: &mut String,
    attach: &mut Option<(String, String)>,
    kind: &mut u8,
    template: &mut u8,
    project: &Path,
    acts: &mut Vec<Act>,
) -> bool {
    let mut close: bool = false;
    egui::Window::new("Add a script").collapsible(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).default_width(560.0).show(ctx, |ui| { theme::dialog_look(ui); ui.set_width(560.0f32.min(ctx.content_rect().width() - 60.0));
        ui.label(RichText::new("Name").color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
        let name_box = ui.add(crate::theme::kit::TextEdit::singleline(name).hint_text("mover").desired_width(f32::INFINITY));
        theme::autofocus(&name_box);
        ui.add_space(theme::GAP);
        ui.label(RichText::new("Language").color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
        let sharp_ready = crate::csharp::setup().is_some_and(|s| s.ready());
        let mut languages: Vec<(u8, &str, &str)> = LANGUAGES.to_vec();
        if sharp_ready { languages.push((SHARP, "C#", "Real C#, with completion and error checking as you type. Desktop only: C# games cannot be exported to the web.")); }
        else if *kind == SHARP { *kind = LANGUAGES[0].0; }
        let last = last_language();
        languages.sort_by_key(|l| l.0 != last);
        let items: Vec<crate::forge_ui::Brick> = languages.iter().map(|(_, label, blurb)| crate::forge_ui::Brick { title: label, tagline: "", icon: "text", glaze: theme::ACCENT, tip_title: label, tip_body: blurb }).collect();
        let current: Option<usize> = languages.iter().position(|(value, _, _)| value == kind);
        if let Some(i) = crate::forge_ui::bricks(ui, 190.0, &items, current) { *kind = languages[i].0; }
        if *kind == SHARP && !matches!(*template, 0 | 1 | 3) { *template = 1; }
        if let Some(i) = current { ui.label(RichText::new(languages[i].2).color(theme::TEXT_MUTED).size(crate::theme::text::BODY)); }
        ui.add_space(6.0);
        ui.label(RichText::new("Start from").color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
        ui.horizontal_wrapped(|ui| {
            for (index, (label, blurb)) in TEMPLATES.iter().enumerate() {
                if *kind == SHARP && !matches!(index, 0 | 1 | 3) { continue; }
                crate::theme::kit::selectable_value(ui, template, index as u8, *label).on_hover_text(*blurb);
            }
        });
        ui.label(RichText::new(TEMPLATES[(*template as usize).min(TEMPLATES.len() - 1)].1).color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
        {
            let base: &str = attach.as_ref().map_or("Node", |entry| entry.1.as_str());
            let shown: String = if *kind == SHARP { let class = crate::csharp::identifier(name); super::csharp_ui::preview(if name.trim().is_empty() { "Mover" } else { &class }, base, *template) } else { let stem = safe_stem(name); script_text(base, *template, *kind, &crate::ember::names::to_pascal(if stem.is_empty() { "mover" } else { &stem })) };
            ui.add_space(4.0);
            ui.label(RichText::new("What you get").color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
            egui::Frame::NONE.fill(theme::BACKGROUND).stroke(egui::Stroke::new(1.0, theme::CONTROL)).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                egui::ScrollArea::both().id_salt("script_preview").max_height(190.0).min_scrolled_height(190.0).auto_shrink([false, false]).show(ui, |ui| { ui.add(egui::Label::new(RichText::new(shown.trim_end()).monospace().size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)).extend()); });
            });
            if *kind == SHARP { ui.add(egui::Label::new(RichText::new("\"partial\" has to stay: Godot writes the other half of the class itself, for signals and exported values. Without it the game does not build.").color(theme::TEXT_MUTED).size(crate::theme::text::BODY)).wrap()); }
        }
        let stem: String = safe_stem(name);
        let extension: &str = if *kind == SHARP { "cs" } else if *kind == 0 { "gd" } else { "kn" };
        let stem: String = if *kind == SHARP && !stem.is_empty() { crate::csharp::identifier(name) } else { stem };
        let relative: String = dir.strip_prefix(project).unwrap_or(dir).join(format!("{stem}.{extension}")).to_string_lossy().into_owned();
        let clash: bool = !stem.is_empty() && (dir.join(format!("{stem}.{extension}")).exists() || dir.join(format!("{stem}.gd")).exists());
        ui.add_space(4.0);
        ui.label(RichText::new(if stem.is_empty() { "Saved in the project.".to_string() } else { format!("It will be saved as {relative}") }).color(theme::TEXT_MUTED).size(crate::theme::text::BODY));
        let mut loose = false;
        if let Some((part, class)) = attach.as_ref() {
            ui.horizontal_wrapped(|ui| { ui.label(RichText::new(format!("It will be attached to {} ({})", if part == "." { "the scene root" } else { part.as_str() }, kinds::label(class))).color(theme::ACCENT).size(crate::theme::text::BODY)); if crate::theme::kit::small_button(ui, "Don't attach").clicked() { loose = true; } });
        }
        if clash {
            ui.label(RichText::new("A script with that name already exists.").color(crate::theme::DANGER));
        }
        if loose { *attach = None; }
        ui.add_space(8.0);
        let enter: bool = theme::enter_ctx(ctx) && !stem.is_empty() && !clash;
        if theme::esc_pressed(ctx) { close = true; }
        theme::row(ui, |ui| {
            crate::theme::enabled_group(ui, !stem.is_empty() && !clash, "Type a name that is not taken", |ui| {
                if theme::primary_button(ui, "", "Create", "Create the file and open it (Enter)").clicked() || enter {
                    let base: String = attach.as_ref().map(|entry| entry.1.clone()).unwrap_or_else(|| "Node".into());
                    let made = if *kind == SHARP { super::csharp_ui::add_script(project, dir, name, *template, &base).map(|source| (source.clone(), source)) } else { create_script(dir, name, *kind, *template, &base) };
                    match made {
                        Ok((source, runtime)) => {
                            remember_language(*kind);
                            if let Some((part, _)) = attach.as_ref() {
                                acts.push(Act::Select(part.clone()));
                                acts.push(Act::SetProp("script".into(), res_path(project, &runtime)));
                            }
                            acts.push(Act::Created(vec![source.clone(), runtime.clone()]));
                            acts.push(Act::OpenFile(source));
                            acts.push(Act::RefreshFiles);
                            close = true;
                        }
                        Err(error) => notify(Level::Error, format!("{error:#}")),
                    }
                }
            });
            if crate::theme::btn(ui, "Cancel").clicked() {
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
        let attach = attach.or_else(|| {
            if self.sel.is_empty() || self.sel == "." {
                return None;
            }
            let free = self.props.iter().any(|p| p.n == "script" && p.cat.is_empty() && p.group.is_empty() && p.rp.is_empty());
            free.then(|| self.selected_part_attach())
        });
        let stem: String = attach
            .as_ref()
            .map(|entry| {
                if entry.0 == "." {
                    "main".to_string()
                } else {
                    entry.0.rsplit('/').next().unwrap_or("script").to_lowercase().replace(' ', "_")
                }
            })
            .unwrap_or_else(|| "new_script".into());
        let template: u8 = if attach.is_some() { 1 } else { 0 };
        self.dlg = Some(Dlg::NewScript { dir: self.scripts_dir(), name: stem, attach, kind: last_language(), template });
    }

    pub(super) fn selected_part_attach(&self) -> (String, String) {
        (
            if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() },
            if self.props_cls.is_empty() { "Node".to_string() } else { self.props_cls.clone() },
        )
    }

    pub(super) fn script_card(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some(item) = self.props.iter().find(|entry| entry.n == "script" && entry.cat.is_empty() && entry.group.is_empty()) else {
            return;
        };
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
                ui.label(RichText::new(file).strong().color(theme::TEXT));
                ui.label(RichText::new(language_label(&source)).size(crate::theme::text::SMALL).color(theme::ACCENT));
            });
            ui.add(egui::Label::new(RichText::new(item.rp.clone()).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED)).truncate());
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn(ui, "Edit script").on_hover_text("Open the script in the editor").clicked() {
                    acts.push(Act::OpenFile(source.clone()));
                }
                self.attach_menu(ui, acts, &project);
                if crate::theme::btn(ui, "Detach").on_hover_text("Remove the script from this node (the file is kept)").clicked() {
                    acts.push(Act::SetProp("script".into(), String::new()));
                }
            });
            let id = egui::Id::unique(("script_variables", &source));
            let now = std::time::Instant::now();
            type Cached = (std::time::Instant, std::sync::Arc<Vec<(String, String, u32)>>);
            let cached: Option<Cached> = ui.data(|d| d.get_temp(id));
            let variables = match cached {
                Some((at, list)) if at.elapsed() < std::time::Duration::from_secs(2) => list,
                _ => {
                    let list = std::sync::Arc::new(
                        std::fs::read_to_string(&source).map(|text| script_variables(&source, &text)).unwrap_or_default(),
                    );
                    ui.data_mut(|d| d.insert_temp(id, (now, list.clone())));
                    list
                }
            };
            if !variables.is_empty() {
                let open_id = id.with("open");
                let open: bool = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
                if theme::disclosure(
                    ui,
                    open,
                    RichText::new(format!("Variables in this script ({})", variables.len())).color(theme::TEXT_SECONDARY),
                )
                .clicked()
                {
                    ui.data_mut(|d| d.insert_temp(open_id, !open));
                }
                if open {
                    ui.indent(id, |ui| {
                        for (name, kind, line) in variables.iter() {
                            ui.horizontal(|ui| {
                                if ui
                                    .add(crate::theme::kit::Button::new(name.as_str()).small())
                                    .on_hover_text(format!("Line {}", line + 1))
                                    .clicked()
                                {
                                    acts.push(Act::OpenFile(source.clone()));
                                }
                                ui.add(
                                    egui::Label::new(RichText::new(kind.as_str()).color(theme::TEXT_MUTED).size(crate::theme::text::SMALL))
                                        .truncate(),
                                );
                            });
                        }
                    });
                }
            }
        });
    }

    fn attach_menu(&self, ui: &mut egui::Ui, acts: &mut Vec<Act>, project: &Path) {
        let entries: Vec<ScriptEntry> = user_scripts(project, script_entries(&self.files), false);
        let button =
            theme::icon_text_button(ui, "import", "Attach existing", false, "Give this node a script that is already in the project");
        egui::Popup::menu(&button).show(|ui| {
            ui.set_min_width(300.0);
            if entries.is_empty() {
                crate::forge_ui::empty(ui, "text", "No scripts in the project yet", "");
            }
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for entry in &entries {
                    let relative: String = entry.path.strip_prefix(project).unwrap_or(&entry.path).to_string_lossy().replace('\\', "/");
                    let (folder, file) = relative.rsplit_once('/').map_or(("", relative.as_str()), |(a, b)| (a, b));
                    let language = language_label(&entry.path);
                    let tint = super::file_kinds::tint(&entry.path);
                    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(320.0, 36.0), egui::Sense::click(), "Attach script");
                    let p = ui.painter();
                    if resp.hovered() {
                        p.rect_filled(rect, 6.0, theme::a(tint, 34));
                    }
                    p.rect_filled(Rect::from_min_size(rect.min + vec2(0.0, 5.0), vec2(3.0, rect.height() - 10.0)), 1.5, tint);
                    kind_glyphs::paint(p, rect.left_center() + vec2(20.0, 0.0), Glyph::Script, tint);
                    p.text(
                        rect.left_center() + vec2(40.0, -7.0),
                        Align2::LEFT_CENTER,
                        file,
                        FontId::new(crate::theme::text::BODY, theme::semibold()),
                        theme::TEXT,
                    );
                    p.text(
                        rect.left_center() + vec2(40.0, 9.0),
                        Align2::LEFT_CENTER,
                        if folder.is_empty() { "project root" } else { folder },
                        FontId::proportional(crate::theme::text::SMALL),
                        theme::TEXT_MUTED,
                    );
                    p.text(
                        rect.right_center() + vec2(-10.0, 0.0),
                        Align2::RIGHT_CENTER,
                        language,
                        FontId::new(crate::theme::text::SMALL, theme::semibold()),
                        tint,
                    );
                    if resp.clicked() {
                        match runtime_for(&entry.path) {
                            Ok(runtime) => acts.push(Act::SetProp("script".into(), res_path(project, &runtime))),
                            Err(error) => notify(Level::Error, format!("{error:#}")),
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
            ui.label(RichText::new("Scripts").size(crate::theme::text::DISPLAY).strong().color(theme::TEXT));
            ui.add_space(14.0);
            for (kind, label, blurb) in LANGUAGES {
                let (rect, response): (Rect, egui::Response) =
                    crate::theme::kit::hand_drawn(ui, vec2(ui.available_width().min(560.0), 62.0), egui::Sense::click(), "New script");
                let painter: egui::Painter = ui.painter().clone();
                painter.rect_filled(rect, 10.0, if response.hovered() { theme::CONTROL } else { theme::DOCK });
                painter.rect_stroke(
                    rect,
                    10.0,
                    Stroke::new(1.0, if response.hovered() { theme::ACCENT_FILL } else { theme::CONTROL }),
                    StrokeKind::Inside,
                );
                kind_glyphs::paint(&painter, rect.left_center() + vec2(28.0, 0.0), Glyph::Script, theme::ACCENT);
                painter.text(
                    rect.left_center() + vec2(56.0, -9.0),
                    Align2::LEFT_CENTER,
                    format!("New {label} script"),
                    FontId::proportional(crate::theme::text::HEADING),
                    theme::TEXT,
                );
                painter.text(
                    rect.left_center() + vec2(56.0, 11.0),
                    Align2::LEFT_CENTER,
                    blurb,
                    FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT_MUTED,
                );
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
        self.dock_panel(ui, super::docking::Dock::Parts, acts);
    }

    pub(super) fn script_list_body(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let project: PathBuf = self.project().unwrap_or_default();
        let all: Vec<ScriptEntry> = script_entries(&self.files);
        let addon_count: usize = all.iter().filter(|e| is_addon(&project, &e.path)).count();
        let entries: Vec<ScriptEntry> = user_scripts(&project, all, self.xf.x.code.addons);
        let selected: Option<PathBuf> = self.open_files.get(self.center.saturating_sub(1)).map(|file| file.path.clone());
        let (part, class): (String, String) = self.selected_part_attach();
        let has_part: bool = !self.sel.is_empty() && self.scene.is_some();
        let this: &mut Engine = self;
        ui.horizontal(|ui| {
            theme::section(ui, "Scripts");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary_button(ui, "", "+ New", "Write a new script").clicked() {
                    acts.push(Act::NewScript(None));
                }
            });
        });
        ui.add(crate::theme::kit::TextEdit::singleline(&mut this.xf.x.code_q).hint_text("Find a script").desired_width(f32::INFINITY));
        if addon_count > 0 {
            crate::theme::kit::checkbox(ui, &mut this.xf.x.code.addons, format!("Show addon scripts ({addon_count})"));
        }
        let needle: String = this.xf.x.code_q.to_lowercase();
        if entries.is_empty() {
            ui.add_space(10.0);
            crate::forge_ui::empty(ui, "text", "No scripts yet", "");
        }
        egui::ScrollArea::vertical().id_salt("code_files_scroll").auto_shrink([false, false]).show(ui, |ui| {
            for entry in entries.iter().filter(|entry| needle.is_empty() || entry.path.to_string_lossy().to_lowercase().contains(&needle)) {
                let relative: String = entry.path.strip_prefix(&project).unwrap_or(&entry.path).to_string_lossy().into_owned();
                let (rect, response): (Rect, egui::Response) =
                    crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 30.0), egui::Sense::click(), "Script");
                let painter: egui::Painter = ui.painter().clone();
                let active: bool = selected.as_ref() == Some(&entry.path);
                painter.rect_filled(
                    rect,
                    6.0,
                    if active {
                        theme::CONTROL
                    } else if response.hovered() {
                        theme::DOCK
                    } else {
                        theme::FIELD
                    },
                );
                if active {
                    painter.rect_stroke(rect, 6.0, Stroke::new(1.0, theme::ACCENT_FILL), StrokeKind::Inside);
                }
                kind_glyphs::paint(&painter, rect.left_center() + vec2(16.0, 0.0), Glyph::Script, super::file_kinds::tint(&entry.path));
                painter.rect_filled(
                    Rect::from_min_size(rect.left_top() + vec2(1.0, 4.0), vec2(3.0, rect.height() - 8.0)),
                    1.0,
                    super::file_kinds::tint(&entry.path),
                );
                let badge: String = language_label(&entry.path).to_string();
                let badge_font: FontId = FontId::proportional(crate::theme::text::SMALL);
                let badge_w: f32 = painter.layout_no_wrap(badge.clone(), badge_font.clone(), theme::TEXT_MUTED).size().x;
                let name_font: FontId = FontId::proportional(crate::theme::text::BODY);
                let max_w: f32 = (rect.width() - 36.0 - badge_w - 20.0).max(40.0);
                let (folder_part, file_part): (String, String) = match relative.rsplit_once('/') {
                    Some((d, f)) => (d.to_string(), f.to_string()),
                    None => (String::new(), relative.clone()),
                };
                let name: String = theme::elide(&painter, &file_part, &name_font, max_w, true);
                if folder_part.is_empty() {
                    painter.text(rect.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, name, name_font, theme::TEXT);
                } else {
                    let small: FontId = FontId::proportional(crate::theme::text::SMALL);
                    let folder_text: String = theme::elide(&painter, &folder_part, &small, max_w, true);
                    painter.text(rect.left_center() + vec2(36.0, -6.0), Align2::LEFT_CENTER, name, name_font, theme::TEXT);
                    painter.text(rect.left_center() + vec2(36.0, 8.0), Align2::LEFT_CENTER, folder_text, small, theme::TEXT_MUTED);
                }
                painter.text(rect.right_center() + vec2(-8.0, 0.0), Align2::RIGHT_CENTER, badge, badge_font, theme::TEXT_MUTED);
                if response.clicked() || response.secondary_clicked() {
                    this.files_pick(&entry.path);
                }
                if response.clicked() {
                    acts.push(Act::OpenFile(entry.path.clone()));
                }
                let response = response.on_hover_ui(|ui| super::file_kinds::hover_preview(ui, &entry.path));
                response.context_menu(|ui| {
                    if crate::theme::btn(ui, "Open").clicked() {
                        acts.push(Act::OpenFile(entry.path.clone()));
                        ui.close();
                    }
                    if crate::theme::btn_if(ui, has_part, "Attach to the selected node")
                        .on_disabled_hover_text("Select a node in the scene first")
                        .clicked()
                    {
                        match runtime_for(&entry.path) {
                            Ok(runtime) => acts.push(Act::SetProp("script".into(), res_path(&project, &runtime))),
                            Err(error) => notify(Level::Error, format!("{error:#}")),
                        }
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Rename...").clicked() {
                        acts.push(Act::Dlg(Dlg::RenameFile {
                            path: entry.path.clone(),
                            name: entry.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                        }));
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Find where it is used").clicked() {
                        acts.push(Act::FindUses(res_path(&project, &runtime_for(&entry.path).unwrap_or_else(|_| entry.path.clone()))));
                        ui.close();
                    }
                    if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete...").color(crate::theme::DANGER)).clicked() {
                        acts.push(Act::Dlg(Dlg::DeleteFile(entry.path.clone())));
                        ui.close();
                    }
                });
            }
        });
        let _ = (&part, &class);
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/scripts/tests.rs"]
mod tests;
