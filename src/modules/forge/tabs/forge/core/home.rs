use super::forge::{self, Station};
use super::kinds::Glyph;
use super::*;
use eframe::egui::{Align2, FontId, Rect, RichText, Stroke, StrokeKind, vec2};
const NARROW: f32 = 780.0;

pub(super) fn window_size(project: &Path) -> Option<(i64, i64)> {
    let config: String = std::fs::read_to_string(project.join("project.godot")).ok()?;
    let read = |key: &str| config.lines().find_map(|line| line.trim().strip_prefix(key)).and_then(|value| value.trim().parse::<i64>().ok());
    Some((read("window/size/viewport_width=")?, read("window/size/viewport_height=")?))
}

pub(super) fn main_scene(project: &Path) -> Option<String> {
    let config: String = std::fs::read_to_string(project.join("project.godot")).ok()?;
    let value: &str = config.lines().find_map(|line| line.trim().strip_prefix("run/main_scene="))?;
    Some(value.trim().trim_matches('"').to_string())
}


fn script_files(files: &[(PathBuf, usize, bool)]) -> Vec<(std::time::SystemTime, PathBuf)> {
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = files
        .iter()
        .filter(|(path, _, is_dir)| {
            !*is_dir
                && matches!(path.extension().and_then(|e| e.to_str()), Some("gd" | "kn" | "cs"))
                && !path.components().any(|part| part.as_os_str() == "addons")
        })
        .filter_map(|(path, _, _)| std::fs::metadata(path).and_then(|meta| meta.modified()).ok().map(|time| (time, path.clone())))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found
}

fn chip(ui: &mut egui::Ui, text: &str, warn: bool) -> egui::Response {
    egui::Frame::NONE
        .stroke(Stroke::new(1.0, if warn { crate::theme::BORDER } else { theme::SURFACE_RAISED }))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).monospace().size(crate::theme::text::SMALL).color(if warn {
                crate::theme::WARNING
            } else {
                theme::TEXT_SECONDARY
            }));
        })
        .response
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(crate::theme::text::SMALL).strong().color(theme::TEXT_MUTED));
}

fn card(ui: &mut egui::Ui, title: &str, value: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::SURFACE_RAISED))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(crate::theme::text::BODY).color(theme::TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(value).monospace().size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                });
            });
            body(ui);
        });
}

fn row_frame(ui: &mut egui::Ui, height: f32) -> (Rect, egui::Response, egui::Painter) {
    let (rect, response): (Rect, egui::Response) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click());
    let painter: egui::Painter = ui.painter().clone();
    if response.hovered() {
        painter.rect_filled(rect, 6.0, theme::SURFACE);
    }
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, theme::SURFACE_RAISED));
    (rect, response, painter)
}

