// File > Feature usage: what was used in each module and what never was (crate::ui::usage), plus the first-start
// question that turns counting on. Counts stay on this computer; Export writes a file a tester sends by hand, and
// Add tester files merges those files into the view (owner, 2026-12-20).
use super::*;
use crate::ui::usage::{self, Data, Place};
use crate::ui::window;

const ASK_TITLE: &str = "Count which features you use?";
const TITLE: &str = "Feature usage";
// Kiln's own windows by title: controls in them count for Kiln, not for the module under them. A window missing
// here (the update window and module sheets have titles built at run time) files its controls under the module.
pub(super) const KILN_WINDOWS: [&str; 6] =
    [menus::ABOUT_TITLE, menus::PALETTE_TITLE, prefs_window::PREFS_TITLE, ASK_TITLE, TITLE, windows::HELP_TITLE];
const IMPORT_KEY: &str = "usage_import";
const LIST_W: f32 = 260.0;
const BAR_H: f32 = 4.0;
const MARK_SCALE: f32 = 0.42;
const COUNT_W: f32 = 64.0;
const DEFAULT_SIZE: [f32; 2] = [820.0, 560.0];
// Same colour as the Feature usage row in Preferences, where the button leads.
const PREFS_INK: egui::Color32 = theme::GROUP_3;
const ASK_MORE: &str = "You can then see, in File > Feature usage, what you use in each module and what you never touch. \
     Controls named after your files or layers count under a general name, and the counts leave this computer \
     only if you export them. Preferences > Feature usage turns it on or off";
const USED_INK: egui::Color32 = theme::SUCCESS;
// Never used is not a problem, so it gets no warning colour.
const NEVER_INK: egui::Color32 = theme::TEXT_MUTED;
const OPENED_INK: egui::Color32 = theme::GROUP_6;
// Alpha for a bar's empty part and for modules never opened.
const FAINT: u8 = 70;

#[derive(Default)]
pub(super) struct UsageView {
    pub open: bool,
    chosen: Option<String>,
    // Exported files from testers: (file name, counts, shown).
    added: Vec<(String, Data, bool)>,
    hide_mine: bool,
    confirm_reset: bool,
}

// One row of the module list.
struct Row {
    id: String,
    title: String,
    ink: egui::Color32,
    uses: u64,
    used: usize,
    never: usize,
    opened: bool,
}

impl Shell {
    pub(super) fn usage_windows(&mut self, ctx: &egui::Context) {
        self.usage_question(ctx);
        self.usage_take_imports();
        if self.usage.open {
            self.usage_dashboard(ctx);
        }
    }

