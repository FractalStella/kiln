#[path = "scribe/rich/mod.rs"]
pub mod rich;
#[path = "scribe/word.rs"]
mod word;
use crate::formats::md;
#[allow(unused_imports)]
use crate::ui::window;
use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, RichText, vec2};
use rich::{convert, doc::*, docx, editor::Editor};
use std::collections::HashMap;

pub struct Scribe {
    ed: Editor,
    todo: Vec<&'static str>,
    outline: bool,
    link: (String, String),
    ruler: bool,
    proofing: word::Proofing,
    font_search: String,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Scribe {
        ed: Editor::new(Doc::default()),
        todo: vec![],
        outline: true,
        link: (String::new(), String::new()),
        ruler: true,
        proofing: Default::default(),
        font_search: String::new(),
    })
}

const COLOURS: [[u8; 3]; 12] = [
    [28, 28, 28],
    [96, 96, 96],
    [160, 160, 160],
    [196, 64, 40],
    [214, 120, 30],
    [196, 160, 20],
    [60, 140, 70],
    [30, 130, 140],
    [40, 90, 190],
    [110, 70, 180],
    [180, 60, 130],
    [255, 255, 255],
];
const MARKS: [[u8; 3]; 6] = [[255, 240, 120], [190, 240, 160], [170, 220, 255], [255, 200, 220], [255, 210, 160], [225, 210, 255]];

fn upgrade(mut d: Doc) -> Doc {
    if !d.text.trim().is_empty() && d.blocks.iter().all(|b| matches!(b, Block::Para(p) if p.is_empty())) {
        d.blocks = convert::from_markdown(&std::mem::take(&mut d.text));
    }
    d.text.clear();
    d.normalize();
    d
}

