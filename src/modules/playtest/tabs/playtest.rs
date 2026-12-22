use crate::formats::csv::write_csv;
use crate::ui::window;
use crate::{
    modules::{Level, Tab, TabCtx, mailbox, notify},
    theme,
};
use eframe::egui::{self, Color32, Rect, vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

const KINDS: [&str; 4] = ["Bug", "Feedback", "Idea", "Crash"];
const SEVERITY: [&str; 4] = ["Low", "Normal", "High", "Blocker"];
const STATUS: [&str; 4] = ["New", "Confirmed", "Fixed", "Won't fix"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Report {
    id: u32,
    title: String,
    kind: u8,
    severity: u8,
    status: u8,
    build: String,
    tester: String,
    steps: String,
    notes: String,
    shots: Vec<u32>,
    date: String,
    sent: bool,
    tags: Vec<String>,
    expected: String,
    system: String,
    step_shots: Vec<u32>,
    expected_shots: Vec<u32>,
}
impl Default for Report {
    fn default() -> Self {
        Report {
            id: 0,
            title: String::new(),
            kind: 0,
            severity: 1,
            status: 0,
            build: String::new(),
            tester: String::new(),
            steps: String::new(),
            notes: String::new(),
            shots: vec![],
            date: String::new(),
            sent: false,
            tags: vec![],
            expected: String::new(),
            system: String::new(),
            step_shots: vec![],
            expected_shots: vec![],
        }
    }
}
impl Report {
    fn pictures(&self, slot: u8) -> &Vec<u32> {
        match slot {
            1 => &self.step_shots,
            2 => &self.expected_shots,
            _ => &self.shots,
        }
    }
    fn pictures_mut(&mut self, slot: u8) -> &mut Vec<u32> {
        match slot {
            1 => &mut self.step_shots,
            2 => &mut self.expected_shots,
            _ => &mut self.shots,
        }
    }
    fn all_pictures(&self) -> impl Iterator<Item = u32> + '_ {
        (0..3).flat_map(|k| self.pictures(k).iter().copied())
    }
}
fn this_computer() -> String {
    let name = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string()))
        .unwrap_or_else(|| std::env::consts::OS.to_string());
    format!(
        "OS: {name} ({})\nCPU threads: {}\nGraphics: \nScreen: \nController or keyboard: ",
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(0, |n| n.get())
    )
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Doc {
    reports: Vec<Report>,
    next: u32,
    next_shot: u32,
}
struct Shot {
    png: Arc<Vec<u8>>,
    rgba: Arc<Vec<u8>>,
    w: u32,
    h: u32,
    tex: Option<egui::TextureHandle>,
}

pub struct Playtest {
    doc: Doc,
    seen: Doc,
    rev: u64,
    shots: HashMap<u32, Shot>,
    sel: Option<u32>,
    filter: String,
    kind_f: Option<u8>,
    status_f: Option<u8>,
    view: Option<u32>,
    todo: Vec<&'static str>,
    open_f: u8,
    quick: String,
    quick_shots: Vec<(u32, u32, Vec<u8>)>,
    focus_quick: bool,
    flash: Option<(u32, f64)>,
    into: u8,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Playtest::fresh())
}
fn today() -> String {
    let (y, m, d) = crate::util::time::today();
    format!("{y:04}-{m:02}-{d:02}")
}
fn sev_col(s: u8) -> Color32 {
    [theme::TEXT_MUTED, theme::TEXT_SECONDARY, theme::WARNING, theme::DANGER][(s as usize).min(3)]
}

