use super::Scribe;
use super::rich::{doc::*, editor::Editor, faces, proof};
use crate::{
    modules::{Level, notify},
    theme,
};
use eframe::egui::{self, Rect, RichText, Stroke, pos2, vec2};
use std::{collections::HashSet, path::PathBuf, sync::mpsc};

pub(super) const SYMBOLS: [&str; 28] = [
    "—", "–", "…", "“", "”", "‘", "’", "«", "»", "•", "·", "×", "÷", "±", "≈", "≠", "≤", "≥", "°", "€", "£", "¥", "©", "®", "™", "→", "←",
    "✓",
];

fn dictionary_folder() -> Option<PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("dictionaries"))
}

#[derive(Default)]
pub(super) struct Proofing {
    pub open: bool,
    dictionary: proof::Dictionary,
    chosen: Option<PathBuf>,
    found: Vec<PathBuf>,
    loading: Option<mpsc::Receiver<anyhow::Result<proof::Dictionary>>>,
    started: bool,
    issues: Vec<proof::Issue>,
    checked: Option<(u64, usize)>,
    skipped: HashSet<(String, String)>,
    stamp: usize,
    problem: String,
}

impl Proofing {
    fn load(&mut self, path: PathBuf, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        self.loading = Some(rx);
        self.chosen = Some(path.clone());
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(proof::Dictionary::load(&path));
            wake.request_repaint();
        });
    }
    fn learned_file() -> Option<PathBuf> {
        dictionary_folder().map(|d| d.join("my-words.txt"))
    }
    fn learn(&mut self, word: &str) {
        self.dictionary.learn(word);
        self.stamp += 1;
        if let (Some(file), Some(dir)) = (Self::learned_file(), dictionary_folder()) {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(file, self.dictionary.learned().join("\n"));
        }
    }
    pub(super) fn tick(&mut self, ed: &mut Editor, ctx: &egui::Context) {
        if !self.open {
            if !ed.marks.is_empty() {
                ed.marks.clear();
            }
            return;
        }
        if !self.started {
            self.started = true;
            self.found = proof::installed(dictionary_folder().as_deref());
            if let Some(first) = self.found.first().cloned() {
                self.load(first, ctx);
            }
        }
        if let Some(rx) = &self.loading
            && let Ok(result) = rx.try_recv()
        {
            self.loading = None;
            match result {
                Ok(mut d) => {
                    if let Some(text) = Self::learned_file().and_then(|f| std::fs::read_to_string(f).ok()) {
                        for w in text.lines().filter(|l| !l.is_empty()) {
                            d.learn(w);
                        }
                    }
                    self.dictionary = d;
                    self.problem.clear();
                    self.stamp += 1;
                }
                Err(e) => self.problem = format!("{e:#}"),
            }
        }
        if self.checked != Some((ed.rev, self.stamp)) {
            self.checked = Some((ed.rev, self.stamp));
            self.issues = proof::check(&ed.doc, &self.dictionary, 300);
            let skipped = &self.skipped;
            let text_of = |i: &proof::Issue| {
                ed.doc.para(i.at).map(|p| p.text().chars().skip(i.from).take(i.to - i.from).collect::<String>()).unwrap_or_default()
            };
            self.issues.retain(|i| !skipped.contains(&(i.message.clone(), text_of(i))));
            ed.marks = self.issues.iter().map(|i| (i.at, i.from, i.to)).collect();
        }
    }
    pub(super) fn panel(&mut self, ui: &mut egui::Ui, ed: &mut Editor) {
        ui.horizontal(|ui| {
            theme::section(ui, "Proofreading");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_btn(ui, "close", "").on_hover_text("Close (F7)").clicked() {
                    self.open = false;
                }
            });
        });
        let name = |p: &PathBuf| p.file_stem().map_or_else(String::new, |s| s.to_string_lossy().to_string());
        ui.horizontal_wrapped(|ui| {
            if !self.found.is_empty() {
                let mut pick = None;
                crate::theme::kit::ComboBox::from_id_salt("scribe_dictionary")
                    .selected_text(self.chosen.as_ref().map_or_else(|| "Dictionary".to_string(), &name))
                    .show_ui(ui, |ui| {
                        for p in &self.found {
                            if crate::theme::kit::selectable_label(ui, self.chosen.as_ref() == Some(p), name(p)).clicked() {
                                pick = Some(p.clone());
                            }
                        }
                    });
                if let Some(p) = pick {
                    self.load(p, ui.ctx());
                }
            }
            if crate::theme::btn_any(ui, "Add a dictionary…")
                .on_hover_text("A Hunspell .dic file (keep its .aff next to it) or a plain list with one word per line")
                .clicked()
            {
                crate::ui::files::pick("scribe_dictionary", || {
                    crate::ui::files::Dialog::new().set_title("Add a dictionary").add_filter("Dictionaries", &["dic", "txt"])
                });
            }
        });
        if let Some(path) = crate::ui::files::take("scribe_dictionary") {
            match proof::Dictionary::load(&path) {
                Err(e) => self.problem = format!("{e:#}"),
                Ok(_) => {
                    if let Some(dir) = dictionary_folder() {
                        let _ = std::fs::create_dir_all(&dir);
                        let to = dir.join(path.file_name().unwrap_or_default());
                        match std::fs::copy(&path, &to) {
                            Ok(_) => {
                                let aff = path.with_extension("aff");
                                if aff.is_file() {
                                    let _ = std::fs::copy(aff, to.with_extension("aff"));
                                }
                                self.found = proof::installed(Some(&dir));
                                self.load(to, ui.ctx());
                            }
                            Err(e) => self.problem = e.to_string(),
                        }
                    }
                }
            }
        }
        if self.loading.is_some() {
            ui.label(RichText::new("Loading the dictionary…").color(theme::TEXT_MUTED));
        } else if self.dictionary.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new("For spelling, add a dictionary or install hunspell-en_us.").small().color(theme::TEXT_SECONDARY),
                )
                .wrap(),
            );
        } else {
            ui.label(RichText::new(format!("Spelling and grammar · {} words", self.dictionary.len())).small().color(theme::TEXT_MUTED));
        }
        if !self.problem.is_empty() {
            ui.colored_label(theme::DANGER, &self.problem);
        }
        ui.separator();
        if self.issues.is_empty() {
            ui.label(RichText::new("Nothing to fix").color(theme::SUCCESS));
            return;
        }
        ui.label(RichText::new(format!("{} to look at", self.issues.len())).color(theme::TEXT));
        let mut fix: Option<(proof::Issue, String)> = None;
        let mut skip = None;
        let mut learn = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (k, i) in self.issues.iter().enumerate().take(100) {
                let Some(p) = ed.doc.para(i.at) else { continue };
                let chars: Vec<char> = p.text().chars().collect();
                if i.to > chars.len() {
                    continue;
                }
                let bad: String = chars[i.from..i.to].iter().collect();
                let before: String = chars[i.from.saturating_sub(18)..i.from].iter().collect();
                let after: String = chars[i.to..(i.to + 18).min(chars.len())].iter().collect();
                ui.push_id(k, |ui| {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(RichText::new(&i.message).small().color(theme::TEXT_SECONDARY)).wrap());
                        if ui
                            .add(crate::theme::kit::Button::new(format!("…{before}[{bad}]{after}…")).wrap().frame_when_inactive(false))
                            .on_hover_text("Show it on the page")
                            .clicked()
                        {
                            ed.select(i.at, i.from, i.to);
                        }
                        ui.horizontal_wrapped(|ui| {
                            for f in &i.fixes {
                                let shown = if f.trim().is_empty() { "one space".to_string() } else { f.clone() };
                                if crate::theme::btn_any(ui, RichText::new(shown).color(theme::ACCENT))
                                    .on_hover_text("Change it to this")
                                    .clicked()
                                {
                                    fix = Some((i.clone(), f.clone()));
                                }
                            }
                            if crate::theme::btn(ui, "Ignore").clicked() {
                                skip = Some((i.message.clone(), bad.clone()));
                            }
                            if let Some(w) = &i.spelling
                                && crate::theme::btn(ui, "Add to my words").clicked()
                            {
                                learn = Some(w.clone());
                            }
                        });
                    });
                });
            }
        });
        if let Some((i, with)) = fix {
            ed.replace_range(i.at, i.from, i.to, &with);
        }
        if let Some(s) = skip {
            self.skipped.insert(s);
            self.stamp += 1;
        }
        if let Some(w) = learn {
            self.learn(&w);
        }
    }
}

