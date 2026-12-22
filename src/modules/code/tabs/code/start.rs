use super::Code;
use crate::ui::theme;
use crate::ui::window;
use eframe::egui::{self, Key, RichText, vec2};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Template {
    Empty,
    CsConsole,
    CsLibrary,
    Python,
    Rust,
}

impl Template {
    pub const ALL: [Template; 5] = [Template::CsConsole, Template::CsLibrary, Template::Python, Template::Rust, Template::Empty];
    pub fn label(self) -> &'static str {
        match self {
            Template::Empty => "Empty folder",
            Template::CsConsole => "C# console program",
            Template::CsLibrary => "C# class library",
            Template::Python => "Python script",
            Template::Rust => "Rust program",
        }
    }
}

#[derive(Clone, Debug)]
pub struct NewProject {
    pub name: String,
    pub parent: PathBuf,
    pub template: Template,
    pub error: String,
}

pub fn default_parent() -> PathBuf {
    if let Some(p) = crate::workspace::current_folder() {
        return p;
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let projects = home.join("Projects");
    if projects.is_dir() { projects } else { home }
}

pub fn valid_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n.len() < 80 && n != "." && n != ".." && !n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
}

pub fn files_for(template: Template, name: &str) -> Vec<(String, String)> {
    let ident = crate::csharp::identifier(name);
    let framework = crate::csharp::FRAMEWORK;
    match template {
        Template::Empty => vec![],
        Template::CsConsole => vec![
            (
                format!("{name}.csproj"),
                format!(
                    "<Project Sdk=\"Microsoft.NET.Sdk\">\n\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <TargetFramework>{framework}</TargetFramework>\n    <ImplicitUsings>enable</ImplicitUsings>\n    <Nullable>enable</Nullable>\n  </PropertyGroup>\n\n</Project>\n"
                ),
            ),
            ("Program.cs".into(), "Console.WriteLine(\"Hello from Kiln\");\n".into()),
            (".gitignore".into(), "bin/\nobj/\n".into()),
        ],
        Template::CsLibrary => vec![
            (
                format!("{name}.csproj"),
                format!(
                    "<Project Sdk=\"Microsoft.NET.Sdk\">\n\n  <PropertyGroup>\n    <TargetFramework>{framework}</TargetFramework>\n    <ImplicitUsings>enable</ImplicitUsings>\n    <Nullable>enable</Nullable>\n  </PropertyGroup>\n\n</Project>\n"
                ),
            ),
            ("Class1.cs".into(), format!("namespace {ident};\n\npublic class Class1\n{{\n}}\n")),
            (".gitignore".into(), "bin/\nobj/\n".into()),
        ],
        Template::Python => {
            vec![("main.py".into(), "def main():\n    print(\"Hello from Kiln\")\n\n\nif __name__ == \"__main__\":\n    main()\n".into())]
        }
        Template::Rust => vec![
            (
                "Cargo.toml".into(),
                format!("[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n", name.to_lowercase().replace(' ', "_")),
            ),
            ("src/main.rs".into(), "fn main() {\n    println!(\"Hello from Kiln\");\n}\n".into()),
            (".gitignore".into(), "target/\n".into()),
        ],
    }
}

pub fn first_file(template: Template) -> Option<&'static str> {
    match template {
        Template::Empty => None,
        Template::CsConsole => Some("Program.cs"),
        Template::CsLibrary => Some("Class1.cs"),
        Template::Python => Some("main.py"),
        Template::Rust => Some("src/main.rs"),
    }
}

pub fn create(p: &NewProject) -> anyhow::Result<PathBuf> {
    if !valid_name(&p.name) {
        return Err(anyhow::anyhow!("Give it a name without / \\ : * ? \" < > |"));
    }
    let dir = p.parent.join(p.name.trim());
    if dir.exists() && std::fs::read_dir(&dir).map(|mut d| d.next().is_some()).unwrap_or(false) {
        return Err(anyhow::anyhow!("That folder already exists and is not empty"));
    }
    std::fs::create_dir_all(&dir)?;
    for (rel, text) in files_for(p.template, p.name.trim()) {
        let path = dir.join(&rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, text)?;
    }
    Ok(dir)
}

impl Code {
    pub(super) fn start_new_project(&mut self) {
        self.new_project =
            Some(NewProject { name: String::new(), parent: default_parent(), template: Template::CsConsole, error: String::new() });
    }

    pub(super) fn remember_folder(&mut self, dir: &Path) {
        let text = dir.display().to_string();
        self.settings.recent.retain(|r| *r != text);
        self.settings.recent.insert(0, text);
        self.settings.recent.truncate(12);
        super::prefs::save(&self.settings);
    }