impl Playtest {
    fn fresh() -> Playtest {
        Playtest {
            doc: Doc::default(),
            seen: Doc::default(),
            rev: 0,
            shots: HashMap::new(),
            sel: None,
            filter: String::new(),
            kind_f: None,
            status_f: None,
            view: None,
            todo: vec![],
            open_f: 0,
            quick: String::new(),
            quick_shots: vec![],
            focus_quick: false,
            flash: None,
            into: 0,
        }
    }
    fn cur(&mut self) -> Option<&mut Report> {
        let id = self.sel?;
        self.doc.reports.iter_mut().find(|r| r.id == id)
    }
    fn shown(&self) -> Vec<usize> {
        let f = self.filter.trim().to_lowercase();
        (0..self.doc.reports.len())
            .filter(|k| {
                let r = &self.doc.reports[*k];
                self.kind_f.is_none_or(|x| r.kind == x)
                    && self.status_f.is_none_or(|x| r.status == x)
                    && (self.open_f == 2 || (r.status < 2) == (self.open_f == 0))
                    && (f.is_empty()
                        || r.title.to_lowercase().contains(&f)
                        || r.notes.to_lowercase().contains(&f)
                        || r.tester.to_lowercase().contains(&f)
                        || r.build.to_lowercase().contains(&f)
                        || r.tags.iter().any(|t| t.to_lowercase().contains(f.trim_start_matches('#'))))
            })
            .collect()
    }
    fn add_shot(&mut self, w: u32, h: u32, rgba: Vec<u8>) {
        let Some(id) = self.sel else {
            notify(Level::Info, "Pick or add a report first, then add its screenshot");
            return;
        };
        self.doc.next_shot += 1;
        let n = self.doc.next_shot;
        let png = crate::imgfmt::png(w, h, &rgba, image::ExtendedColorType::Rgba8).unwrap_or_default();
        self.shots.insert(n, Shot { png: Arc::new(png), rgba: Arc::new(rgba), w, h, tex: None });
        let slot = self.into;
        if let Some(r) = self.doc.reports.iter_mut().find(|r| r.id == id) {
            r.pictures_mut(slot).push(n);
        }
    }
    fn quick_add(&mut self) -> Option<u32> {
        let r = quick_parse(&self.quick, self.doc.reports.iter().max_by_key(|r| r.id));
        if r.title.is_empty() && self.quick_shots.is_empty() {
            return None;
        }
        self.doc.next += 1;
        let id = self.doc.next;
        self.doc
            .reports
            .insert(0, Report { id, date: today(), title: if r.title.is_empty() { "Screenshot".into() } else { r.title.clone() }, ..r });
        let keep = self.sel;
        self.sel = Some(id);
        for (w, h, px) in std::mem::take(&mut self.quick_shots) {
            self.add_shot(w, h, px);
        }
        self.sel = keep;
        self.quick.clear();
        if !self.shown().iter().any(|k| self.doc.reports[*k].id == id) {
            self.open_f = 0;
            self.filter.clear();
            self.kind_f = None;
            self.status_f = None;
        }
        Some(id)
    }
    fn add_shot_file(&mut self, p: &std::path::Path) -> bool {
        match std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)) {
            Some((w, h, px)) => {
                self.add_shot(w, h, px);
                true
            }
            None => false,
        }
    }
    fn markdown(&self) -> String {
        let mut o = String::from("# Playtest reports\n\n");
        for r in &self.doc.reports {
            o += &format!(
                "## {} {}\n\n- Kind: {}\n- Severity: {}\n- Status: {}\n- Build: {}\n- Tester: {}\n- Date: {}\n\n",
                if r.title.is_empty() { "Untitled" } else { &r.title },
                "",
                KINDS[r.kind as usize % 4],
                SEVERITY[r.severity as usize % 4],
                STATUS[r.status as usize % 4],
                r.build,
                r.tester,
                r.date
            );
            if !r.steps.trim().is_empty() {
                o += &format!("Steps to reproduce:\n\n{}\n\n", r.steps.trim());
            }
            if !r.expected.trim().is_empty() {
                o += &format!("Expected:\n\n{}\n\n", r.expected.trim());
            }
            if !r.system.trim().is_empty() {
                o += &format!("System:\n\n{}\n\n", r.system.trim());
            }
            if !r.notes.trim().is_empty() {
                o += &format!("{}\n\n", r.notes.trim());
            }
        }
        o
    }
    fn csv(&self) -> String {
        let mut rows = vec![
            ["Title", "Kind", "Severity", "Status", "Build", "Tester", "Date", "Steps", "Notes", "Screenshots", "Expected", "System"]
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
        ];
        for r in &self.doc.reports {
            rows.push(vec![
                r.title.clone(),
                KINDS[r.kind as usize % 4].into(),
                SEVERITY[r.severity as usize % 4].into(),
                STATUS[r.status as usize % 4].into(),
                r.build.clone(),
                r.tester.clone(),
                r.date.clone(),
                r.steps.clone(),
                r.notes.clone(),
                r.all_pictures().count().to_string(),
                r.expected.clone(),
                r.system.clone(),
            ]);
        }
        write_csv(&rows)
    }
    fn send(&mut self, k: usize) {
        let r = &self.doc.reports[k];
        let text = format!(
            "{}\n\n**Severity:** {}  **Build:** {}  **Tester:** {}\n\n{}{}",
            KINDS[r.kind as usize % 4],
            SEVERITY[r.severity as usize % 4],
            r.build,
            r.tester,
            [("Steps", &r.steps), ("Expected", &r.expected), ("System", &r.system)]
                .iter()
                .filter(|x| !x.1.trim().is_empty())
                .map(|x| format!("{}:\n{}\n\n", x.0, x.1.trim()))
                .collect::<String>(),
            r.notes.trim()
        );
        let label = if r.kind == 0 || r.kind == 3 { "Bug" } else { "" };
        mailbox::post("board", "card", serde_json::json!({ "title": if r.title.is_empty() { "Playtest report" } else { r.title.as_str() }, "text": text, "label": label, "priority": if r.severity >= 2 { 2 } else { 1 } }).to_string());
        self.doc.reports[k].sent = true;
    }
    fn run(&mut self, what: &str) {
        match what {
            "new" => {
                self.doc.next += 1;
                let id = self.doc.next;
                self.doc.reports.insert(0, Report { id, title: "New report".into(), date: today(), ..Report::default() });
                self.sel = Some(id);
            }
            "delete" => {
                if let Some(id) = self.sel.take() {
                    if let Some(k) = self.doc.reports.iter().position(|r| r.id == id) {
                        let r = self.doc.reports.remove(k);
                        for s in r.all_pictures() {
                            self.shots.remove(&s);
                        }
                    }
                }
            }
            "shot" => crate::ui::files::pick_many("pt_shots", || {
                crate::ui::files::Dialog::new().set_title("Screenshots for this report").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "paste" => match arboard::Clipboard::new().and_then(|mut c| c.get_image()) {
                Ok(i) => {
                    let (w, h) = (i.width as u32, i.height as u32);
                    self.add_shot(w, h, i.bytes.into_owned());
                }
                Err(_) => notify(Level::Info, "There is no picture on the clipboard"),
            },
            "send" => {
                if let Some(id) = self.sel {
                    if let Some(k) = self.doc.reports.iter().position(|r| r.id == id) {
                        self.send(k);
                        notify(Level::Success, "Sent to Board as a card (open Kiln Board to see it)");
                    }
                }
            }
            "sendall" => {
                let ks: Vec<usize> =
                    (0..self.doc.reports.len()).filter(|k| !self.doc.reports[*k].sent && self.doc.reports[*k].status < 2).collect();
                let n = ks.len();
                for k in ks {
                    self.send(k);
                }
                notify(Level::Success, format!("Sent {n} open {} to Board", if n == 1 { "report" } else { "reports" }));
            }
            "md" => {
                let b = self.markdown().into_bytes();
                crate::ui::files::save_bytes(
                    || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export reports as Markdown")
                            .add_filter("Markdown", &["md"])
                            .set_file_name("playtest.md")
                    },
                    b,
                );
            }
            "csv" => {
                let b = self.csv().into_bytes();
                crate::ui::files::save_bytes(
                    || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export reports as CSV")
                            .add_filter("CSV", &["csv"])
                            .set_file_name("playtest.csv")
                    },
                    b,
                );
            }
            _ => {}
        }
    }

    fn quick_ui(&mut self, ui: &mut egui::Ui, quick_id: egui::Id) {
        ui.vertical(|ui| {
            let te = crate::theme::kit::TextEdit::singleline(&mut self.quick).id(quick_id).hint_text("Report a bug…").desired_width(f32::INFINITY).margin(egui::Margin::symmetric(8, 6));
            let resp = ui.add(te).on_hover_text("Type what happened and press Enter: it is added as an open report.\n!high / !blocker / !low = severity · #bug #idea #feedback #crash = kind · other #words = tags · @name = tester · v0.4.2 = build\nPaste a picture (Ctrl+V) to attach it · N or Ctrl+Shift+B jumps here · Esc clears");
            if self.focus_quick { resp.request_focus(); self.focus_quick = false; }
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { if let Some(id) = self.quick_add() { self.flash = Some((id, ui.input(|i| i.time))); } resp.request_focus(); }
            if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.quick.clear(); self.quick_shots.clear(); resp.surrender_focus(); }
            if resp.has_focus() || !self.quick.is_empty() || !self.quick_shots.is_empty() {
                let r = quick_parse(&self.quick, self.doc.reports.iter().max_by_key(|r| r.id));
                let mut bits = vec![KINDS[r.kind as usize % 4].to_string(), SEVERITY[r.severity as usize % 4].to_string()]; if !r.build.is_empty() { bits.push(r.build.clone()); } if !r.tester.is_empty() { bits.push(format!("@{}", r.tester)); } bits.extend(r.tags.iter().map(|t| format!("#{t}")));
                if !self.quick_shots.is_empty() { bits.push(format!("{} picture{}", self.quick_shots.len(), if self.quick_shots.len() == 1 { "" } else { "s" })); }
                ui.horizontal(|ui| { ui.label(egui::RichText::new(format!("Enter adds: {}", bits.join(" · "))).small().color(sev_col(r.severity).linear_multiply(1.0))); });
            }
        });
    }
    fn detail(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.sel.filter(|id| self.doc.reports.iter().any(|r| r.id == *id)) else {
            let r = ui.max_rect();
            if self.doc.reports.is_empty() {
                theme::empty_state(ui, r, "No reports yet", "Type in \"Report a bug…\" and press Enter.", &[]);
            } else {
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new("Pick a report").color(theme::TEXT_MUTED));
                });
            }
            return;
        };
        let shots: Vec<u32> = self.doc.reports.iter().find(|r| r.id == id).map(|r| r.all_pictures().collect()).unwrap_or_default();
        let c = ui.ctx().clone();
        let texs: HashMap<u32, egui::TextureHandle> = shots.iter().filter_map(|s| self.tex(&c, *s).map(|t| (*s, t))).collect();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let Some(r) = self.cur() else { return };
            let lab = |ui: &mut egui::Ui, t: &str| {
                ui.label(egui::RichText::new(t).color(theme::TEXT_SECONDARY));
            };
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut r.title)
                    .id(egui::Id::unique("playtest_title"))
                    .hint_text("What happened, in a few words")
                    .desired_width(f32::INFINITY)
                    .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
            );
            ui.add_space(8.0);
            let side = if ui.available_width() > 640.0 { 230.0 } else { 0.0 };
            let main_w = ui.available_width() - if side > 0.0 { side + 20.0 } else { 0.0 };
            let mut act: Option<&'static str> = None;
            let mut drop = None;
            let mut view = None;
            let mut wanted: Option<(u8, &'static str)> = None;
            let props = |ui: &mut egui::Ui, r: &mut Report, act: &mut Option<&'static str>| {
                egui::Grid::new("pt_props").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    lab(ui, "Status");
                    crate::theme::kit::ComboBox::from_id_salt("pt_st").width(130.0).selected_text(STATUS[r.status as usize % 4]).show_ui(
                        ui,
                        |ui| {
                            for (i, k) in STATUS.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut r.status, i as u8, *k);
                            }
                        },
                    );
                    ui.end_row();
                    lab(ui, "Kind");
                    crate::theme::kit::ComboBox::from_id_salt("pt_kd").width(130.0).selected_text(KINDS[r.kind as usize % 4]).show_ui(
                        ui,
                        |ui| {
                            for (i, k) in KINDS.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut r.kind, i as u8, *k);
                            }
                        },
                    );
                    ui.end_row();
                    lab(ui, "Severity");
                    crate::theme::kit::ComboBox::from_id_salt("pt_sev")
                        .width(130.0)
                        .selected_text(egui::RichText::new(SEVERITY[r.severity as usize % 4]).color(if r.severity >= 2 {
                            sev_col(r.severity)
                        } else {
                            theme::TEXT
                        }))
                        .show_ui(ui, |ui| {
                            for (i, k) in SEVERITY.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut r.severity, i as u8, *k);
                            }
                        });
                    ui.end_row();
                    lab(ui, "Build");
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut r.build).hint_text("0.3.1").desired_width(130.0));
                    ui.end_row();
                    lab(ui, "Tester");
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut r.tester).hint_text("Who told you").desired_width(130.0));
                    ui.end_row();
                    lab(ui, "Date");
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut r.date).desired_width(130.0));
                    ui.end_row();
                    lab(ui, "Tags");
                    let mut t = r.tags.join(", ");
                    if ui.add(crate::theme::kit::TextEdit::singleline(&mut t).hint_text("ui, audio").desired_width(130.0)).changed() {
                        r.tags = t.split(',').map(|x| x.trim().trim_start_matches('#').to_string()).filter(|x| !x.is_empty()).collect();
                    }
                    ui.end_row();
                });
                ui.add_space(12.0);
                if ui
                    .add(
                        crate::theme::kit::Button::new(if r.sent { "Send to Board again" } else { "Send to Board" })
                            .min_size(vec2(0.0, crate::theme::size::CONTROL)),
                    )
                    .on_hover_text("Becomes a card in the first column of Board")
                    .clicked()
                {
                    *act = Some("send");
                }
                ui.add_space(4.0);
                if ui
                    .add(
                        crate::theme::kit::Button::new(egui::RichText::new("Delete report").color(theme::DANGER))
                            .frame_when_inactive(false),
                    )
                    .clicked()
                {
                    *act = Some("delete");
                }
            };
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(main_w);
                    if side == 0.0 {
                        props(ui, r, &mut act);
                        ui.add_space(10.0);
                    }
                    let mut section = |ui: &mut egui::Ui,
                                       slot: u8,
                                       title: &str,
                                       hint: &str,
                                       rows: usize,
                                       text: &mut String,
                                       pictures: &[u32],
                                       act: &mut Option<(u8, &'static str)>| {
                        ui.horizontal(|ui| {
                            lab(ui, title);
                            if slot != 0 || !title.starts_with("Notes") {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if crate::theme::small(ui, "Paste picture").on_hover_text("A picture from the clipboard").clicked() {
                                        *act = Some((slot, "paste"));
                                    }
                                    if crate::theme::small(ui, "Add picture…").clicked() {
                                        *act = Some((slot, "shot"));
                                    }
                                });
                            }
                        });
                        ui.add(
                            crate::theme::kit::TextEdit::multiline(text)
                                .id(egui::Id::unique(("pt_field", id, title)))
                                .hint_text(hint)
                                .desired_rows(rows)
                                .desired_width(f32::INFINITY),
                        );
                        if !pictures.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for s in pictures {
                                    if let Some(t) = texs.get(s) {
                                        let sz = t.size_vec2();
                                        let h = 110.0;
                                        let rr = ui
                                            .add(
                                                egui::Image::new(t).fit_to_exact_size(vec2(sz.x / sz.y * h, h)).sense(egui::Sense::click()),
                                            )
                                            .on_hover_text("Click to view large; right-click to remove");
                                        if rr.clicked() {
                                            view = Some(*s);
                                        }
                                        rr.context_menu(|ui| {
                                            if crate::theme::btn(ui, "Remove picture").clicked() {
                                                drop = Some(*s);
                                                ui.close();
                                            }
                                        });
                                    }
                                }
                            });
                        }
                        ui.add_space(8.0);
                    };
                    let (steps_pics, expected_pics, other_pics) = (r.step_shots.clone(), r.expected_shots.clone(), r.shots.clone());
                    let mut want: Option<(u8, &'static str)> = None;
                    section(ui, 1, "Steps to reproduce", "1. Start a new game\n2. ...", 5, &mut r.steps, &steps_pics, &mut want);
                    section(ui, 2, "Expected outcome", "What should have happened", 2, &mut r.expected, &expected_pics, &mut want);
                    section(
                        ui,
                        0,
                        "What happened, and notes",
                        "What the tester saw. Drop pictures here",
                        4,
                        &mut r.notes,
                        &other_pics,
                        &mut want,
                    );
                    ui.horizontal(|ui| {
                        lab(ui, "System");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::theme::small(ui, "Fill from this computer")
                                .on_hover_text("Adds this computer's system as a starting point; edit it to match the tester's")
                                .clicked()
                            {
                                if !r.system.is_empty() {
                                    r.system.push('\n');
                                }
                                r.system.push_str(&this_computer());
                            }
                        });
                    });
                    ui.add(
                        crate::theme::kit::TextEdit::multiline(&mut r.system)
                            .hint_text("OS, graphics card, screen size")
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                    if let Some(w) = want {
                        wanted = Some(w);
                    }
                });
                if side > 0.0 {
                    ui.add_space(20.0);
                    ui.vertical(|ui| {
                        ui.set_width(side);
                        egui::Frame::new().fill(theme::FIELD).corner_radius(8.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                            ui.set_width(side - 24.0);
                            props(ui, r, &mut act);
                        });
                    });
                }
            });
            if let Some(a) = act {
                self.todo.push(a);
            }
            if view.is_some() {
                self.view = view;
            }
            if let Some((slot, a)) = wanted {
                self.into = slot;
                self.todo.push(a);
            }
            if let Some(s) = drop {
                if let Some(r) = self.cur() {
                    for k in 0..3 {
                        r.pictures_mut(k).retain(|x| *x != s);
                    }
                }
                self.shots.remove(&s);
            }
        });
    }
    fn tex(&mut self, ctx: &egui::Context, id: u32) -> Option<egui::TextureHandle> {
        let s = self.shots.get_mut(&id)?;
        Some(
            s.tex
                .get_or_insert_with(|| {
                    crate::ui::texture::upload(ctx, format!("pt_{id}"), [s.w as usize, s.h as usize], &s.rgba, egui::TextureOptions::LINEAR)
                })
                .clone(),
        )
    }
}
fn quick_parse(line: &str, last: Option<&Report>) -> Report {
    let mut r = Report { status: 0, ..Report::default() };
    if let Some(l) = last {
        r.kind = l.kind;
        r.severity = l.severity;
        r.build = l.build.clone();
        r.tester = l.tester.clone();
    }
    let mut words = vec![];
    for w in line.split_whitespace() {
        let lw = w.to_lowercase();
        let rest = lw.get(1..).unwrap_or("");
        if let Some(i) =
            (w.starts_with('!') && !rest.is_empty()).then(|| SEVERITY.iter().position(|s| s.to_lowercase().starts_with(rest))).flatten()
        {
            r.severity = i as u8;
        } else if w.starts_with('#') && !rest.is_empty() {
            match KINDS.iter().position(|k| rest.len() >= 3 && k.to_lowercase().starts_with(rest)) {
                Some(i) => r.kind = i as u8,
                None => {
                    if !r.tags.iter().any(|t| *t == w[1..]) {
                        r.tags.push(w[1..].to_string());
                    }
                }
            }
        } else if w.starts_with('@') && w.len() > 1 {
            r.tester = w[1..].to_string();
        } else if lw.len() > 1
            && lw.starts_with('v')
            && lw[1..].starts_with(|c: char| c.is_ascii_digit())
            && lw[1..].chars().all(|c| c.is_ascii_digit() || c == '.')
        {
            r.build = w[1..].to_string();
        } else {
            words.push(w);
        }
    }
    r.title = words.join(" ");
    r
}