pub(super) fn font_menu(ui: &mut egui::Ui, ed: &mut Editor, st: &Style, filter: &mut String) {
    let cur = st.font.unwrap_or(Font::Sans);
    let label = st.face.clone().unwrap_or_else(|| cur.label().to_string());
    crate::theme::kit::ComboBox::from_id_salt("scribe_font")
        .width(128.0)
        .height(520.0)
        .selected_text(label)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            ui.set_min_width(250.0);
            theme::section(ui, "Built in");
            for fo in [Font::Sans, Font::Serif, Font::Display, Font::Mono] {
                if crate::theme::kit::selectable_label(ui, st.face.is_none() && cur == fo, fo.label()).clicked() {
                    ed.style(move |s| {
                        s.face = None;
                        s.font = if fo == Font::Sans { None } else { Some(fo) };
                    });
                    ui.close();
                }
            }
            if crate::theme::btn(ui, "Add a font file…")
                .on_hover_text("TrueType or OpenType (.ttf, .otf). Kiln keeps its own copy")
                .clicked()
            {
                crate::ui::files::pick("scribe_face", || {
                    crate::ui::files::Dialog::new().set_title("Add a font").add_filter("Fonts", &["ttf", "otf"])
                });
                ui.close();
            }
            theme::section(ui, "On this computer");
            match faces::all(ui.ctx()) {
                None => {
                    ui.label(RichText::new("Looking for fonts…").color(theme::TEXT_MUTED));
                }
                Some(list) => {
                    ui.add(crate::theme::kit::TextEdit::search(filter, "Search fonts").desired_width(f32::INFINITY));
                    let want = filter.to_lowercase();
                    let names: Vec<&String> = list.keys().filter(|n| n.to_lowercase().contains(&want)).collect();
                    if names.is_empty() {
                        ui.label(RichText::new("No font with that name").color(theme::TEXT_MUTED));
                    }
                    egui::ScrollArea::vertical().id_salt("scribe_faces").max_height(260.0).min_scrolled_height(260.0).show_rows(
                        ui,
                        22.0,
                        names.len(),
                        |ui, range| {
                            for n in &names[range] {
                                if crate::theme::kit::selectable_label(ui, st.face.as_deref() == Some(n.as_str()), n.as_str()).clicked() {
                                    let n = n.to_string();
                                    ed.style(move |s| s.face = Some(n.clone()));
                                    ui.close();
                                }
                            }
                        },
                    );
                }
            }
        })
        .response
        .on_hover_text("Font");
    if let Some(path) = crate::ui::files::take("scribe_face") {
        match faces::own_folder().ok_or_else(|| anyhow::anyhow!("No data folder")).and_then(|d| faces::import(&path, &d)) {
            Ok(name) => {
                notify(Level::Success, format!("{name} is ready in the font list"));
                ed.style(move |s| s.face = Some(name.clone()));
            }
            Err(e) => notify(Level::Error, format!("{e:#}")),
        }
    }
}