    pub(super) fn start_screen(&mut self, ui: &mut egui::Ui) {
        let mut open: Option<PathBuf> = None;
        let mut pick = false;
        let mut new = false;
        let project = crate::workspace::current_folder();
        let games: Vec<PathBuf> = project.as_deref().map(crate::workspace::games_in).unwrap_or_default();
        let recent: Vec<PathBuf> = self.settings.recent.iter().map(PathBuf::from).filter(|p| p.is_dir()).collect();
        let rect = ui.available_rect_before_wrap();
        theme::heat_lines(ui, rect, 1.0);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_center_size(rect.center(), vec2(520.0f32.min(rect.width() - 24.0), rect.height().min(520.0)))),
            |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Code").size(crate::theme::text::DISPLAY).color(theme::TEXT));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                crate::theme::kit::Button::new(RichText::new("Open folder").strong())
                                    .fill(theme::ACCENT_FILL)
                                    .min_size(vec2(150.0, 32.0)),
                            )
                            .clicked()
                        {
                            pick = true;
                        }
                        if ui.add(crate::theme::kit::Button::new("New project").min_size(vec2(150.0, 32.0))).clicked() {
                            new = true;
                        }
                    });
                });
                ui.add_space(16.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if project.is_some() || !games.is_empty() {
                        ui.label(RichText::new("This project").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                        if let Some(p) = &project {
                            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            if crate::theme::btn_any(ui, format!("{name}   (project folder)")).clicked() {
                                open = Some(p.clone());
                            }
                        }
                        for g in &games {
                            let name = g.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            if crate::theme::btn_any(ui, format!("{name}   (game)")).clicked() {
                                open = Some(g.clone());
                            }
                        }
                        ui.add_space(10.0);
                    }
                    if !recent.is_empty() {
                        ui.label(RichText::new("Recent").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                        for p in &recent {
                            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            let r = crate::theme::btn_any(ui, name).on_hover_text(p.display().to_string());
                            if r.clicked() {
                                open = Some(p.clone());
                            }
                        }
                    }
                });
            },
        );
        if pick {
            super::Tab::run_command(self, "code_open_folder");
        }
        if new {
            self.start_new_project();
        }
        if let Some(p) = open {
            self.open_folder(p);
        }
    }

    pub(super) fn new_project_window(&mut self, ctx: &egui::Context) {
        if let Some(parent) = crate::ui::files::take("code_new_parent") {
            if let Some(n) = &mut self.new_project {
                n.parent = parent;
            }
        }
        let Some(mut n) = self.new_project.clone() else { return };
        let mut make = false;
        let mut close = false;
        let mut choose = false;
        window::Window::new("New project")
            .room(crate::theme::ROW_H)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 80.0])
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                egui::Grid::new("code_new_grid").num_columns(2).spacing(vec2(14.0, 8.0)).show(ui, |ui| {
                    ui.label("Name");
                    let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut n.name).desired_width(300.0));
                    r.request_focus();
                    ui.end_row();
                    ui.label("Kind");
                    crate::theme::kit::ComboBox::from_id_salt("code_new_kind").selected_text(n.template.label()).width(300.0).show_ui(
                        ui,
                        |ui| {
                            for t in Template::ALL {
                                crate::theme::kit::selectable_value(ui, &mut n.template, t, t.label());
                            }
                        },
                    );
                    ui.end_row();
                    ui.label("Folder");
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(n.parent.display().to_string()).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                        if theme::quiet_button(ui, "Change", "Choose where to make it").clicked() {
                            choose = true;
                        }
                    });
                    ui.end_row();
                });
                if !n.error.is_empty() {
                    ui.label(RichText::new(&n.error).color(theme::DANGER));
                }
                ui.add_space(6.0);
                window::footer(ui, |ui| {
                    if ui.add(crate::theme::kit::Button::new(RichText::new("Create").strong()).fill(theme::ACCENT_FILL)).clicked()
                        || ui.input(|i| i.key_pressed(Key::Enter))
                    {
                        make = true;
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });
        if choose {
            crate::ui::files::pick_folder("code_new_parent", || {
                crate::ui::files::Dialog::new().outside_projects().set_title("Where to make the project")
            });
        }
        if make {
            match create(&n) {
                Ok(dir) => {
                    let first = first_file(n.template).map(|f| dir.join(f));
                    if self.docs.iter().any(|d| d.dirty()) {
                        self.save_all();
                    }
                    self.docs.clear();
                    self.open_folder(dir);
                    if let Some(f) = first {
                        self.open_file(&f, None);
                    }
                    close = true;
                }
                Err(e) => n.error = format!("{e:#}"),
            }
        }
        self.new_project = if close { None } else { Some(n) };
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/start/tests.rs"]
mod tests;