impl Tab for Playtest {
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (sel, filter, kind, status, open) = (self.sel, self.filter.clone(), self.kind_f, self.status_f, self.open_f);
        self.load_entries(e, cx);
        self.sel = sel.filter(|id| self.doc.reports.iter().any(|r| r.id == *id));
        self.filter = filter;
        self.kind_f = kind;
        self.status_f = status;
        self.open_f = open;
    }
    fn id(&self) -> &'static str {
        "playtest"
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let r = |id: u32, t: &str, kind: u8, sev: u8, st: u8, tester: &str, steps: &str| Report {
            id,
            title: t.into(),
            kind,
            severity: sev,
            status: st,
            build: "0.4.2".into(),
            tester: tester.into(),
            steps: steps.into(),
            date: "2026-11-12".into(),
            ..Report::default()
        };
        self.doc.reports = vec![
            r(
                1,
                "Choice timer keeps running in the menu",
                0,
                2,
                0,
                "Rae",
                "1. Reach the storm choice\n2. Open the menu\n3. The timer runs out behind it",
            ),
            r(2, "Mira's blink loops twice on chapter start", 0, 1, 1, "Rae", "Load chapter 3 from the gallery"),
            r(3, "Text box covers the bar sign", 1, 0, 0, "Dee", "Bar scene, evening"),
            r(4, "Want a skip-seen-text option", 2, 1, 0, "Dee", ""),
            r(5, "Footsteps too loud on carpet", 1, 1, 2, "Kit", "Bedroom, walk to the window"),
        ];
        self.doc.next = 6;
        self.sel = Some(1);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        {
            let (delete, rename) = theme::list_keys(ui.ctx());
            if delete && self.sel.is_some() && self.view.is_none() {
                self.todo.push("delete");
            }
            if rename {
                theme::focus_field(ui.ctx(), "playtest_title");
            }
        }
        let ctx = ui.ctx().clone();
        if let Some(ps) = crate::ui::files::take_many("pt_shots") {
            for p in ps {
                self.add_shot_file(&p);
            }
            self.into = 0;
        }
        let open = self.doc.reports.iter().filter(|r| r.status < 2).count();
        let all = self.doc.reports.len();
        theme::top_bar(
            ui,
            "playtest",
            |ui| {
                let (o, c, a) = (format!("Open {open}"), format!("Closed {}", all - open), format!("All {all}"));
                {
                    theme::segmented(
                        ui,
                        &mut self.open_f,
                        &[
                            (0, o.as_str(), "New and confirmed reports"),
                            (1, c.as_str(), "Fixed and won't-fix reports"),
                            (2, a.as_str(), "Every report"),
                        ],
                    );
                }
                ui.add_space(4.0);
                ui.add(crate::theme::kit::TextEdit::singleline(&mut self.filter).hint_text("Search reports").desired_width(170.0));
                crate::theme::kit::ComboBox::from_id_salt("pt_kind")
                    .width(96.0)
                    .selected_text(self.kind_f.map_or("Any kind", |k| KINDS[k as usize]))
                    .show_ui(ui, |ui| {
                        crate::theme::kit::selectable_value(ui, &mut self.kind_f, None, "Any kind");
                        for (i, k) in KINDS.iter().enumerate() {
                            crate::theme::kit::selectable_value(ui, &mut self.kind_f, Some(i as u8), *k);
                        }
                    });
                {
                    crate::theme::kit::ComboBox::from_id_salt("pt_status")
                        .width(104.0)
                        .selected_text(self.status_f.map_or("Any status", |k| STATUS[k as usize]))
                        .show_ui(ui, |ui| {
                            crate::theme::kit::selectable_value(ui, &mut self.status_f, None, "Any status");
                            for (i, k) in STATUS.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut self.status_f, Some(i as u8), *k);
                            }
                        });
                }
            },
            |ui| {
                if theme::primary_button(
                    ui,
                    "plus",
                    "New report",
                    "A new report with the full form. For speed, type in \"Report a bug…\" (N) and press Enter",
                )
                .clicked()
                {
                    self.todo.push("new");
                }
                theme::more_menu(ui, "More", |ui| {
                    if crate::theme::btn_any(ui, "Send open reports to Board")
                        .on_hover_text("Every report that is New or Confirmed and not sent yet becomes a card")
                        .clicked()
                    {
                        self.todo.push("sendall");
                        ui.close();
                    }
                });
                let r = theme::quiet_button(ui, "Export", "Every report as Markdown or CSV");
                theme::export_window(&r, |ui| {
                    if crate::theme::btn(ui, "Markdown (.md)…").on_hover_text("A readable list, for a wiki or an issue tracker").clicked()
                    {
                        self.todo.push("md");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Spreadsheet (.csv)…").on_hover_text("For Database, Excel or Google Sheets").clicked() {
                        self.todo.push("csv");
                        ui.close();
                    }
                });
            },
        );
        if self.todo.contains(&"new") && self.open_f == 1 {
            self.open_f = 0;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::B))
            || (!ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::N)))
        {
            self.focus_quick = true;
        }
        let quick_id = egui::Id::unique("pt_quick");
        let quick_on = ctx.memory(|m| m.has_focus(quick_id));
        let pasted: Vec<(u32, u32, Vec<u8>)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let egui::Event::PasteImage(im) = e {
                        Some((im.size[0] as u32, im.size[1] as u32, im.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect()))
                    } else {
                        None
                    }
                })
                .collect()
        });
        let nothing_focused = !ctx.text_edit_focused();
        for (w, h, px) in pasted {
            if quick_on || (nothing_focused && self.sel.is_none()) {
                self.quick_shots.push((w, h, px));
                self.focus_quick = true;
            } else if nothing_focused {
                self.add_shot(w, h, px);
            }
        }
        {
            egui::Panel::left("pt_list").default_size(340.0).size_range(260.0..=520.0).frame(theme::card()).show(ui, |ui| {
                theme::fixed_panel(ui, |ui| {
                    self.quick_ui(ui, quick_id);
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let shown = self.shown();
                        if shown.is_empty() {
                            ui.label(
                                egui::RichText::new(if self.doc.reports.is_empty() {
                                    "No reports yet"
                                } else {
                                    "No report matches the filters."
                                })
                                .color(theme::TEXT_MUTED),
                            );
                        }
                        for k in shown {
                            let r = &self.doc.reports[k];
                            let on = self.sel == Some(r.id);
                            let (rect, resp) =
                                crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 52.0), egui::Sense::click(), "Report");
                            let p = ui.painter();
                            let glow = self
                                .flash
                                .filter(|(f, _)| *f == r.id)
                                .map(|(_, t)| (1.0 - (ui.input(|i| i.time) - t) / 1.2).clamp(0.0, 1.0) as f32)
                                .unwrap_or(0.0);
                            if glow > 0.0 {
                                ui.ctx().request_repaint();
                            }
                            p.rect_filled(
                                rect,
                                6.0,
                                if on {
                                    theme::SELECTED
                                } else if resp.hovered() {
                                    theme::DOCK
                                } else {
                                    theme::FIELD
                                },
                            );
                            if glow > 0.0 {
                                p.rect_stroke(
                                    rect,
                                    6.0,
                                    egui::Stroke::new(1.5, theme::ACCENT.gamma_multiply(glow)),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            p.rect_filled(
                                Rect::from_min_size(rect.min + vec2(0.0, 8.0), vec2(3.0, rect.height() - 16.0)),
                                1.5,
                                sev_col(r.severity),
                            );
                            let clip = p.with_clip_rect(rect.shrink(4.0));
                            clip.text(
                                rect.min + vec2(14.0, 16.0),
                                egui::Align2::LEFT_CENTER,
                                theme::elide(
                                    &clip,
                                    if r.title.is_empty() { "Untitled" } else { &r.title },
                                    &egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                                    rect.width() - 24.0,
                                    false,
                                ),
                                egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                                if r.status >= 2 { theme::TEXT_MUTED } else { theme::TEXT },
                            );
                            clip.text(
                                rect.min + vec2(14.0, 36.0),
                                egui::Align2::LEFT_CENTER,
                                theme::elide(
                                    &clip,
                                    &(format!(
                                        "{} · {} · {}{}{}",
                                        KINDS[r.kind as usize % 4],
                                        STATUS[r.status as usize % 4],
                                        r.date,
                                        if r.shots.is_empty() {
                                            String::new()
                                        } else {
                                            format!(" · {} shot{}", r.shots.len(), if r.shots.len() == 1 { "" } else { "s" })
                                        },
                                        if r.sent { " · on Board" } else { "" }
                                    ) + &r.tags.iter().map(|t| format!(" #{t}")).collect::<String>()),
                                    &egui::FontId::proportional(crate::theme::text::BODY),
                                    rect.width() - 24.0,
                                    false,
                                ),
                                egui::FontId::proportional(crate::theme::text::BODY),
                                theme::TEXT_MUTED,
                            );
                            if resp.clicked() {
                                self.sel = Some(r.id);
                            }
                            ui.add_space(4.0);
                        }
                    });
                })
            });
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(16)))
                .show(ui, |ui| self.detail(ui));
        }
        if let Some(s) = self.view {
            let mut open = true;
            if let Some(t) = self.tex(&ctx, s) {
                window::Window::new("Screenshot")
                    .open(&mut open)
                    .resizable(true)
                    .default_size([900.0, 560.0])
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(&ctx, |ui| {
                        ui.add(egui::Image::new(&t).shrink_to_fit());
                    });
            }
            if !open {
                self.view = None;
            }
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn help(&self) -> &'static str {
        "Report a bug… (top of the list, N or Ctrl+Shift+B): type and press Enter; !high #ui @tester v0.4.2 set severity, tags/kind, tester, build; paste a picture to attach it\nNew report (top right) opens the full form; Open / Closed / All switch the list like GitHub issues; fill in what happened, how to make it happen again, and how bad it is\nScreenshots: Add, drop pictures on the window, or paste with Ctrl+V\nSend to Board turns a report into a card; Send open reports sends every new or confirmed one\nExport writes all reports as Markdown or CSV"
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if !p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) {
            return false;
        }
        if self.sel.is_none() {
            notify(Level::Info, "Open a bug report first, then drop the screenshot on it");
            return true;
        }
        let ok = self.add_shot_file(p);
        if ok {
            self.rev += 1;
        }
        ok
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() {
            return vec![];
        }
        let mut out = vec![("reports.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for (id, s) in &self.shots {
            out.push((format!("shot/{id}.png"), s.png.to_vec()));
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Playtest { rev, ..Playtest::fresh() };
        self.doc = e.get("reports.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for r in &self.doc.reports {
            for s in &r.all_pictures().collect::<Vec<_>>() {
                if let Some((w, h, px)) = e.get(&format!("shot/{s}.png")).and_then(|b| crate::imgfmt::decode_rgba(b)) {
                    self.shots.insert(*s, Shot { png: Arc::new(e[&format!("shot/{s}.png")].clone()), rgba: Arc::new(px), w, h, tex: None });
                }
            }
        }
        self.seen = self.doc.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Playtest { rev, ..Playtest::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Add a report", "new"),
            ("Quick report (type and Enter)", "quick"),
            ("Send open reports to Board", "sendall"),
            ("Export reports as Markdown", "md"),
            ("Export reports as CSV", "csv"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if id == "quick" {
            self.focus_quick = true;
        } else if let Some(t) = ["new", "sendall", "md", "csv"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/playtest/tabs/playtest/tests.rs"]
mod tests;