    fn usage_question(&mut self, ctx: &egui::Context) {
        if self.prefs.usage.is_some() || self.data_dir.is_none() || self.script.is_some() || self.auto_shot.is_some() {
            return;
        }
        let mut answer = None;
        let w = theme::fit_width(ctx, theme::MODAL_W);
        // Opens unasked, once, on first start: the owner wants consent asked before anything is counted
        // (2026-12-20), an exception to "nothing happens unasked". Small, in a corner, and it blocks nothing.
        window::Window::new(ASK_TITLE)
            .collapsible(false)
            .resizable(false)
            .default_width(w)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-theme::SPACE_L, -theme::SPACE_L])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                ui.set_max_width(w);
                ui.label("Count the buttons and shortcuts you use, on this computer only?").on_hover_text(ASK_MORE);
                ui.add_space(theme::SPACE_M);
                ui.horizontal(|ui| {
                    // The safe choice first.
                    if theme::btn_icon(ui, "close", theme::TEXT_MUTED, "No thanks").clicked() {
                        answer = Some(false);
                    }
                    if theme::btn_icon(ui, "check", theme::SUCCESS, "Yes, count").on_hover_text(ASK_MORE).clicked() {
                        answer = Some(true);
                    }
                });
            });
        if let Some(on) = answer {
            self.set_usage(on);
        }
    }

    pub(super) fn set_usage(&mut self, on: bool) {
        self.prefs.usage = Some(on);
        usage::set_on(on);
        if let Some(dir) = &self.data_dir {
            if let Err(e) = self.prefs.save(dir) {
                eprintln!("prefs: {e}");
            }
        }
    }

    fn usage_take_imports(&mut self) {
        let Some(paths) = crate::ui::files::take_many(IMPORT_KEY) else { return };
        for p in paths {
            let name = p.file_stem().map_or_else(|| p.display().to_string(), |s| s.to_string_lossy().into_owned());
            match std::fs::read(&p).map_err(anyhow::Error::from).and_then(|b| Ok(serde_json::from_slice::<Data>(&b)?)) {
                Ok(d) => {
                    self.usage.added.retain(|a| a.0 != name);
                    self.usage.added.push((name, d, true));
                }
                Err(e) => notify(Level::Error, format!("{} is not a feature usage file: {e}", p.display())),
            }
        }
    }

    fn usage_dashboard(&mut self, ctx: &egui::Context) {
        let mine = usage::snapshot();
        let mut data = Data::default();
        if !self.usage.hide_mine {
            data.merge(&mine);
        }
        for (_, d, shown) in &self.usage.added {
            if *shown {
                data.merge(d);
            }
        }
        let rows = usage_rows(&data);
        if self.usage.chosen.is_none() {
            self.usage.chosen = rows.first().map(|r| r.id.clone());
        }
        let mut open = true;
        let counting = usage::is_on();
        let mut to_prefs = false;
        let size = [theme::fit_width(ctx, DEFAULT_SIZE[0]), DEFAULT_SIZE[1]];
        window::Window::new(TITLE).open(&mut open).collapsible(false).default_size(size).show(ctx, |ui| {
            theme::window_heat(ui);
            ui.horizontal(|ui| {
                // Status only: Preferences holds the one switch.
                if counting {
                    status(ui, "check", USED_INK, "Counting");
                } else {
                    status(ui, "close", theme::TEXT_MUTED, "Not counting");
                    if theme::btn_icon(ui, "gear", PREFS_INK, "Turn on in Preferences").clicked() {
                        to_prefs = true;
                    }
                }
                if data.since > 0 {
                    ui.label(egui::RichText::new(format!("Since {}", day_text(data.since))).color(theme::TEXT_MUTED));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.usage_file_buttons(ui, &mine);
                });
            });
            if !self.usage.added.is_empty() {
                self.usage_sources(ui);
            }
            ui.add_space(theme::SPACE_M);
            summary_tiles(ui, &rows);
            ui.add_space(theme::SPACE_M);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(LIST_W);
                    egui::ScrollArea::vertical().id_salt("usage_list").auto_shrink([false, false]).show(ui, |ui| {
                        for r in &rows {
                            if module_row(ui, r, self.usage.chosen.as_deref() == Some(r.id.as_str())).clicked() {
                                self.usage.chosen = Some(r.id.clone());
                            }
                        }
                    });
                });
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt("usage_detail").auto_shrink([false, false]).show(ui, |ui| {
                        if let Some(r) = rows.iter().find(|r| Some(&r.id) == self.usage.chosen.as_ref()) {
                            place_detail(ui, r, data.places.get(&r.id));
                        }
                    });
                });
            });
        });
        if to_prefs {
            self.show_prefs = true;
        }
        if !open {
            self.usage.open = false;
            self.usage.confirm_reset = false;
        }
    }

    fn usage_file_buttons(&mut self, ui: &mut egui::Ui, mine: &Data) {
        if self.usage.confirm_reset {
            if theme::btn(ui, "Delete counts").on_hover_text("Forget everything counted on this computer").clicked() {
                usage::reset();
                self.usage.confirm_reset = false;
            }
            if theme::btn_icon(ui, "close", theme::TEXT_MUTED, "Keep").clicked() {
                self.usage.confirm_reset = false;
            }
        } else if theme::btn(ui, "Reset counts").on_hover_text("Forget everything counted on this computer").clicked() {
            self.usage.confirm_reset = true;
        }
        let busy = crate::ui::files::busy(IMPORT_KEY);
        if theme::enabled_group(ui, !busy, "Files are being opened", |ui| theme::btn_icon(ui, "import", theme::GROUP_6, "Add tester files"))
            .inner
            .on_hover_text("Open feature usage files that testers exported, to see them together")
            .clicked()
        {
            crate::ui::files::pick_many(IMPORT_KEY, || {
                crate::ui::files::Dialog::new().set_title("Feature usage files").add_filter("Feature usage", &["json"]).outside_projects()
            });
        }
        if theme::btn_icon(ui, "export", theme::GROUP_4, "Export counts")
            .on_hover_text("Save this computer's counts as a file you can send. Your own file and layer names are never in it")
            .clicked()
        {
            usage::save();
            match serde_json::to_vec_pretty(mine) {
                Ok(bytes) => crate::ui::files::save(
                    || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export feature usage")
                            .set_file_name("kiln-usage.json")
                            .add_filter("Feature usage", &["json"])
                            .outside_projects()
                    },
                    move |p| {
                        crate::util::files::save_file(p, &bytes)?;
                        Ok(format!("Saved {}", p.display()))
                    },
                ),
                Err(e) => notify(Level::Error, format!("Could not export: {e}")),
            }
        }
    }

    // Which reports the view adds up: this computer and each added file, each one on or off.
    fn usage_sources(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut mine = !self.usage.hide_mine;
            theme::chip_toggle(ui, &mut mine, "This computer");
            self.usage.hide_mine = !mine;
            for (name, _, shown) in &mut self.usage.added {
                theme::chip_toggle(ui, shown, name);
            }
            if theme::btn(ui, "Remove added files").clicked() {
                self.usage.added.clear();
                self.usage.hide_mine = false;
            }
        });
    }
}