impl Scribe {
    fn file_name(&self, ext: &str) -> String {
        let n: String =
            self.ed.doc.title.trim().chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect();
        format!("{}.{ext}", if n.is_empty() { "document" } else { &n })
    }
    fn run(&mut self, what: &str) {
        let d = &self.ed.doc;
        match what {
            "docx" => {
                let (n, b) = (self.file_name("docx"), docx::write(d));
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export Word document")
                            .add_filter("Word document", &["docx"])
                            .set_file_name(n)
                    },
                    b,
                );
            }
            "html" => {
                let (n, b) = (self.file_name("html"), convert::to_html(d).into_bytes());
                crate::ui::files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export a web page (open it and print to PDF)")
                            .add_filter("Web page", &["html"])
                            .set_file_name(n)
                    },
                    b,
                );
            }
            "md" => {
                let (n, b) = (self.file_name("md"), convert::to_markdown(d).into_bytes());
                crate::ui::files::save_bytes(
                    move || crate::ui::files::Dialog::new().set_title("Export Markdown").add_filter("Markdown", &["md"]).set_file_name(n),
                    b,
                );
            }
            "txt" => {
                let (n, b) = (self.file_name("txt"), d.all_text().into_bytes());
                crate::ui::files::save_bytes(
                    move || crate::ui::files::Dialog::new().set_title("Export plain text").add_filter("Text", &["txt"]).set_file_name(n),
                    b,
                );
            }
            "open" => crate::ui::files::pick("scribe_open", || {
                crate::ui::files::Dialog::new().set_title("Open a document").add_filter("Documents", &["docx", "md", "markdown", "txt"])
            }),
            "image" => crate::ui::files::pick("scribe_img", || {
                crate::ui::files::Dialog::new().set_title("Insert a picture").add_filter("Pictures", &crate::imgfmt::EXTS)
            }),
            "undo" => self.ed.undo(),
            "redo" => self.ed.redo(),
            "find" => {
                self.ed.find.open = true;
                self.ed.find.replace = false;
                self.ed.find.focus = true;
            }
            "replace" => {
                self.ed.find.open = true;
                self.ed.find.replace = true;
                self.ed.find.focus = true;
            }
            _ => {}
        }
    }
    fn load(&mut self, p: &std::path::Path) -> bool {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let stem = p.file_stem().map_or_else(String::new, |s| s.to_string_lossy().to_string());
        let doc = match ext.as_str() {
            "docx" => std::fs::read(p).map_err(anyhow::Error::from).and_then(|b| docx::read(&b)),
            "md" | "markdown" => std::fs::read_to_string(p)
                .map_err(anyhow::Error::from)
                .map(|t| Doc { blocks: convert::from_markdown(&t), ..Doc::default() }),
            _ => std::fs::read_to_string(p).map_err(anyhow::Error::from).map(|t| Doc { blocks: convert::from_text(&t), ..Doc::default() }),
        };
        match doc {
            Ok(mut d) => {
                if d.title.trim().is_empty() {
                    d.title = stem;
                }
                d.normalize();
                self.ed.set_doc(d);
                self.ed.rev += 1;
                true
            }
            Err(e) => {
                notify(Level::Error, format!("Could not open {}: {e}", p.display()));
                false
            }
        }
    }

    fn format_bar(&mut self, ui: &mut egui::Ui) {
        let ed = &mut self.ed;
        let st = ed.cur_style();
        let pa = ed.cur_para();
        let ib = |ui: &mut egui::Ui, t: RichText, on: bool, tip: &str| {
            ui.add_sized(
                [28.0, 26.0],
                crate::theme::kit::Button::new(t)
                    .wrap_mode(egui::TextWrapMode::Extend)
                    .selected(on)
                    .frame_when_inactive(on)
                    .min_size(vec2(28.0, crate::theme::size::CONTROL)),
            )
            .on_hover_text(tip)
            .clicked()
        };
        let sep = |ui: &mut egui::Ui| {
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
        };
        let f = |s: f32| egui::FontId::new(s, theme::semibold());
        ui.spacing_mut().item_spacing.x = 2.0;
        crate::theme::kit::menu_button(ui, format!("{:.0}%", ed.zoom * 100.0), |ui| {
            for z in [0.5, 0.75, 0.9, 1.0, 1.25, 1.5, 2.0] {
                if crate::theme::btn_any(ui, format!("{:.0}%", z * 100.0)).clicked() {
                    ed.zoom = z;
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Zoom (Ctrl + wheel)");
        sep(ui);
        crate::theme::kit::ComboBox::from_id_salt("scribe_kind")
            .width(118.0)
            .selected_text(pa.kind.label())
            .show_ui(ui, |ui| {
                for k in [Kind::Body, Kind::Title, Kind::Subtitle, Kind::H1, Kind::H2, Kind::H3, Kind::Quote, Kind::Code] {
                    let size = match k {
                        Kind::Title => 20.0,
                        Kind::Subtitle => 15.0,
                        Kind::H1 => 17.0,
                        Kind::H2 => 15.0,
                        Kind::H3 => 14.0,
                        _ => 13.0,
                    };
                    let t = RichText::new(k.label()).size(size);
                    let t = if matches!(k, Kind::Title | Kind::H1 | Kind::H2 | Kind::H3) {
                        t.strong()
                    } else if k == Kind::Quote {
                        t.italics()
                    } else if k == Kind::Code {
                        t.monospace()
                    } else {
                        t
                    };
                    if crate::theme::kit::selectable_label(ui, pa.kind == k, t).clicked() {
                        ed.set_kind(k);
                    }
                }
            })
            .response
            .on_hover_text("Paragraph style (Ctrl+Alt+0..3)");
        word::font_menu(ui, ed, &st, &mut self.font_search);
        if ib(ui, RichText::new("−").size(crate::theme::text::ICON), false, "Smaller text (Ctrl+[)") {
            ed.size_step(-1);
        }
        let size = st.size.unwrap_or(rich::layout::base(pa.kind).size);
        crate::theme::kit::menu_button(ui, format!("{size:.0}"), |ui| {
            for z in [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 24.0, 30.0, 36.0, 48.0, 60.0, 72.0] {
                if crate::theme::btn_any(ui, format!("{z:.0}")).clicked() {
                    ed.style(move |s| s.size = Some(z));
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Text size (points)");
        if ib(ui, RichText::new("+").size(crate::theme::text::ICON), false, "Bigger text (Ctrl+])") {
            ed.size_step(1);
        }
        sep(ui);
        if ib(ui, RichText::new("B").font(f(14.0)), ed.is_on(|s| s.bold), "Bold (Ctrl+B)") {
            ed.toggle(|s| s.bold, |s, v| s.bold = v);
        }
        if ib(ui, RichText::new("I").italics().size(crate::theme::text::BODY), ed.is_on(|s| s.italic), "Italic (Ctrl+I)") {
            ed.toggle(|s| s.italic, |s, v| s.italic = v);
        }
        if ib(ui, RichText::new("U").underline().size(crate::theme::text::BODY), ed.is_on(|s| s.underline), "Underline (Ctrl+U)") {
            ed.toggle(|s| s.underline, |s, v| s.underline = v);
        }
        if ib(ui, RichText::new("S").strikethrough().size(crate::theme::text::BODY), ed.is_on(|s| s.strike), "Strikethrough (Alt+Shift+5)")
        {
            ed.toggle(|s| s.strike, |s, v| s.strike = v);
        }
        if ib(ui, RichText::new("x²").size(crate::theme::text::BODY), st.script == 1, "Superscript") {
            let on = st.script == 1;
            ed.style(move |s| s.script = if on { 0 } else { 1 });
        }
        if ib(ui, RichText::new("x₂").size(crate::theme::text::BODY), st.script == -1, "Subscript") {
            let on = st.script == -1;
            ed.style(move |s| s.script = if on { 0 } else { -1 });
        }
        let col = st.color.map_or(theme::TEXT, rich::layout::rgb);
        let r = ui
            .add_sized(
                [28.0, 26.0],
                crate::theme::kit::Button::new(RichText::new("A").font(f(14.0)).color(col).underline())
                    .wrap_mode(egui::TextWrapMode::Extend)
                    .min_size(vec2(28.0, crate::theme::size::CONTROL))
                    .frame_when_inactive(false),
            )
            .on_hover_text("Text colour");
        egui::Popup::menu(&r).show(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(170.0);
                if crate::theme::btn(ui, "Auto").clicked() {
                    ed.style(|s| s.color = None);
                    ui.close();
                }
                for c in COLOURS {
                    if ui
                        .add_sized(
                            [22.0, 22.0],
                            crate::theme::kit::Button::new("")
                                .wrap_mode(egui::TextWrapMode::Extend)
                                .fill(rich::layout::rgb(c))
                                .min_size(vec2(22.0, 22.0)),
                        )
                        .clicked()
                    {
                        ed.style(move |s| s.color = Some(c));
                        ui.close();
                    }
                }
            });
        });
        let r = ui
            .add_sized(
                [28.0, 26.0],
                crate::theme::kit::Button::new(
                    RichText::new("▮").size(crate::theme::text::ICON).color(st.highlight.map_or(crate::theme::WARNING, rich::layout::rgb)),
                )
                .wrap_mode(egui::TextWrapMode::Extend)
                .min_size(vec2(28.0, crate::theme::size::CONTROL))
                .frame_when_inactive(false),
            )
            .on_hover_text("Highlight");
        egui::Popup::menu(&r).show(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(170.0);
                if crate::theme::btn(ui, "None").clicked() {
                    ed.style(|s| s.highlight = None);
                    ui.close();
                }
                for c in MARKS {
                    if ui
                        .add_sized(
                            [22.0, 22.0],
                            crate::theme::kit::Button::new("")
                                .wrap_mode(egui::TextWrapMode::Extend)
                                .fill(rich::layout::rgb(c))
                                .min_size(vec2(22.0, 22.0)),
                        )
                        .clicked()
                    {
                        ed.style(move |s| s.highlight = Some(c));
                        ui.close();
                    }
                }
            });
        });
        if ib(ui, RichText::new("🔗").size(crate::theme::text::BODY), st.link.is_some(), "Link (Ctrl+K)") {
            ed.want_link = true;
        }
        sep(ui);
        for (a, g, tip) in [
            (Align::Left, "⬅", "Align left (Ctrl+Shift+L)"),
            (Align::Center, "↔", "Centre (Ctrl+Shift+E)"),
            (Align::Right, "➡", "Align right (Ctrl+Shift+R)"),
            (Align::Justify, "☰", "Justify (Ctrl+Shift+J)"),
        ] {
            if ib(ui, RichText::new(g).size(crate::theme::text::BODY), pa.align == a, tip) {
                ed.para(move |p| p.align = a);
            }
        }
        let r = ui
            .add_sized(
                [28.0, 26.0],
                crate::theme::kit::Button::new(RichText::new("↕").size(crate::theme::text::BODY))
                    .wrap_mode(egui::TextWrapMode::Extend)
                    .min_size(vec2(28.0, crate::theme::size::CONTROL))
                    .frame_when_inactive(false),
            )
            .on_hover_text("Line and paragraph spacing");
        egui::Popup::menu(&r).show(|ui| {
            for (v, l) in [(1.0, "Single"), (1.15, "1.15"), (1.5, "1.5"), (2.0, "Double")] {
                if crate::theme::kit::selectable_label(ui, (pa.spacing - v).abs() < 0.01, l).clicked() {
                    ed.para(move |p| p.spacing = v);
                    ui.close();
                }
            }
            ui.separator();
            if crate::theme::btn(ui, "Add space before").clicked() {
                ed.para(|p| p.before = Some(p.before.unwrap_or(0.0) + 12.0));
            }
            if crate::theme::btn(ui, "Add space after").clicked() {
                ed.para(|p| p.after = Some(p.after.unwrap_or(0.0) + 12.0));
            }
            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove custom spacing").color(crate::theme::DANGER)).clicked() {
                ed.para(|p| {
                    p.before = None;
                    p.after = None;
                    p.spacing = 0.0;
                });
                ui.close();
            }
        });
        sep(ui);
        if ib(ui, RichText::new("•≡").size(crate::theme::text::BODY), pa.list == Some(ListKind::Bullet), "Bulleted list (Ctrl+Shift+8)")
        {
            ed.toggle_list(ListKind::Bullet);
        }
        if ib(ui, RichText::new("1≡").size(crate::theme::text::BODY), pa.list == Some(ListKind::Number), "Numbered list (Ctrl+Shift+7)") {
            ed.toggle_list(ListKind::Number);
        }
        if ib(ui, RichText::new("☑").size(crate::theme::text::BODY), pa.list == Some(ListKind::Check), "Checklist (Ctrl+Shift+9)") {
            ed.toggle_list(ListKind::Check);
        }
        if ib(ui, RichText::new("⇤").size(crate::theme::text::BODY), false, "Decrease indent (Shift+Tab)") {
            ed.indent(-1);
        }
        if ib(ui, RichText::new("⇥").size(crate::theme::text::BODY), false, "Increase indent (Tab)") {
            ed.indent(1);
        }
        sep(ui);
        crate::theme::kit::menu_button(ui, "Insert ▾", |ui| {
            ui.set_min_width(200.0);
            if crate::theme::btn(ui, "Picture…").clicked() {
                self.todo.push("image");
                ui.close();
            }
            crate::theme::kit::menu_button(ui, "Table", |ui| {
                for (r, c) in [(2, 2), (3, 3), (4, 3), (5, 4), (8, 5)] {
                    if crate::theme::btn_any(ui, format!("{c} columns × {r} rows")).clicked() {
                        ed.insert_table(r, c);
                        ui.close();
                    }
                }
            });
            if crate::theme::btn(ui, "Link…   Ctrl+K").clicked() {
                ed.want_link = true;
                ui.close();
            }
            if crate::theme::btn(ui, "Horizontal line").clicked() {
                ed.insert_block(Block::Rule);
                ui.close();
            }
            if crate::theme::btn(ui, "Page break   Ctrl+Enter").clicked() {
                ed.page_break();
                ui.close();
            }
        })
        .response
        .on_hover_text("Pictures, tables, links, lines, page breaks");
        if ib(ui, RichText::new("T̸").size(crate::theme::text::BODY), false, "Clear formatting (Ctrl+\\)") {
            ed.clear_format();
        }
    }

    fn find_bar(&mut self, ui: &mut egui::Ui) {
        let ed = &mut self.ed;
        let n = ed.matches().len();
        egui::Frame::new().fill(theme::FIELD).inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let r =
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut ed.find.needle).hint_text("Find in document").desired_width(200.0));
                if ed.find.focus {
                    r.request_focus();
                    ed.find.focus = false;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let back = ui.input(|i| i.modifiers.shift);
                    ed.find_next(back);
                    r.request_focus();
                }
                ui.label(
                    RichText::new(if ed.find.needle.is_empty() { String::new() } else { format!("{n} found") }).color(theme::TEXT_MUTED),
                );
                if crate::theme::icon_btn(ui, "up", "").on_hover_text("Previous (Shift+Enter)").clicked() {
                    ed.find_next(true);
                }
                if crate::theme::icon_btn(ui, "down", "").on_hover_text("Next (Enter)").clicked() {
                    ed.find_next(false);
                }
                crate::forge_ui::toggle(ui, &mut ed.find.case, "Match case", "");
                if ed.find.replace {
                    ui.add_space(8.0);
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut ed.find.with).hint_text("Replace with").desired_width(160.0));
                    if crate::theme::btn(ui, "Replace").clicked() {
                        ed.replace_one();
                    }
                    if crate::theme::btn(ui, "Replace all").clicked() {
                        let k = ed.replace_all();
                        notify(Level::Info, format!("Replaced {k}"));
                    }
                } else if crate::theme::small(ui, "Replace…").clicked() {
                    ed.find.replace = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::icon_btn(ui, "close", "").on_hover_text("Close (Esc)").clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        ed.find.open = false;
                        ed.want_focus = true;
                    }
                });
            });
        });
    }

    fn page_setup(ui: &mut egui::Ui, d: &mut Doc) -> bool {
        let before = (d.page.clone(), d.header.clone(), d.footer.clone(), d.page_numbers);
        ui.set_min_width(280.0);
        theme::section(ui, "Paper");
        crate::theme::kit::ComboBox::from_id_salt("scribe_paper").width(240.0).selected_text(d.page.paper.label()).show_ui(ui, |ui| {
            for p in [Paper::A4, Paper::Letter, Paper::Legal, Paper::A5] {
                crate::theme::kit::selectable_value(ui, &mut d.page.paper, p, p.label());
            }
        });
        ui.horizontal(|ui| {
            crate::theme::kit::selectable_value(ui, &mut d.page.landscape, false, "Portrait");
            crate::theme::kit::selectable_value(ui, &mut d.page.landscape, true, "Landscape");
        });
        theme::section(ui, "Margins (cm)");
        egui::Grid::new("scribe_margins").num_columns(4).show(ui, |ui| {
            for (i, l) in ["Top", "Right", "Bottom", "Left"].iter().enumerate() {
                let mut cm = d.page.margins[i] / 28.3465;
                ui.label(*l);
                if ui.add(crate::theme::kit::DragValue::new(&mut cm).range(0.0..=8.0).speed(0.05).fixed_decimals(2)).changed() {
                    d.page.margins[i] = cm * 28.3465;
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        theme::section(ui, "Header and footer");
        ui.add(crate::theme::kit::TextEdit::singleline(&mut d.header).hint_text("Header: top of every page").desired_width(f32::INFINITY));
        ui.add(
            crate::theme::kit::TextEdit::singleline(&mut d.footer).hint_text("Footer: bottom of every page").desired_width(f32::INFINITY),
        );
        crate::forge_ui::toggle(ui, &mut d.page_numbers, "Page numbers", "");
        (d.page.clone(), d.header.clone(), d.footer.clone(), d.page_numbers) != before
    }
}

impl Tab for Scribe {
    fn undo_step(&mut self, redo: bool) -> bool {
        if redo {
            self.ed.redo()
        } else {
            self.ed.undo()
        }
        true
    }
    fn catches_drop(&self, p: &std::path::Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e))
    }
    fn id(&self) -> &'static str {
        "scribe"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if let Some(p) = crate::ui::files::take("scribe_open") {
            self.load(&p);
        }
        if let Some(p) = crate::ui::files::take("scribe_img") {
            match std::fs::read(&p) {
                Ok(b) => {
                    if !self.ed.insert_image(b) {
                        notify(Level::Error, "That picture could not be read. Use a PNG, JPG, WebP, GIF or BMP file".to_string());
                    }
                }
                Err(e) => notify(Level::Error, format!("Could not read {}: {e}", p.display())),
            }
        }
        let drops: Vec<std::path::PathBuf> = ui.ctx().input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for p in drops {
            if p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) {
                if let Ok(b) = std::fs::read(&p) {
                    self.ed.insert_image(b);
                }
            }
        }
        let mut title = self.ed.doc.title.clone();
        let mut title_changed = false;
        let (w, c) = self.ed.doc.word_count();
        theme::top_bar(
            ui,
            "scribe",
            |ui| {
                title_changed = ui
                    .add(
                        crate::theme::kit::TextEdit::singleline(&mut title)
                            .hint_text("Untitled document")
                            .desired_width(240.0)
                            .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
                    )
                    .changed();
                ui.label(RichText::new(format!("{w} {}", if w == 1 { "word" } else { "words" }))).on_hover_text(format!("{c} characters"));
            },
            |ui| {
                let r = theme::primary_button(
                    ui,
                    "export",
                    "Export",
                    "Save a copy as Word, a printable web page (PDF), Markdown or plain text",
                );
                crate::theme::export_window(&r, |ui| {
                    if crate::theme::btn(ui, "Word document (.docx)")
                        .on_hover_text("Opens in Word, LibreOffice, Google Docs, Pages")
                        .clicked()
                    {
                        self.todo.push("docx");
                        ui.close();
                    }
                    if crate::theme::btn_any(ui, "Web page (.html), print it to PDF")
                        .on_hover_text("Open it in a browser and print to PDF: pages, header and footer are kept")
                        .clicked()
                    {
                        self.todo.push("html");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Markdown (.md)").clicked() {
                        self.todo.push("md");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Plain text (.txt)").clicked() {
                        self.todo.push("txt");
                        ui.close();
                    }
                });
                theme::more_menu(ui, "More", |ui| {
                    if crate::theme::btn(ui, "Open a document (.docx, .md, .txt)…")
                        .on_hover_text("Replaces what is in Scribe now")
                        .clicked()
                    {
                        self.todo.push("open");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Find and replace   Ctrl+H").clicked() {
                        self.todo.push("replace");
                        ui.close();
                    }
                    ui.separator();
                    crate::forge_ui::toggle(ui, &mut self.outline, "Show the outline", "");
                });
                let r = theme::quiet_button(ui, "Page setup", "Paper size, orientation, margins, header, footer, page numbers");
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    if Self::page_setup(ui, &mut self.ed.doc) {
                        self.ed.rev += 1;
                    }
                });
            },
        );
        if title_changed {
            self.ed.doc.title = title;
            self.ed.rev += 1;
        }
        egui::Panel::top("scribe_menu")
            .frame(egui::Frame::new().fill(theme::FIELD).inner_margin(egui::Margin::symmetric(10, 2)))
            .show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("scribe_format")
            .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin { left: 10, right: 10, top: 4, bottom: 4 }))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| self.format_bar(ui));
            });
        if self.ed.find.open {
            egui::Panel::top("scribe_find").frame(egui::Frame::NONE).show(ui, |ui| self.find_bar(ui));
        }
        egui::Panel::bottom("scribe_status_bar").frame(theme::bar_card()).show(ui, |ui| self.status_bar(ui));
        if ui.input(|i| i.key_pressed(egui::Key::F7)) {
            self.proofing.open = !self.proofing.open;
        }
        self.proofing.tick(&mut self.ed, ui.ctx());
        if self.proofing.open {
            egui::Panel::right("scribe_proof")
                .default_size(290.0)
                .size_range(240.0..=440.0)
                .frame(theme::card())
                .show(ui, |ui| theme::fixed_panel(ui, |ui| self.proofing.panel(ui, &mut self.ed)));
        }
        if self.outline {
            egui::Panel::left("scribe_left").default_size(200.0).size_range(150.0..=300.0).frame(theme::card()).show(ui, |ui| {
                theme::fixed_panel(ui, |ui| {
                    theme::section(ui, "Outline");
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        let heads = self.ed.doc.headings();
                        if heads.is_empty() {
                            ui.label(
                                RichText::new("Headings show up here. Pick Heading 1 in the style box to make one.")
                                    .small()
                                    .color(theme::TEXT_MUTED),
                            );
                        }
                        for (l, t, at) in heads {
                            ui.horizontal(|ui| {
                                ui.add_space(l.saturating_sub(1) as f32 * 12.0);
                                let txt = RichText::new(if t.trim().is_empty() { "(empty heading)".to_string() } else { t })
                                    .color(if l <= 1 { theme::TEXT } else { theme::TEXT_SECONDARY });
                                if ui
                                    .add(crate::theme::kit::Button::new(txt).frame_when_inactive(false).truncate())
                                    .on_hover_text("Go to this heading")
                                    .clicked()
                                {
                                    self.ed.jump_to(at);
                                }
                            });
                        }
                    });
                })
            });
        }
        if self.ed.want_link {
            self.ed.want_link = false;
            self.link = (
                if self.ed.has_sel() {
                    let (a, b) = self.ed.sel();
                    self.ed.doc.plain(a, b)
                } else {
                    String::new()
                },
                self.ed.link_at_caret().unwrap_or_default(),
            );
            ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::unique("scribe_link_open"), true));
        }
        if ui.ctx().memory(|m| m.data.get_temp::<bool>(egui::Id::unique("scribe_link_open")).unwrap_or(false)) {
            let mut open = true;
            let mut done = false;
            window::Window::new("Link")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 120.0))
                .open(&mut open)
                .show(ui.ctx(), |ui| {
                    if !self.ed.has_sel() {
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.link.0).hint_text("Text to show").desired_width(320.0));
                    }
                    let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut self.link.1).hint_text("https://…").desired_width(320.0));
                    r.request_focus();
                    ui.horizontal(|ui| {
                        if theme::primary_button(ui, "link", "Apply", "Put the link on the text").clicked()
                            || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        {
                            done = true;
                        }
                        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove link").color(crate::theme::DANGER)).clicked() {
                            self.link.1.clear();
                            done = true;
                        }
                    });
                });
            if done {
                let (t, u) = self.link.clone();
                self.ed.set_link(&t, &u);
            }
            if done || !open {
                ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::unique("scribe_link_open"), false));
                self.ed.want_focus = true;
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| {
            if self.ruler {
                word::ruler(ui, &mut self.ed);
            }
            self.ed.show(ui);
        });
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::H)) {
            self.todo.push("replace");
        }
        if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) {
            self.todo.push("open");
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let md = "# Ferry Lights\n\nA short visual novel about the last night ferry between two islands.\n\n## The hook\n\nEvery passenger is **leaving something behind**. You run the snack bar and hear their stories.\n\n## Core loop\n\n- Serve a drink, hear a line\n- Pick what to say\n- Gifts unlock *new routes*\n\n## Scope\n\n1. Five passengers\n2. Three endings\n3. About two hours\n\n> The sea doesn't care where you're going.";
        let d = Doc {
            title: "Ferry Lights - pitch".into(),
            header: "Ferry Lights · design pitch".into(),
            footer: "Draft 3".into(),
            page_numbers: true,
            blocks: convert::from_markdown(md),
            ..Doc::default()
        };
        self.ed.set_doc(d);
        self.ed.rev += 1;
    }
    fn suggested_name(&self) -> Option<String> {
        Some(self.ed.doc.title.trim().to_string()).filter(|t| !t.is_empty())
    }
    fn help(&self) -> &'static str {
        "Type on the page. The bar above it formats like Google Docs: style, font, size, bold/italic/underline, colour, highlight, link, alignment, spacing, lists, indent, Insert (picture, table, link, line, page break)\nCtrl+B / I / U   Ctrl+K link   Ctrl+Alt+1..3 headings, Ctrl+Alt+0 normal   Tab / Shift+Tab indent lists   Ctrl+Enter page break   Ctrl+F find   Ctrl+H replace   Ctrl+Z / Y   Ctrl + wheel zoom\nF7 checks spelling and grammar; the font list has every font on this computer and takes your own .ttf and .otf files\nMenus along the top hold everything, like a word processor; drag the arrows on the ruler to change the margins\nDrop a picture on the page to insert it; drag its corner to resize\nPage setup: paper, orientation, margins, header, footer, page numbers   Export: Word (.docx), web page (print to PDF), Markdown, text   ⋯: open .docx / .md / .txt"
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "docx" | "md" | "markdown" | "txt"))
        {
            self.load(p)
        } else {
            false
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        crate::modules::json_entry("doc.json", &self.ed.doc, &Doc::default())
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let d = e.get("doc.json").and_then(|b| crate::project::parse::<Doc>(b)).unwrap_or_default();
        self.ed.set_doc(upgrade(d));
        self.ed.rev += 1;
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        self.ed.set_doc(Doc::default());
        self.ed.rev += 1;
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.ed.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Export document as Word (.docx)", "docx"),
            ("Export document as a web page", "html"),
            ("Export document as Markdown", "md"),
            ("Open a document", "open"),
            ("Find and replace", "replace"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["docx", "html", "md", "txt", "open", "replace", "find"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/scribe/tabs/scribe/tests.rs"]
mod tests;
