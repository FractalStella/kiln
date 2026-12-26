use super::forge::{self, Station};
use super::*;
use eframe::egui::{Align2, FontId, Rect, RichText, Stroke, vec2};
const NARROW: f32 = 780.0;
/// How many changed files and problems the home lists.
const SHOWN: usize = 8;

pub(super) fn main_scene(project: &Path) -> Option<String> {
    let config: String = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE)).ok()?;
    let value: &str = config.lines().find_map(|line| line.trim().strip_prefix("run/main_scene="))?;
    Some(value.trim().trim_matches('"').to_string())
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(crate::theme::text::SMALL).strong().color(theme::TEXT_MUTED));
}

fn row_frame(ui: &mut egui::Ui, height: f32) -> (Rect, egui::Response, egui::Painter) {
    let (rect, response): (Rect, egui::Response) =
        crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), height), egui::Sense::click(), "Home row");
    let painter: egui::Painter = ui.painter().clone();
    if response.hovered() {
        painter.rect_filled(rect, 6.0, theme::DOCK);
    }
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, theme::CONTROL));
    (rect, response, painter)
}

impl Engine {
    pub(super) fn project_home(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self.project() else { return };
        // The name the game gives itself (game.kgame), as in the switcher's list; the folder name if it has none.
        let name: String = crate::workspace::godot_name(&project)
            .unwrap_or_else(|| project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let heat: forge::Heat = self.xf.heat.clone();
        let now: u64 = forge::secs(std::time::SystemTime::now());
        let content_on: bool = self.content_installed();
        let recent_scenes: Vec<PathBuf> = self.recent_scenes();
        // A game always has files, so an empty list is one that is still being read.
        let listed: bool = !self.files.is_empty();
        // game.kgame is on disk: read it every two seconds, not every frame.
        let main: Option<String> = {
            let key = egui::Id::unique(("home_main_scene", &project));
            let at = ui.input(|i| i.time);
            match ui.data(|d| d.get_temp::<(f64, Option<String>)>(key)) {
                Some((when, main)) if at - when < 2.0 => main,
                _ => {
                    let main = main_scene(&project);
                    ui.data_mut(|d| d.insert_temp(key, (at, main.clone())));
                    main
                }
            }
        };
        let kind: &'static str = super::start::project_kind(&project);
        let engine_ready: bool = self.host.as_ref().is_some_and(|host| host.is_ready());
        if self.xf.x.home_lint_at.map_or(true, |t| t.elapsed() > Duration::from_secs(4)) && engine_ready {
            self.xf.x.home_lint_at = Some(Instant::now());
            self.lint_project();
        }
        let mut open_problem: Option<(PathBuf, u32)> = None;
        let mut go: Option<Station> = None;
        let mut pick: Option<super::gate::Pick> = None;
        let mut made: Option<PathBuf> = None;
        let mut install_missing: bool = false;
        let mut open_scene: Option<String> = None;
        let mut new_scene: bool = false;
        let mut open_changed: Option<PathBuf> = None;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(theme::DOCK).inner_margin(egui::Margin::same(22))).show(ui, |ui| {
            crate::wallpaper::draw_here(ui, ui.max_rect());
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let beside: f32 = (ui.available_width() - 380.0).max(220.0).min(ui.available_width());
                    ui.vertical(|ui| {
                        ui.set_max_width(beside);
                        pick = self.game_switcher(ui, &name);
                        ui.add_space(crate::theme::size::GAP_S);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = crate::theme::size::GAP_M;
                            if !kind.is_empty() {
                                crate::theme::kit::chip(ui, kind, theme::TEXT_SECONDARY);
                            }
                        });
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
                    ui.add_space(crate::theme::size::GAP_L);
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
                ui.add_space(crate::theme::size::GAP_L);
                let latest: Option<&PathBuf> = recent_scenes.first();
                if latest.is_some() || !listed {
                    ui.scope(|ui| {
                        // While the list is read this only keeps its place.
                        if !listed {
                            ui.set_invisible();
                        }
                        let relative: String = latest.map(|scene| res_path(&project, scene)).unwrap_or_default();
                        let edited: u64 =
                            latest.and_then(|scene| std::fs::metadata(scene).and_then(|meta| meta.modified()).ok()).map_or(0, forge::secs);
                        ui.label(RichText::new("Continue").size(crate::theme::text::SMALL).color(theme::TEXT));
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
                        ui.add_space(crate::theme::size::GAP_M);
                        if theme::primary_button(ui, "", "Open scene", "Open this scene").clicked() {
                            open_scene = Some(relative);
                        }
                    });
                } else {
                    ui.label(RichText::new("Make your first scene").size(crate::theme::text::HEADING).strong().color(theme::TEXT));
                    ui.add_space(crate::theme::size::GAP_M);
                    if theme::primary_button(ui, "", "+ New scene", "Make a scene (Ctrl+N)").clicked() {
                        new_scene = true;
                    }
                }
                ui.add_space(18.0);
                let total: f32 = ui.available_width();
                let stacked: bool = total < NARROW;
                let left_w: f32 = if stacked { total } else { (total - 22.0) * 0.57 };
                let right_w: f32 = if stacked { total } else { total - 22.0 - left_w };
                let mut columns = |ui: &mut egui::Ui, left_w: f32, right_w: f32| {
                    ui.allocate_ui_with_layout(vec2(left_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(left_w);
                        ui.horizontal(|ui| {
                            ui.set_min_height(crate::theme::ROW_H);
                            heading(ui, "Recent scenes");
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if theme::btn_icon(ui, "plus", "New scene  Ctrl N").clicked() {
                                    new_scene = true;
                                }
                            });
                        });
                        ui.add_space(crate::theme::size::GAP_S);
                        if recent_scenes.is_empty() {
                            crate::theme::empty_note(ui, "nodes", if listed { "No scenes yet" } else { "Looking for scenes" }, "");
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
                                    "main scene",
                                    FontId::proportional(crate::theme::text::SMALL),
                                    theme::ACCENT,
                                );
                            }
                            painter.text(
                                rect.left_center() + vec2(10.0, 11.0),
                                Align2::LEFT_CENTER,
                                relative.trim_start_matches("res://"),
                                FontId::proportional(crate::theme::text::SMALL),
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
                    });
                    if !stacked {
                        ui.add_space(22.0);
                    } else {
                        ui.add_space(18.0);
                    }
                    ui.allocate_ui_with_layout(vec2(right_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(right_w);
                        ui.horizontal(|ui| {
                            ui.set_min_height(crate::theme::ROW_H);
                            heading(ui, "Changed files");
                        });
                        ui.add_space(crate::theme::size::GAP_S);
                        ui.label(
                            RichText::new(if heat.last_fire == 0 {
                                "Never exported".to_string()
                            } else {
                                format!("Since the last export, {}", crate::util::time::ago(heat.last_fire as i64, now as i64))
                            })
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_MUTED),
                        );
                        if heat.hot.is_empty() {
                            crate::theme::empty_note(ui, "script", "Nothing changed", "");
                        }
                        for (rel, station, changed) in heat.hot.iter().take(SHOWN) {
                            let (rect, response, painter) = row_frame(ui, crate::theme::ROW_H);
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, rel.clone()));
                            let age = painter.text(
                                rect.right_center() - vec2(10.0, 0.0),
                                Align2::RIGHT_CENTER,
                                crate::util::time::ago(*changed as i64, now as i64),
                                FontId::proportional(crate::theme::text::BODY),
                                theme::TEXT_MUTED,
                            );
                            theme::text_fit(
                                &painter,
                                rect.left_center() + vec2(10.0, 0.0),
                                Align2::LEFT_CENTER,
                                rel,
                                FontId::proportional(crate::theme::text::BODY),
                                theme::TEXT,
                                age.left() - rect.left() - 20.0,
                                false,
                            );
                            if response.clicked() {
                                // Game data and events have their own pages; any other file opens itself.
                                let data = rel.starts_with("kiln") || rel.starts_with("events") || rel.ends_with(".inkjson");
                                if data && forge::is_content(*station) && !content_on {
                                    go = Some(Station::Systems);
                                } else if data {
                                    go = Some(*station);
                                } else {
                                    open_changed = Some(project.join(rel));
                                }
                            }
                        }
                        if heat.hot.len() > SHOWN {
                            ui.label(
                                RichText::new(format!("and {} more", heat.hot.len() - SHOWN))
                                    .size(crate::theme::text::SMALL)
                                    .color(theme::TEXT_MUTED),
                            );
                        }
                        if !self.project_diags.is_empty() {
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                ui.set_min_height(crate::theme::ROW_H);
                                heading(ui, "Problems");
                            });
                            let mut rows: Vec<&(PathBuf, crate::gdscript::Diag)> = self.project_diags.iter().collect();
                            rows.sort_by_key(|(_, d)| d.warn);
                            for (path, d) in rows.into_iter().take(SHOWN) {
                                ui.horizontal(|ui| {
                                    theme::icon_mark(
                                        ui,
                                        if d.warn { "warning" } else { "error" },
                                        if d.warn { crate::theme::WARNING } else { crate::theme::DANGER },
                                    );
                                    let name: String = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                    let text: String = format!("{name}:{}  {}", d.line + 1, d.display());
                                    if ui
                                        .add(
                                            egui::Label::new(RichText::new(text).size(crate::theme::text::BODY).color(theme::TEXT))
                                                .truncate()
                                                .sense(egui::Sense::click()),
                                        )
                                        .on_hover_text(d.display())
                                        .clicked()
                                    {
                                        open_problem = Some((path.clone(), d.line));
                                    }
                                });
                            }
                            if self.project_diags.len() > SHOWN {
                                ui.label(
                                    RichText::new(format!("and {} more in the Problems panel", self.project_diags.len() - SHOWN))
                                        .size(crate::theme::text::SMALL)
                                        .color(theme::TEXT_MUTED),
                                );
                            }
                        }
                    });
                };
                if stacked {
                    ui.vertical(|ui| columns(ui, left_w, right_w));
                } else {
                    ui.horizontal_top(|ui| columns(ui, left_w, right_w));
                }
            });
        });
        if let Some(scene) = open_scene {
            self.xf.station = Station::Stage;
            self.open_scene(scene);
        }
        match open_changed {
            Some(path) if path.extension().is_some_and(|e| e == "tscn" || e == "scn") => {
                self.xf.station = Station::Stage;
                self.open_scene(res_path(&project, &path));
            }
            Some(path) => self.run(Act::OpenFile(path)),
            None => {}
        }
        if let Some((file, line)) = open_problem {
            self.run(Act::OpenAt(file, line, 0));
        }
        if new_scene {
            self.dlg = Some(Dlg::NewScene { dir: self.scenes_dir(), name: "new_scene".into(), root: if kind == "3D" { 1 } else { 0 } });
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
            && let Some(game) = self.take_brought_in(ui.ctx(), &folder)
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
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/home/tests.rs"]
mod tests;