// Modules first by how much they were used, then the ones never opened; Kiln's own windows and Home stay in it.
fn usage_rows(data: &Data) -> Vec<Row> {
    let mut ids: Vec<&str> = suite::MODULES.iter().filter(|m| suite::built(m.id) && !suite::hidden(m.id)).map(|m| m.id).collect();
    ids.push(usage::HOME);
    ids.push(usage::KILN);
    for id in data.places.keys() {
        if !ids.contains(&id.as_str()) {
            ids.push(id);
        }
    }
    let mut rows: Vec<Row> = ids
        .into_iter()
        .map(|id| {
            let p = data.places.get(id);
            let title = match id {
                usage::HOME => "Home".to_string(),
                usage::KILN => "Kiln windows".to_string(),
                _ => suite::module(id).map_or_else(|| id.to_string(), |m| m.title.to_string()),
            };
            Row {
                id: id.to_string(),
                title,
                ink: hearth::glaze(id),
                uses: p.map_or(0, |p| p.used.values().map(|c| c.total()).sum()),
                used: p.map_or(0, |p| p.used.len()),
                never: p.map_or(0, |p| p.never_used().len()),
                opened: p.is_some_and(|p| p.opens > 0 || !p.used.is_empty()),
            }
        })
        .collect();
    rows.sort_by(|a, b| b.opened.cmp(&a.opened).then(b.uses.cmp(&a.uses)).then(a.title.cmp(&b.title)));
    rows
}

fn summary_tiles(ui: &mut egui::Ui, rows: &[Row]) {
    let modules: Vec<&Row> = rows.iter().filter(|r| r.id != usage::HOME && r.id != usage::KILN).collect();
    let opened = modules.iter().filter(|r| r.opened).count();
    let used: usize = rows.iter().map(|r| r.used).sum();
    let never: usize = rows.iter().map(|r| r.never).sum();
    ui.columns(3, |cols| {
        tile(&mut cols[0], "eye", OPENED_INK, &format!("{opened} of {}", modules.len()), "modules opened");
        tile(&mut cols[1], "check", USED_INK, &used.to_string(), "features used");
        tile(&mut cols[2], "dashed", NEVER_INK, &never.to_string(), "shown but never used");
    });
}

fn status(ui: &mut egui::Ui, glyph: &str, ink: egui::Color32, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(theme::text::ICON, theme::text::ICON), egui::Sense::hover());
    theme::glyph(ui.painter(), glyph, r.center(), ink);
    ui.label(egui::RichText::new(text).color(theme::TEXT_SECONDARY));
}

fn tile(ui: &mut egui::Ui, glyph: &str, ink: egui::Color32, value: &str, caption: &str) {
    // DOCK, not CONTROL: a tile is a number to read, not something to press.
    egui::Frame::new().fill(theme::DOCK).corner_radius(theme::size::GAP_S).inner_margin(theme::SPACE_M).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(theme::text::ICON, theme::text::ICON), egui::Sense::hover());
            theme::glyph(ui.painter(), glyph, r.center(), ink);
            ui.label(egui::RichText::new(value).size(theme::text::HEADING).color(theme::TEXT));
        });
        ui.label(egui::RichText::new(caption).color(theme::TEXT_SECONDARY));
    });
}