pub(super) fn ruler(ui: &mut egui::Ui, ed: &mut Editor) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, theme::BAR);
    let Some(page) = ed.flow.as_ref().and_then(|f| f.pages.first().copied()) else { return };
    let (width_pt, _) = ed.doc.page.size();
    if width_pt <= 0.0 {
        return;
    }
    let k = page.width() / width_pt;
    let cm = 28.3465 * k;
    let margins = ed.doc.page.margins;
    let (left, right) = (page.left() + margins[3] * k, page.right() - margins[1] * k);
    p.rect_filled(Rect::from_min_max(pos2(page.left(), rect.top() + 3.0), pos2(page.right(), rect.bottom() - 3.0)), 2.0, theme::BACKGROUND);
    p.rect_filled(Rect::from_min_max(pos2(left, rect.top() + 3.0), pos2(right, rect.bottom() - 3.0)), 0.0, theme::DOCK);
    let halves = (page.width() / cm * 2.0) as i32;
    for h in 0..=halves {
        let x = left + (h as f32 - ((left - page.left()) / cm * 2.0).floor()) * cm * 0.5;
        if x < page.left() || x > page.right() {
            continue;
        }
        let from_margin = (x - left) / cm;
        if (from_margin - from_margin.round()).abs() < 0.05 {
            p.text(
                pos2(x, rect.center().y),
                egui::Align2::CENTER_CENTER,
                format!("{:.0}", from_margin.round().abs()),
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
        } else {
            p.line_segment([pos2(x, rect.center().y - 2.0), pos2(x, rect.center().y + 2.0)], Stroke::new(1.0, theme::TEXT_MUTED));
        }
    }
    for (side, x) in [(3usize, left), (1, right)] {
        let resp = ui
            .interact(
                Rect::from_center_size(pos2(x, rect.center().y), vec2(12.0, 20.0)),
                ui.scope_id().with(("scribe_margin", side)),
                egui::Sense::drag(),
            )
            .on_hover_text("Drag to change the margin");
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        p.add(egui::Shape::convex_polygon(
            vec![pos2(x - 5.0, rect.top() + 2.0), pos2(x + 5.0, rect.top() + 2.0), pos2(x, rect.top() + 10.0)],
            if resp.hovered() || resp.dragged() { theme::ACCENT } else { theme::TEXT_SECONDARY },
            Stroke::NONE,
        ));
        if resp.dragged() {
            let d = resp.drag_delta().x / k;
            if d != 0.0 {
                let other = ed.doc.page.margins[if side == 3 { 1 } else { 3 }];
                let change = if side == 3 { d } else { -d };
                ed.doc.page.margins[side] = (margins[side] + change).clamp(0.0, (width_pt - other - 72.0).max(0.0));
                ed.rev += 1;
            }
        }
    }
}

