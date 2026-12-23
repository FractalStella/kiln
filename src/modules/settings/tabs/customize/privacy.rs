//! Settings' "Privacy" page: the switch for counting which features are used (`crate::ui::usage`), and what was counted.
//! Counts stay on this computer; Export writes a file a tester sends by hand, and Add tester files merges those files
//! into the view (owner, 2026-12-20).
use crate::modules::settings::CountUsage;
use crate::modules::{Level, mailbox, notify};
use crate::theme::{self, kit};
use crate::ui::dialog::{self, Answer};
use crate::ui::menu;
use crate::ui::usage::{self, Data, Place};
use crate::{hearth, suite};
use eframe::egui::{self, vec2};

const IMPORT_KEY: &str = "usage_import";
const LIST_W: f32 = 260.0;
const BAR_H: f32 = 4.0;
const MARK_SCALE: f32 = 0.42;
const COUNT_W: f32 = 64.0;
const USED_INK: egui::Color32 = theme::SUCCESS;
// Never used is not a problem, so it gets no warning colour.
const NEVER_INK: egui::Color32 = theme::TEXT_MUTED;
const OPENED_INK: egui::Color32 = theme::GROUP_6;
// Alpha for a bar's empty part and for modules never opened.
const FAINT: u8 = 70;

#[derive(Default)]
pub(super) struct Privacy {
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

impl Privacy {
    pub(super) fn ui(&mut self, ui: &mut egui::Ui) {
        self.take_imports();
        theme::section(ui, "Feature usage");
        kit::form_row(ui, "Count what I use", "The buttons and shortcuts you use, by name", |ui| {
            let mut counting = usage::is_on();
            if kit::switch(ui, &mut counting, "", "Count which features you use").changed() {
                mailbox::send(CountUsage(counting));
            }
            menu::more(ui, "Export, add or reset counts", |ui| self.file_rows(ui));
        });
        let about =
            "Shows which features of Kiln you use and which you never touch. The counts stay on this computer unless you export them.";
        ui.add(egui::Label::new(egui::RichText::new(about).color(theme::TEXT_MUTED)).wrap());
        self.ask_reset(ui.ctx());
        if !self.added.is_empty() {
            self.sources(ui);
        }
        let mut data = Data::default();
        if !self.hide_mine {
            data.merge(&usage::snapshot());
        }
        for (_, d, _) in self.added.iter().filter(|a| a.2) {
            data.merge(d);
        }
        if !usage::is_on() && data.places.is_empty() {
            return;
        }
        let rows = usage_rows(&data);
        if self.chosen.is_none() {
            self.chosen = rows.first().map(|r| r.id.clone());
        }
        if data.since > 0 {
            theme::section(ui, &format!("Since {}", day_text(data.since)));
        } else {
            theme::section(ui, "Counts");
        }
        summary_tiles(ui, &rows);
        ui.add_space(theme::SPACE_M);
        let names = LIST_W.min(ui.available_width() / 2.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(names, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                for r in &rows {
                    if module_row(ui, r, self.chosen.as_deref() == Some(r.id.as_str())).clicked() {
                        self.chosen = Some(r.id.clone());
                    }
                }
            });
            ui.vertical(|ui| {
                if let Some(r) = rows.iter().find(|r| Some(&r.id) == self.chosen.as_ref()) {
                    place_detail(ui, r, data.places.get(&r.id));
                }
            });
        });
    }

    fn take_imports(&mut self) {
        let Some(paths) = crate::ui::files::take_many(IMPORT_KEY) else { return };
        for p in paths {
            let name = p.file_stem().map_or_else(|| p.display().to_string(), |s| s.to_string_lossy().into_owned());
            match std::fs::read(&p).map_err(anyhow::Error::from).and_then(|b| Ok(serde_json::from_slice::<Data>(&b)?)) {
                Ok(d) => {
                    self.added.retain(|a| a.0 != name);
                    self.added.push((name, d, true));
                }
                Err(e) => notify(Level::Error, format!("{} is not a feature usage file: {e}", p.display())),
            }
        }
    }

    fn ask_reset(&mut self, ctx: &egui::Context) {
        if !self.confirm_reset {
            return;
        }
        let answer = dialog::confirm(ctx, "Reset the counts?", "Everything counted on this computer is forgotten.", "Reset counts");
        if answer == Answer::Main {
            usage::reset();
        }
        self.confirm_reset = answer.waiting();
    }

    /// What is needed rarely: files for and from testers, and starting over.
    fn file_rows(&mut self, ui: &mut egui::Ui) {
        let export = menu::item(ui, "export", "Export counts…")
            .on_hover_text("Save this computer's counts as a file you can send. Your own file and layer names are never in it");
        if export.clicked() {
            export_counts();
            ui.close();
        }
        let add = menu::item_if(ui, !crate::ui::files::busy(IMPORT_KEY), "plus", "Add tester files…")
            .on_disabled_hover_text("Files are being opened")
            .on_hover_text("Open feature usage files that testers exported, to see them together");
        if add.clicked() {
            crate::ui::files::pick_many(IMPORT_KEY, || {
                crate::ui::files::Dialog::new().set_title("Feature usage files").add_filter("Feature usage", &["json"]).outside_projects()
            });
            ui.close();
        }
        if menu::item(ui, "reset", "Reset counts…").on_hover_text("Forget everything counted on this computer").clicked() {
            self.confirm_reset = true;
            ui.close();
        }
    }

    // Which reports the view adds up: this computer and each added file, each one on or off.
    fn sources(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut mine = !self.hide_mine;
            kit::switch(ui, &mut mine, "This computer", "");
            self.hide_mine = !mine;
            for (name, _, shown) in &mut self.added {
                kit::switch(ui, shown, name, "");
            }
            if theme::btn(ui, "Remove added files").clicked() {
                self.added.clear();
                self.hide_mine = false;
            }
        });
    }
}

fn export_counts() {
    usage::save();
    match serde_json::to_vec_pretty(&usage::snapshot()) {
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
        tile(&mut cols[0], "chart", OPENED_INK, &format!("{opened} of {}", modules.len()), "modules opened");
        tile(&mut cols[1], "check", USED_INK, &used.to_string(), "features used");
        tile(&mut cols[2], "dashed", NEVER_INK, &never.to_string(), "shown but never used");
    });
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
    theme::look::row(p, rect, theme::look::State::of(&resp, chosen));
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
            let changes = if c.changes > 0 { crate::util::text::pl(format!(", {} value change(s)", c.changes)) } else { String::new() };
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