impl Engine {
    pub(super) fn project_home(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(project) = self.project() else { return };
        self.refresh_git(ctx);
        // The name the game gives itself (project.godot), as in the switcher's list; the folder name if it has none.
        let name: String = crate::workspace::godot_name(&project)
            .unwrap_or_else(|| project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let heat: forge::Heat = self.xf.heat.clone();
        let now: u64 = forge::secs(std::time::SystemTime::now());
        let content_on: bool = self.content_installed();
        let recent_scenes: Vec<PathBuf> = self.recent_scenes();
        // These facts come from disk (project.godot, every kit file, markers): read them every two seconds, not every frame.
        #[derive(Clone)]
        struct DiskFacts {
            kits: usize,
            main: Option<String>,
            size: Option<(i64, i64)>,
            scripts: Vec<(std::time::SystemTime, PathBuf)>,
        }
        let facts: DiskFacts = {
            let key = egui::Id::unique(("home_disk_facts", &project, self.files.len()));
            let at = ui.input(|i| i.time);
            match ui.data(|d| d.get_temp::<(f64, DiskFacts)>(key)) {
                Some((when, facts)) if at - when < 2.0 => facts,
                _ => {
                    let facts = DiskFacts {
                        kits: super::hub::KITS.iter().filter(|kit| super::hub::kit_state(&project, kit.0) == "Installed").count(),
                        main: main_scene(&project),
                        size: window_size(&project),
                        scripts: script_files(&self.files),
                    };
                    ui.data_mut(|d| d.insert_temp(key, (at, facts.clone())));
                    facts
                }
            }
        };
        let kits: usize = facts.kits;
        let (cast_n, mom_n, ev_n, lit, problems): (usize, usize, usize, usize, usize) = self
            .hub
            .as_ref()
            .map(|hub| {
                (
                    hub.cast.len(),
                    hub.moments.len(),
                    hub.events.len(),
                    hub.ledger.iter().filter(|row| !row.3.is_empty()).count(),
                    hub.ledger_problems.len(),
                )
            })
            .unwrap_or_default();
        let scripts: Vec<(std::time::SystemTime, PathBuf)> = facts.scripts.clone();
        let main: Option<String> = facts.main.clone();
        let size: Option<(i64, i64)> = facts.size;
        let kind: &'static str = super::start::project_kind(&project);
        let git = self.xf.x.git.get(&project).cloned();
        let engine_ready: bool = self.host.as_ref().is_some_and(|host| host.is_ready());
        if self.xf.x.home_lint_at.map_or(true, |t| t.elapsed() > Duration::from_secs(4)) && engine_ready {
            self.xf.x.home_lint_at = Some(Instant::now());
            self.lint_project();
        }
        let script_problems: usize = self.project_diags.len();
        let mut open_problem: Option<(PathBuf, u32)> = None;
        let mut show_problems: bool = false;
        let mut go: Option<Station> = None;
        let mut pick: Option<super::gate::Pick> = None;
        let mut made: Option<PathBuf> = None;
        let mut install_missing: bool = false;
        let mut open_scene: Option<String> = None;
        let mut open_script: Option<PathBuf> = None;
        let mut new_scene: bool = false;
        let mut new_script: bool = false;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::SURFACE_SUNKEN).inner_margin(egui::Margin::same(22))).show(
            ui,
            |ui| {
                crate::wallpaper::draw_here(ui, ui.max_rect());
                theme::heat_lines(ui, ui.max_rect(), 0.5);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let beside: f32 = (ui.available_width() - 380.0).max(220.0).min(ui.available_width());
                        ui.vertical(|ui| {
                            ui.set_max_width(beside);
                            pick = self.game_switcher(ui, &name);
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if !kind.is_empty() {
                                    chip(ui, kind, false);
                                }
                                if script_problems > 0 {
                                    if chip(
                                        ui,
                                        &format!("{script_problems} script problem{}", if script_problems == 1 { "" } else { "s" }),
                                        true,
                                    )
                                    .interact(egui::Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text("Open the Problems tab")
                                    .clicked()
                                    {
                                        show_problems = true;
                                    }
                                }
                            });
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_sized(
                                    [90.0, 36.0],
                                    egui::Button::new(RichText::new("Export…").size(crate::theme::text::BODY))
                                        .wrap_mode(egui::TextWrapMode::Extend)
                                        .min_size(vec2(90.0, 36.0))
                                        .corner_radius(8.0),
                                )
                                .on_hover_text("Build the game for a platform")
                                .clicked()
                            {
                                go = Some(Station::Fire);
                            }
                        });
                    });
                    // "+ New game…" from the switcher: the starting points and the name, in place under the header.
                    if self.xf.x.wizard.open
                        && let Some(folder) = crate::workspace::current_folder().or_else(|| project.parent().map(Path::to_path_buf))
                    {
                        ui.add_space(14.0);
                        heading(ui, "New game");
                        if let Some(game) = self.new_game_form(ui, &folder) {
                            made = Some(game);
                        }
                    }
                    let missing: Vec<(&'static str, &'static str)> = {
                        let key = egui::Id::unique(("missing_packages", &project));
                        let now = ui.input(|i| i.time);
                        match ui.data(|d| d.get_temp::<(f64, Vec<(&'static str, &'static str)>)>(key)) {
                            Some((at, list)) if now - at < 2.0 => list,
                            _ => {
                                let list = super::newgame::missing_packages(&project);
                                ui.data_mut(|d| d.insert_temp(key, (now, list.clone())));
                                list
                            }
                        }
                    };
                    if !missing.is_empty() {
                        ui.add_space(12.0);
                        egui::Frame::NONE
                            .fill(theme::a(theme::WARNING, 22))
                            .stroke(Stroke::new(1.0, theme::a(theme::WARNING, 130)))
                            .corner_radius(10.0)
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (spot, _) = ui.allocate_exact_size(vec2(30.0, 30.0), egui::Sense::hover());
                                    ui.painter().circle_filled(spot.center(), 15.0, theme::a(theme::WARNING, 40));
                                    theme::glyph(ui.painter(), "import", spot.center(), theme::WARNING);
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new("Missing on this computer").strong().color(theme::TEXT));
                                        for (what, where_) in &missing {
                                            ui.label(
                                                RichText::new(format!("{what}. Kiln keeps it out of git. Install it in {where_}."))
                                                    .size(crate::theme::text::BODY)
                                                    .color(theme::TEXT_SECONDARY),
                                            );
                                        }
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if theme::primary_button(ui, "import", "Install now", "Put the missing packages in this project")
                                            .clicked()
                                        {
                                            install_missing = true;
                                        }
                                    });
                                });
                            });
                    }
                    ui.add_space(16.0);
                    egui::Frame::NONE
                        .fill(theme::SURFACE)
                        .stroke(Stroke::new(1.0, theme::SURFACE_RAISED))
                        .corner_radius(12.0)
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (thumb, _): (Rect, egui::Response) = ui.allocate_exact_size(vec2(176.0, 99.0), egui::Sense::hover());
                                ui.painter().rect_filled(thumb, 8.0, theme::BACKGROUND);
                                ui.painter().rect_stroke(thumb, 8.0, Stroke::new(1.0, theme::SURFACE_RAISED), StrokeKind::Inside);
                                super::kind_glyphs::paint(
                                    ui.painter(),
                                    thumb.center(),
                                    if kind == "3D" { Glyph::Mesh } else { Glyph::Scene },
                                    theme::ACCENT_FILL,
                                );
                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    if let Some(latest) = recent_scenes.first() {
                                        let relative: String = res_path(&project, latest);
                                        let edited: u64 =
                                            std::fs::metadata(latest).and_then(|meta| meta.modified()).map(forge::secs).unwrap_or(0);
                                        ui.label(RichText::new("Continue").size(crate::theme::text::SMALL).color(theme::ACCENT));
                                        ui.label(
                                            RichText::new(relative.trim_start_matches("res://"))
                                                .size(crate::theme::text::HEADING)
                                                .strong()
                                                .color(theme::TEXT),
                                        );
                                        ui.label(
                                            RichText::new(format!("Edited {}", crate::util::time::ago(edited as i64, now as i64)))
                                                .size(crate::theme::text::BODY)
                                                .color(theme::TEXT_MUTED),
                                        );
                                        ui.add_space(8.0);
                                        if theme::primary_button(ui, "", "Open scene", "Open this scene on the Stage").clicked() {
                                            open_scene = Some(relative);
                                        }
                                    } else {
                                        ui.label(
                                            RichText::new("Make your first scene")
                                                .size(crate::theme::text::HEADING)
                                                .strong()
                                                .color(theme::TEXT),
                                        );
                                        ui.add_space(8.0);
                                        if theme::primary_button(ui, "", "+ New scene", "Make a scene (Ctrl+N)").clicked() {
                                            new_scene = true;
                                        }
                                    }
                                });
                            });
                        });
                    ui.add_space(18.0);
                    let total: f32 = ui.available_width();
                    let stacked: bool = total < NARROW;
                    let left_w: f32 = if stacked { total } else { (total - 22.0) * 0.57 };
                    let right_w: f32 = if stacked { total } else { total - 22.0 - left_w };
                    let mut columns = |ui: &mut egui::Ui, left_w: f32, right_w: f32| {
                        ui.allocate_ui_with_layout(vec2(left_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(left_w);
                            ui.horizontal(|ui| {
                                ui.set_min_height(28.0);
                                heading(ui, "Scenes");
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add(egui::Button::new("+ New scene  Ctrl N").min_size(vec2(0.0, 26.0))).clicked() {
                                        new_scene = true;
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            if recent_scenes.is_empty() {
                                crate::forge_ui::empty(ui, "nodes", "No scenes yet", "");
                            }
                            for scene in recent_scenes.iter().take(6) {
                                let relative: String = res_path(&project, scene);
                                let (rect, response, painter) = row_frame(ui, 46.0);
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, relative.clone()));
                                let stem: String = scene.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                                painter.text(
                                    rect.left_center() + vec2(10.0, -8.0),
                                    Align2::LEFT_CENTER,
                                    &stem,
                                    FontId::proportional(crate::theme::text::BODY),
                                    theme::TEXT,
                                );
                                if main.as_deref() == Some(relative.as_str()) {
                                    painter.text(
                                        rect.left_center() + vec2(14.0 + stem.chars().count() as f32 * 7.6, -8.0),
                                        Align2::LEFT_CENTER,
                                        "main",
                                        FontId::proportional(crate::theme::text::SMALL),
                                        theme::ACCENT,
                                    );
                                }
                                painter.text(
                                    rect.left_center() + vec2(10.0, 11.0),
                                    Align2::LEFT_CENTER,
                                    relative.trim_start_matches("res://"),
                                    FontId::monospace(crate::theme::text::SMALL),
                                    theme::TEXT_MUTED,
                                );
                                let edited: u64 = std::fs::metadata(scene).and_then(|meta| meta.modified()).map(forge::secs).unwrap_or(0);
                                painter.text(
                                    rect.right_center() - vec2(10.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    crate::util::time::ago(edited as i64, now as i64),
                                    FontId::proportional(crate::theme::text::BODY),
                                    theme::TEXT_MUTED,
                                );
                                if response.clicked() {
                                    open_scene = Some(relative);
                                }
                            }
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                ui.set_min_height(28.0);
                                heading(ui, "Scripts");
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add(egui::Button::new("+ New script").min_size(vec2(0.0, 26.0))).clicked() {
                                        new_script = true;
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            if scripts.is_empty() {
                                crate::forge_ui::empty(ui, "text", "No scripts yet", "");
                            }
                            for (edited, script) in scripts.iter().take(5) {
                                let relative: String = res_path(&project, script);
                                let (rect, response, painter) = row_frame(ui, 46.0);
                                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, relative.clone()));
                                let file: String = script.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                                painter.text(
                                    rect.left_center() + vec2(10.0, -8.0),
                                    Align2::LEFT_CENTER,
                                    &file,
                                    FontId::proportional(crate::theme::text::BODY),
                                    theme::TEXT,
                                );
                                let bad: usize = self.project_diags.iter().filter(|(path, _)| path == script).count();
                                if bad > 0 {
                                    painter.text(
                                        rect.left_center() + vec2(14.0 + file.chars().count() as f32 * 7.6, -8.0),
                                        Align2::LEFT_CENTER,
                                        format!("{bad} problem{}", if bad == 1 { "" } else { "s" }),
                                        FontId::proportional(crate::theme::text::SMALL),
                                        crate::theme::WARNING,
                                    );
                                }
                                painter.text(
                                    rect.left_center() + vec2(10.0, 11.0),
                                    Align2::LEFT_CENTER,
                                    relative.trim_start_matches("res://"),
                                    FontId::monospace(crate::theme::text::SMALL),
                                    theme::TEXT_MUTED,
                                );
                                painter.text(
                                    rect.right_center() - vec2(10.0, 0.0),
                                    Align2::RIGHT_CENTER,
                                    crate::util::time::ago(forge::secs(*edited) as i64, now as i64),
                                    FontId::proportional(crate::theme::text::BODY),
                                    theme::TEXT_MUTED,
                                );
                                if response.clicked() {
                                    open_script = Some(script.clone());
                                }
                            }
                        });
                        if !stacked {
                            ui.add_space(22.0);
                        } else {
                            ui.add_space(18.0);
                        }
                        ui.allocate_ui_with_layout(vec2(right_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(right_w);
                            ui.horizontal(|ui| {
                                ui.set_min_height(28.0);
                                heading(ui, "Project");
                            });
                            ui.add_space(4.0);
                            {
                                let errors: usize = self.project_diags.iter().filter(|(_, d)| !d.warn).count();
                                let warnings: usize = self.project_diags.len() - errors;
                                card(
                                    ui,
                                    "Problems",
                                    &if self.project_diags.is_empty() {
                                        "none".to_string()
                                    } else {
                                        format!(
                                            "{errors} error{}, {warnings} warning{}",
                                            if errors == 1 { "" } else { "s" },
                                            if warnings == 1 { "" } else { "s" }
                                        )
                                    },
                                    |ui| {
                                        if self.project_diags.is_empty() {
                                            ui.label(
                                                RichText::new("Your scripts look fine.")
                                                    .size(crate::theme::text::BODY)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                        }
                                        let mut rows: Vec<&(PathBuf, crate::ember::Diag)> = self.project_diags.iter().collect();
                                        rows.sort_by_key(|(_, d)| d.warn);
                                        for (path, d) in rows.into_iter().take(6) {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(if d.warn { "▲" } else { "●" })
                                                        .size(crate::theme::text::SMALL)
                                                        .color(if d.warn { crate::theme::WARNING } else { crate::theme::DANGER }),
                                                );
                                                let name: String =
                                                    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                                let text: String = format!("{name}:{}  {}", d.line + 1, d.display());
                                                let shown: String = if text.chars().count() > 70 {
                                                    format!("{}…", text.chars().take(69).collect::<String>())
                                                } else {
                                                    text
                                                };
                                                if ui
                                                    .add(
                                                        egui::Label::new(
                                                            RichText::new(shown).size(crate::theme::text::BODY).color(theme::TEXT),
                                                        )
                                                        .sense(egui::Sense::click()),
                                                    )
                                                    .on_hover_text(d.display())
                                                    .clicked()
                                                {
                                                    open_problem = Some((path.clone(), d.line));
                                                }
                                            });
                                        }
                                        if self.project_diags.len() > 6 {
                                            ui.label(
                                                RichText::new(format!("and {} more in the Problems panel", self.project_diags.len() - 6))
                                                    .size(crate::theme::text::SMALL)
                                                    .color(theme::TEXT_MUTED),
                                            );
                                        }
                                    },
                                );
                            }
                            ui.add_space(10.0);
                            card(
                                ui,
                                "Changed since last export",
                                &format!("{} file{}", heat.hot.len(), if heat.hot.len() == 1 { "" } else { "s" }),
                                |ui| {
                                    forge::gauge(ui, heat.level(), ui.available_width().clamp(120.0, 600.0));
                                    ui.label(
                                        RichText::new(if heat.last_fire == 0 {
                                            "Never exported".to_string()
                                        } else {
                                            format!("Last export {}", crate::util::time::ago(heat.last_fire as i64, now as i64))
                                        })
                                        .size(crate::theme::text::BODY)
                                        .color(theme::TEXT_MUTED),
                                    );
                                    if !heat.hot.is_empty() {
                                        egui::CollapsingHeader::new(
                                            RichText::new("Show the files").size(crate::theme::text::BODY).color(theme::ACCENT),
                                        )
                                        .id_salt("home_hot")
                                        .show(ui, |ui| {
                                            for (rel, station, changed) in heat.hot.iter().take(12) {
                                                let target: Station =
                                                    if forge::is_content(*station) && !content_on { Station::Systems } else { *station };
                                                ui.horizontal(|ui| {
                                                    ui.label(RichText::new("●").color(theme::ACCENT).size(crate::theme::text::SMALL));
                                                    if ui
                                                        .add(
                                                            egui::Label::new(
                                                                RichText::new(rel).size(crate::theme::text::BODY).color(theme::TEXT),
                                                            )
                                                            .sense(egui::Sense::click()),
                                                        )
                                                        .clicked()
                                                    {
                                                        go = Some(target);
                                                    }
                                                    ui.label(
                                                        RichText::new(crate::util::time::ago(*changed as i64, now as i64))
                                                            .size(crate::theme::text::SMALL)
                                                            .color(theme::TEXT_MUTED),
                                                    );
                                                });
                                            }
                                            if heat.hot.len() > 12 {
                                                ui.label(
                                                    RichText::new(format!("and {} more", heat.hot.len() - 12))
                                                        .size(crate::theme::text::SMALL)
                                                        .color(theme::TEXT_MUTED),
                                                );
                                            }
                                        });
                                    }
                                },
                            );
                            ui.add_space(10.0);
                            card(ui, "History", git.as_ref().filter(|g| g.is_git).map_or("none", |g| g.branch.as_str()), |ui| {
                                ui.label(
                                    RichText::new(match &git {
                                        Some(g) if g.is_git => format!("{} · {} ahead · {} changed", g.status(), g.ahead, g.dirty),
                                        Some(_) => "No history yet. Make a project with git on to keep one.".to_string(),
                                        None => "Checking...".to_string(),
                                    })
                                    .size(crate::theme::text::BODY)
                                    .color(theme::TEXT_MUTED),
                                );
                            });
                            ui.add_space(10.0);
                            card(ui, "Window", &size.map_or("default".to_string(), |(w, h)| format!("{w} x {h}")), |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "Main scene: {}",
                                        main.as_deref().unwrap_or("not set").trim_start_matches("res://")
                                    ))
                                    .size(crate::theme::text::BODY)
                                    .color(theme::TEXT_MUTED),
                                );
                            });
                            ui.add_space(10.0);
                            card(ui, "Packages", &format!("{kits} added"), |ui| {
                                if ui
                                    .add(
                                        egui::Label::new(
                                            RichText::new("Manage in Settings").size(crate::theme::text::BODY).color(theme::ACCENT),
                                        )
                                        .sense(egui::Sense::click()),
                                    )
                                    .clicked()
                                {
                                    go = Some(Station::Systems);
                                }
                            });
                            if content_on {
                                ui.add_space(10.0);
                                card(ui, "Content", &format!("{cast_n} characters"), |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        for (station, label) in [
                                            (Station::Cast, format!("Cast {cast_n}")),
                                            (Station::Moments, format!("Moments {mom_n}")),
                                            (Station::Flow, format!("Events {ev_n}")),
                                            (Station::Ledger, format!("Ledger {lit} of {mom_n}")),
                                        ] {
                                            if ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(label).size(crate::theme::text::BODY).color(theme::ACCENT),
                                                    )
                                                    .sense(egui::Sense::click()),
                                                )
                                                .clicked()
                                            {
                                                go = Some(station);
                                            }
                                        }
                                    });
                                    if problems > 0 {
                                        ui.label(
                                            RichText::new(format!("{problems} problem(s) to fix in the Ledger"))
                                                .size(crate::theme::text::BODY)
                                                .color(crate::theme::WARNING),
                                        );
                                    }
                                });
                            }
                        });
                    };
                    if stacked {
                        ui.vertical(|ui| columns(ui, left_w, right_w));
                    } else {
                        ui.horizontal_top(|ui| columns(ui, left_w, right_w));
                    }
                });
            },
        );
        if let Some(scene) = open_scene {
            self.xf.station = Station::Stage;
            self.open_scene(scene);
        }
        if let Some(script) = open_script {
            self.xf.station = Station::Code;
            self.run(Act::OpenFile(script));
        }
        if show_problems {
            self.xf.station = Station::Code;
            self.bottom = Bottom::Problems;
            self.show_bottom = true;
        }
        if let Some((file, line)) = open_problem {
            self.xf.station = Station::Code;
            self.run(Act::OpenFile(file.clone()));
            let res: String = res_path(&project, &file);
            self.locate_and_open(&res, line as i64 + 1);
        }
        if new_scene {
            self.dlg = Some(Dlg::NewScene { dir: project.clone(), name: "new_scene".into(), root: if kind == "3D" { 1 } else { 0 } });
        }
        if new_script {
            self.dlg = Some(Dlg::NewScript {
                dir: project.clone(),
                name: "new_script".into(),
                attach: None,
                kind: super::scripts::last_language(),
                template: 0,
            });
        }
        if install_missing {
            if let Some(project) = self.project() {
                let needed = super::hub::needed_kits(&project);
                match super::hub::install_kits(&project, &needed) {
                    Ok(()) => {
                        notify(Level::Success, "Installed the missing packages");
                        self.scan_files();
                    }
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                }
            }
        }
        match pick {
            Some(super::gate::Pick::Game(game)) => self.open_game(game),
            Some(super::gate::Pick::New) => {
                self.xf.x.wizard = Default::default();
                self.xf.x.wizard.open = true;
            }
            Some(super::gate::Pick::BringIn) => {
                crate::ui::files::pick_folder("bring_in_game", crate::ui::files::Dialog::new);
            }
            None => {}
        }
        if let Some(game) = made {
            self.xf.x.wizard = Default::default();
            self.xf.x.gate.games = None;
            self.open_game(game);
        }
        if let Some(folder) = crate::workspace::current_folder()
            && let Some(game) = self.take_brought_in(&folder)
        {
            self.xf.x.gate.games = None;
            self.open_game(game);
        }
        if let Some(station) = go {
            self.xf.station = station;
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/home/tests.rs"]
mod tests;