impl Scribe {
    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let item = |ui: &mut egui::Ui, label: &str, keys: &str| {
            let r = ui.add(crate::theme::kit::Button::new(label).shortcut_text(keys)).clicked();
            if r {
                ui.close();
            }
            r
        };
        egui::MenuBar::new().ui(ui, |ui| {
            crate::theme::kit::menu_button(ui, "Document", |ui| {
                ui.set_min_width(250.0);
                if item(ui, "Open a document…", "Ctrl+O") {
                    self.todo.push("open");
                }
                ui.separator();
                for (what, label) in [
                    ("docx", "Export as Word (.docx)"),
                    ("html", "Export as a web page (print to PDF)"),
                    ("md", "Export as Markdown"),
                    ("txt", "Export as plain text"),
                ] {
                    if item(ui, label, "") {
                        self.todo.push(what);
                    }
                }
                ui.separator();
                crate::theme::kit::menu_button(ui, "Page setup", |ui| {
                    if Self::page_setup(ui, &mut self.ed.doc) {
                        self.ed.rev += 1;
                    }
                });
            });
            crate::theme::kit::menu_button(ui, "Edit", |ui| {
                ui.set_min_width(220.0);
                if item(ui, "Undo", "Ctrl+Z") {
                    self.ed.undo();
                }
                if item(ui, "Redo", "Ctrl+Y") {
                    self.ed.redo();
                }
                ui.separator();
                if item(ui, "Cut", "Ctrl+X") {
                    let ctx = ui.ctx().clone();
                    self.ed.cut_selection(&ctx);
                }
                if item(ui, "Copy", "Ctrl+C") {
                    let ctx = ui.ctx().clone();
                    self.ed.copy(&ctx);
                }
                if item(ui, "Select all", "Ctrl+A") {
                    self.ed.select_all();
                }
                ui.separator();
                if item(ui, "Find", "Ctrl+F") {
                    self.todo.push("find");
                }
                if item(ui, "Find and replace", "Ctrl+H") {
                    self.todo.push("replace");
                }
            });
            crate::theme::kit::menu_button(ui, "View", |ui| {
                ui.set_min_width(200.0);
                crate::theme::kit::checkbox(ui, &mut self.outline, "Outline");
                crate::theme::kit::checkbox(ui, &mut self.ruler, "Ruler");
                crate::theme::kit::checkbox(ui, &mut self.proofing.open, "Proofreading");
                ui.separator();
                for z in [0.75, 1.0, 1.25, 1.5] {
                    if item(ui, &format!("Zoom {:.0}%", z * 100.0), "") {
                        self.ed.zoom = z;
                    }
                }
            });
            crate::theme::kit::menu_button(ui, "Insert", |ui| {
                ui.set_min_width(220.0);
                if item(ui, "Picture…", "") {
                    self.todo.push("image");
                }
                crate::theme::kit::menu_button(ui, "Table", |ui| {
                    for (r, c) in [(2, 2), (3, 3), (4, 3), (5, 4), (8, 5)] {
                        if crate::theme::btn_any(ui, format!("{c} columns × {r} rows")).clicked() {
                            self.ed.insert_table(r, c);
                            ui.close();
                        }
                    }
                });
                if item(ui, "Link…", "Ctrl+K") {
                    self.ed.want_link = true;
                }
                if item(ui, "Horizontal line", "") {
                    self.ed.insert_block(Block::Rule);
                }
                if item(ui, "Page break", "Ctrl+Enter") {
                    self.ed.page_break();
                }
                crate::theme::kit::menu_button(ui, "Special character", |ui| {
                    ui.set_max_width(240.0);
                    ui.horizontal_wrapped(|ui| {
                        for s in SYMBOLS {
                            if ui
                                .add_sized(
                                    [28.0, 26.0],
                                    crate::theme::kit::Button::new(s)
                                        .wrap_mode(egui::TextWrapMode::Extend)
                                        .min_size(vec2(28.0, crate::theme::size::CONTROL)),
                                )
                                .clicked()
                            {
                                self.ed.insert_text(s);
                                ui.close();
                            }
                        }
                    });
                });
                if item(ui, "Today's date", "") {
                    let (y, m, d) = crate::util::time::today();
                    self.ed.insert_text(&format!("{y:04}-{m:02}-{d:02}"));
                }
            });
            crate::theme::kit::menu_button(ui, "Format", |ui| {
                ui.set_min_width(240.0);
                if item(ui, "Bold", "Ctrl+B") {
                    self.ed.toggle(|s| s.bold, |s, v| s.bold = v);
                }
                if item(ui, "Italic", "Ctrl+I") {
                    self.ed.toggle(|s| s.italic, |s, v| s.italic = v);
                }
                if item(ui, "Underline", "Ctrl+U") {
                    self.ed.toggle(|s| s.underline, |s, v| s.underline = v);
                }
                if item(ui, "Superscript", "") {
                    let on = self.ed.cur_style().script == 1;
                    self.ed.style(move |s| s.script = if on { 0 } else { 1 });
                }
                if item(ui, "Subscript", "") {
                    let on = self.ed.cur_style().script == -1;
                    self.ed.style(move |s| s.script = if on { 0 } else { -1 });
                }
                ui.separator();
                crate::theme::kit::menu_button(ui, "Paragraph style", |ui| {
                    for k in Kind::ALL {
                        if crate::theme::btn_any(ui, k.label()).clicked() {
                            self.ed.set_kind(k);
                            ui.close();
                        }
                    }
                });
                crate::theme::kit::menu_button(ui, "Change case", |ui| {
                    for (label, how) in [("UPPERCASE", 0u8), ("lowercase", 1), ("Title Case", 2)] {
                        if crate::theme::btn_any(ui, label).clicked() {
                            if self.ed.has_sel() {
                                let (a, b) = self.ed.sel();
                                let text = self.ed.doc.plain(a, b);
                                if a.p == b.p {
                                    self.ed.replace_range(a.p, a.off, b.off, &change_case(&text, how));
                                } else {
                                    notify(Level::Info, "Select text within one paragraph");
                                }
                            } else {
                                notify(Level::Info, "Select some text first");
                            }
                            ui.close();
                        }
                    }
                });
                if item(ui, "Clear formatting", "Ctrl+\\") {
                    self.ed.clear_format();
                }
            });
            crate::theme::kit::menu_button(ui, "Tools", |ui| {
                ui.set_min_width(220.0);
                if item(ui, "Spelling and grammar", "F7") {
                    self.proofing.open = true;
                }
                if item(ui, "Word count", "") {
                    let (w, c) = self.ed.doc.word_count();
                    notify(Level::Info, format!("{w} words, {c} characters"));
                }
            });
        });
    }
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let (words, chars) = self.ed.doc.word_count();
        let pages = self.ed.flow.as_ref().map_or(1, |f| f.pages.len().max(1));
        let here = self.ed.flow.as_ref().and_then(|f| f.caret(self.ed.caret).map(|r| f.page_at(r.center()) + 1)).unwrap_or(1);
        let (mut proofing, mut zoom) = (self.proofing.open, self.ed.zoom);
        let before = zoom;
        let was = proofing;
        theme::bar(
            ui,
            "scribe_status",
            theme::size::CONTROL,
            theme::Slots {
                left: Some(Box::new(|ui| {
                    ui.label(RichText::new(format!("Page {here} of {pages}")).color(theme::TEXT_SECONDARY));
                    let selected = if self.ed.has_sel() {
                        let (a, b) = self.ed.sel();
                        Some(self.ed.doc.plain(a, b).split_whitespace().count())
                    } else {
                        None
                    };
                    ui.label(
                        RichText::new(match selected {
                            Some(n) => format!("{n} of {words} words selected"),
                            None => format!("{words} words"),
                        })
                        .color(theme::TEXT_SECONDARY),
                    )
                    .on_hover_text(format!("{chars} characters"));
                    if ui
                        .add(
                            crate::theme::kit::Button::new(if proofing { "Proofreading on" } else { "Check spelling and grammar" })
                                .selected(proofing),
                        )
                        .on_hover_text("F7")
                        .clicked()
                    {
                        proofing = !proofing;
                    }
                })),
                centre: None,
                right: Some(Box::new(|ui| {
                    if crate::theme::btn(ui, "+").on_hover_text("Zoom in").clicked() {
                        zoom = (zoom + 0.1).min(3.0);
                    }
                    ui.spacing_mut().slider_width = 110.0;
                    ui.add(crate::theme::kit::Slider::new(&mut zoom, 0.4..=3.0).show_value(false));
                    if crate::theme::btn(ui, "−").on_hover_text("Zoom out").clicked() {
                        zoom = (zoom - 0.1).max(0.4);
                    }
                    ui.label(RichText::new(format!("{:.0}%", zoom * 100.0)).color(crate::theme::TEXT_MUTED));
                })),
            },
        );
        if zoom != before {
            self.ed.zoom = zoom;
        }
        if proofing != was {
            self.proofing.open = proofing;
        }
    }
}

pub(super) fn change_case(text: &str, how: u8) -> String {
    match how {
        0 => text.to_uppercase(),
        1 => text.to_lowercase(),
        _ => {
            let mut start = true;
            text.chars()
                .flat_map(|c| {
                    let out: Vec<char> = if start { c.to_uppercase().collect() } else { c.to_lowercase().collect() };
                    start = !(c.is_alphanumeric() || c == '\'' || c == '’');
                    out
                })
                .collect()
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/scribe/tabs/scribe/word/tests.rs"]
mod tests;