fn module_row(ui: &mut egui::Ui, r: &Row, chosen: bool) -> egui::Response {
    let size = vec2(ui.available_width(), theme::size::ROW_TALL);
    let (rect, resp) = crate::theme::kit::hand_drawn_selected(ui, size, egui::Sense::click(), &r.title, chosen);
    let p = ui.painter();
    if chosen {
        let (fill, edge) = theme::selected_row_rects(rect, rect.left(), rect.right());
        p.rect_filled(fill, theme::size::GAP_S, theme::SELECTED);
        p.rect_filled(edge, theme::size::GAP_S, theme::TEXT_SECONDARY);
    } else if resp.hovered() {
        p.rect_filled(rect, theme::size::GAP_S, theme::HOVER);
    }
    let ink = if r.opened { r.ink } else { theme::a(r.ink, FAINT) };
    let mark_at = egui::pos2(rect.left() + theme::size::ROW_TALL / 2.0, rect.center().y);
    hearth::mark(p, &r.id, mark_at, MARK_SCALE, ink);
    let text_x = rect.left() + theme::size::ROW_TALL + theme::SPACE_S;
    let font = egui::FontId::proportional(theme::text::BODY);
    p.text(
        egui::pos2(text_x, rect.center().y - BAR_H),
        egui::Align2::LEFT_CENTER,
        &r.title,
        font.clone(),
        if r.opened { theme::TEXT } else { theme::TEXT_MUTED },
    );
    let right = if r.opened { format!("{}", r.uses) } else { "never opened".to_string() };
    p.text(
        egui::pos2(rect.right() - theme::SPACE_M, rect.center().y - BAR_H),
        egui::Align2::RIGHT_CENTER,
        right,
        egui::FontId::proportional(theme::text::SMALL),
        theme::TEXT_MUTED,
    );
    let shown = r.used + r.never;
    if shown > 0 {
        let bar = egui::Rect::from_min_max(
            egui::pos2(text_x, rect.center().y + BAR_H),
            egui::pos2(rect.right() - theme::SPACE_M, rect.center().y + BAR_H * 2.0),
        );
        p.rect_filled(bar, BAR_H / 2.0, theme::a(NEVER_INK, FAINT));
        let mut done = bar;
        done.set_width(bar.width() * r.used as f32 / shown as f32);
        p.rect_filled(done, BAR_H / 2.0, r.ink);
    }
    resp.on_hover_text(format!("{} used, {} shown but never used", r.used, r.never))
}

fn place_detail(ui: &mut egui::Ui, r: &Row, place: Option<&Place>) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(theme::size::ROW_TALL, theme::size::ROW_TALL), egui::Sense::hover());
        hearth::mark(ui.painter(), &r.id, rect.center(), MARK_SCALE, r.ink);
        ui.label(egui::RichText::new(&r.title).size(theme::text::HEADING).color(theme::TEXT));
    });
    let Some(p) = place.filter(|_| r.opened) else {
        ui.label(egui::RichText::new("Never opened.").color(theme::TEXT_MUTED));
        return;
    };
    ui.label(egui::RichText::new(format!("Opened {} times  ·  {}", p.opens, time_text(p.seconds))).color(theme::TEXT_SECONDARY));
    ui.add_space(theme::SPACE_M);
    theme::section_title(ui, &format!("Used ({})", p.used.len()));
    let mut used: Vec<(&String, &usage::Count)> = p.used.iter().collect();
    used.sort_by(|a, b| b.1.total().cmp(&a.1.total()).then(a.0.cmp(b.0)));
    let most = used.first().map_or(1, |u| u.1.total()).max(1);
    for (label, c) in used {
        ui.horizontal(|ui| {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), theme::size::ROW), egui::Sense::hover());
            let pnt = ui.painter();
            let bar_w = (rect.width() - COUNT_W) * c.total() as f32 / most as f32;
            let bar = egui::Rect::from_min_size(rect.min, vec2(bar_w, rect.height())).shrink2(vec2(0.0, theme::SPACE_XS));
            pnt.rect_filled(bar, theme::size::GAP_S, theme::a(r.ink, FAINT));
            pnt.text(
                egui::pos2(rect.left() + theme::SPACE_M, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(theme::text::BODY),
                theme::TEXT,
            );
            pnt.text(
                egui::pos2(rect.right() - theme::SPACE_S, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                c.total().to_string(),
                egui::FontId::proportional(theme::text::BODY),
                theme::TEXT_SECONDARY,
            );
            let keys = if c.keys > 0 { format!(", {} from the keyboard", c.keys) } else { String::new() };
            let changes = if c.changes > 0 { format!(", {} value changes", c.changes) } else { String::new() };
            resp.on_hover_text(format!("{} clicks{keys}{changes}; last used {}", c.clicks, day_text(c.last)));
        });
    }
    let never = p.never_used();
    if !never.is_empty() {
        ui.add_space(theme::SPACE_M);
        theme::section_title(ui, &format!("Shown but never used ({})", never.len()));
        // Plain wrapped text: boxes would read as buttons.
        ui.label(egui::RichText::new(never.join("  ·  ")).color(theme::TEXT_SECONDARY));
    }
}

fn day_text(unix: i64) -> String {
    crate::util::time::ymd(unix.div_euclid(86_400))
}

fn time_text(seconds: f64) -> String {
    let minutes = (seconds / 60.0).round() as u64;
    match minutes {
        0 => "under a minute".to_string(),
        m if m < 60 => format!("{m} min"),
        m => format!("{} h {:02} min", m / 60, m % 60),
    }
}
