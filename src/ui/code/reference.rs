//! The reference browser: the Ember guide, Kiln plugins and Godot's classes. Code shows it as a page, Forge as a window.

use crate::gdscript::docs::{self, Block, Docs, Kind, Origin, Span, Target};
use crate::ui::theme;
use eframe::egui::{self, Color32, RichText};

const GROUPS: &[&str] = &["Guide", "Language", "Annotations", "Types", "C# style", "Event commands"];

#[derive(Default)]
pub struct Reference {
    pub open: bool,
    pub query: String,
    pub cur: Option<Target>,
    back: Vec<Target>,
    fwd: Vec<Target>,
    filter: String,
    top: bool,
}

impl Reference {
    /// Shows a page, opening the browser when it is closed.
    pub fn open_at(&mut self, t: Target) {
        docs::warm();
        self.open = true;
        self.go(t);
    }
    /// Shows the best match for a word, with the other matches in the list.
    pub fn open_for(&mut self, word: &str) {
        self.open = true;
        self.query = word.to_string();
        if let Some(hit) = docs::blocking().search(word, 1).into_iter().next() {
            self.go(hit.target);
        }
    }
    pub fn go(&mut self, t: Target) {
        if self.cur.as_ref() == Some(&t) {
            return;
        }
        if let Some(c) = self.cur.take() {
            self.back.push(c);
        }
        self.fwd.clear();
        self.cur = Some(t);
        self.top = true;
        self.filter.clear();
    }
    fn step(&mut self, dir: i32) {
        if dir < 0 {
            if let Some(p) = self.back.pop() {
                if let Some(c) = self.cur.take() {
                    self.fwd.push(c);
                }
                self.cur = Some(p);
                self.top = true;
            }
        } else if let Some(n) = self.fwd.pop() {
            if let Some(c) = self.cur.take() {
                self.back.push(c);
            }
            self.cur = Some(n);
            self.top = true;
        }
    }
}

fn accent() -> Color32 {
    theme::INFO
}

fn is_rich(s: &str) -> bool {
    s.contains("```")
}

fn blocks_for(text: &str, ctx: &str) -> Vec<Block> {
    if is_rich(text) { docs::blocks_md(text) } else { docs::blocks_bbcode(text, ctx) }
}

fn spans(ui: &mut egui::Ui, spans: &[Span], nav: &mut Option<Target>, size: f32) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 5.0);
        ui.spacing_mut().interact_size.y = size + 6.0;
        spans_inner(ui, spans, nav, size);
    });
}

fn spans_inner(ui: &mut egui::Ui, spans: &[Span], nav: &mut Option<Target>, size: f32) {
    ui.horizontal_wrapped(|ui| {
        for s in spans {
            match s {
                Span::Text(t) => {
                    ui.label(RichText::new(t).size(size).line_height(Some(size * 1.5)).color(theme::TEXT));
                }
                Span::Bold(t) => {
                    ui.label(RichText::new(t).size(size).line_height(Some(size * 1.5)).strong().color(theme::TEXT));
                }
                Span::Italic(t) => {
                    ui.label(RichText::new(t).size(size).line_height(Some(size * 1.5)).italics().color(theme::TEXT));
                }
                Span::Code(t) => {
                    ui.label(RichText::new(t).monospace().size(size).line_height(Some(size * 1.5)).color(theme::TEXT));
                }
                Span::Link(t, target) => {
                    let r = ui
                        .add(
                            egui::Label::new(RichText::new(t).size(size).line_height(Some(size * 1.5)).color(accent()))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if r.hovered() {
                        let y = r.rect.center().y + size * 0.62;
                        ui.painter()
                            .line_segment([egui::pos2(r.rect.left(), y), egui::pos2(r.rect.right(), y)], egui::Stroke::new(1.0, accent()));
                    }
                    if r.clicked() {
                        *nav = Some(target.clone());
                    }
                }
            }
        }
    });
}

fn render(ui: &mut egui::Ui, blocks: &[Block], nav: &mut Option<Target>) {
    for b in blocks {
        match b {
            Block::Heading(h) => {
                ui.add_space(6.0);
                ui.label(RichText::new(h).size(crate::theme::text::HEADING).strong().color(theme::TEXT));
            }
            Block::Para(s) => {
                spans(ui, s, nav, 13.0);
                ui.add_space(4.0);
            }
            Block::List(items) => {
                for i in items {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new("•").color(theme::TEXT_MUTED));
                        ui.vertical(|ui| spans(ui, i, nav, 13.0));
                    });
                }
                ui.add_space(4.0);
            }
            Block::Code(c) => {
                code_box(ui, c);
            }
        }
    }
}

fn code_box(ui: &mut egui::Ui, code: &str) {
    let r = egui::Frame::NONE
        .fill(theme::BACKGROUND)
        .corner_radius(8)
        .stroke(egui::Stroke::new(1.0, crate::theme::a(crate::theme::SHADOW, 160)))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if crate::ui::tip::titled(crate::theme::small(ui, "Copy"), "Copy this code", "Puts the whole example on the clipboard.")
                .clicked()
            {
                ui.ctx().copy_text(code.to_string());
            }
            crate::theme::bars_beside(ui);
            egui::ScrollArea::horizontal().id_salt(("code", code.len(), code.chars().take(12).collect::<String>())).show(ui, |ui| {
                ui.add(
                    egui::Label::new(RichText::new(code).monospace().size(crate::theme::text::BODY).color(theme::TEXT))
                        .extend()
                        .selectable(true),
                );
            });
        });
    let rect = r.response.rect;
    ui.painter().line_segment(
        [rect.left_bottom() + egui::vec2(8.0, -0.5), rect.right_bottom() + egui::vec2(-8.0, -0.5)],
        egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 14)),
    );
    ui.add_space(6.0);
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(text).size(crate::theme::text::SMALL).color(theme::TEXT));
    let y = ui.cursor().top();
    ui.painter().line_segment(
        [egui::pos2(ui.max_rect().left(), y), egui::pos2(ui.max_rect().right(), y)],
        egui::Stroke::new(1.0, crate::theme::a(crate::theme::SHADOW, 120)),
    );
    ui.add_space(4.0);
}

fn member_row(ui: &mut egui::Ui, class: &docs::ClassDoc, m: &docs::Member, nav: &mut Option<Target>) {
    let brief = docs::tooltip(&m.doc, &class.name, false);
    ui.horizontal_wrapped(|ui| {
        let r = ui
            .add(
                egui::Label::new(RichText::new(m.signature()).monospace().size(crate::theme::text::BODY).color(accent()))
                    .sense(egui::Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let r = crate::ui::tip::titled(r, &m.name, if brief.is_empty() { "No description yet. Click to open it." } else { &brief });
        if r.clicked() {
            *nav = Some(Target::Member(class.name.clone(), m.name.clone()));
        }
        if !m.q.is_empty() {
            ui.label(RichText::new(&m.q).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
        }
        if !brief.is_empty() {
            let first: String = brief.split('\n').next().unwrap_or("").chars().take(110).collect();
            ui.label(RichText::new(format!("  {first}")).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
        }
    });
}

fn class_page(ui: &mut egui::Ui, d: &Docs, c: &docs::ClassDoc, selected: Option<&str>, filter: &mut String, nav: &mut Option<Target>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(&c.name).font(egui::FontId::new(crate::theme::text::TITLE, theme::display())).color(theme::TEXT));
        crate::ui::tip::titled(
            crate::theme::kit::chip(
                ui,
                match c.origin {
                    Origin::Godot => "Engine class",
                    Origin::Kiln => "Kiln plugin",
                    Origin::Project => "Your script",
                },
                if c.origin == Origin::Kiln { crate::theme::Tone::Ember } else { crate::theme::Tone::Teal },
            ),
            "Where this comes from",
            match c.origin {
                Origin::Godot => "Part of the engine. Everything here works from Ember and GDScript.",
                Origin::Kiln => "A Kiln plugin: switch it on in Engine > Plugins, then call it by this name from any script.",
                Origin::Project => "Documented by the ## comments in your own script.",
            },
        );
    });
    if c.origin == Origin::Kiln && !c.file.is_empty() {
        ui.label(
            RichText::new(format!(
                "Script: {}  ·  install it in Engine > Plugins",
                crate::project::packages::file_res(&c.file).map_or_else(|| c.file.to_string(), |(_, res)| res)
            ))
            .size(crate::theme::text::BODY)
            .color(theme::TEXT_MUTED),
        );
    }
    let chain: Vec<&docs::ClassDoc> = d.chain(&c.name);
    if chain.len() > 1 || !c.inherits.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Inherits:").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            for (i, p) in chain.iter().skip(1).enumerate() {
                if i > 0 {
                    ui.label(RichText::new("<").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                }
                if crate::theme::kit::link(ui, RichText::new(&p.name).size(crate::theme::text::BODY)).clicked() {
                    *nav = Some(Target::Class(p.name.clone()));
                }
            }
            if chain.len() <= 1 {
                ui.label(RichText::new(&c.inherits).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
            }
        });
    }
    let kids = d.derived(&c.name);
    if !kids.is_empty() && c.origin == Origin::Godot {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Inherited by:").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            for k in kids.iter().take(12) {
                if crate::theme::kit::link(ui, RichText::new(*k).size(crate::theme::text::BODY)).clicked() {
                    *nav = Some(Target::Class(k.to_string()));
                }
            }
            if kids.len() > 12 {
                ui.label(RichText::new(format!("and {} more", kids.len() - 12)).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            }
        });
    }
    if let Some(name) = selected {
        if let Some((owner, m)) = d.member(&c.name, name) {
            member_detail(ui, owner, m, nav);
        }
    }
    if !c.brief.is_empty() {
        ui.add_space(6.0);
        render(ui, &blocks_for(&c.brief, &c.name), nav);
    }
    if !c.desc.is_empty() && c.desc != c.brief {
        render(ui, &blocks_for(&c.desc, &c.name), nav);
    }
    for (title, url) in &c.tutorials {
        let url = url.replace("$DOCS_URL", "https://docs.godotengine.org/en/stable");
        if crate::theme::kit::link(ui, RichText::new(format!("Tutorial: {title}")).size(crate::theme::text::BODY)).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
    }
    let own: Vec<&docs::Member> = c.members.iter().collect();
    let kinds = [
        (Kind::Constructor, "Constructors"),
        (Kind::Property, "Properties"),
        (Kind::Method, "Methods"),
        (Kind::Signal, "Signals"),
        (Kind::Constant, "Constants"),
        (Kind::Operator, "Operators"),
    ];
    let jump_id = egui::Id::unique(("docs_jump", &c.name));
    let present: Vec<(usize, &str, usize)> = kinds
        .iter()
        .enumerate()
        .filter_map(|(i, (k, t))| {
            let n = own.iter().filter(|m| m.kind == *k).count();
            (n > 0).then_some((i, *t, n))
        })
        .collect();
    if present.len() > 1 {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Jump to").size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
            for (i, title, n) in &present {
                if crate::theme::btn_any(ui, RichText::new(format!("{title} {n}")).size(crate::theme::text::BODY)).clicked() {
                    ui.data_mut(|d| d.insert_temp(jump_id, *i));
                }
            }
        });
    }
    if own.len() > 8 {
        ui.add_space(6.0);
        ui.add(crate::theme::kit::TextEdit::search(filter, "Filter members").desired_width(240.0));
    }
    let q = filter.trim().to_lowercase();
    let jump: Option<usize> = ui.data(|d| d.get_temp(jump_id));
    for (index, (kind, title)) in kinds.into_iter().enumerate() {
        let list: Vec<&docs::Member> =
            own.iter().copied().filter(|m| m.kind == kind && (q.is_empty() || m.name.to_lowercase().contains(&q))).collect();
        if list.is_empty() {
            continue;
        }
        heading(ui, &format!("{title} ({})", list.len()));
        if jump == Some(index) {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
            ui.data_mut(|d| d.remove::<usize>(jump_id));
        }
        for m in list {
            member_row(ui, c, m, nav);
        }
    }
}

fn member_detail(ui: &mut egui::Ui, owner: &docs::ClassDoc, m: &docs::Member, nav: &mut Option<Target>) {
    use crate::theme::Tone;
    ui.add_space(8.0);
    egui::Frame::NONE.fill(theme::DOCK).corner_radius(10).stroke(egui::Stroke::new(1.0, crate::theme::a(crate::theme::ACCENT, 70))).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            crate::theme::kit::chip(ui, match m.kind { Kind::Method => "method", Kind::Property => "property", Kind::Signal => "signal", Kind::Constant => "constant", Kind::Constructor => "constructor", Kind::Operator => "operator" }, Tone::Teal);
            if !m.q.is_empty() { crate::ui::tip::titled(crate::theme::kit::chip(ui, &m.q, Tone::Gold), &m.q, "A qualifier from the class reference: const methods do not change the object, static ones belong to the class, vararg takes any number of arguments."); }
            crate::ui::tip::titled(ui.label(RichText::new(&owner.name).size(crate::theme::text::BODY).color(theme::TEXT_MUTED)), "Defined in", "Class it comes from");
        });
        ui.add_space(4.0);
        spans(ui, &signature_spans(m), nav, 13.0);
        if !m.default.is_empty() && m.kind == Kind::Property { ui.label(RichText::new(format!("Default: {}", m.default)).size(crate::theme::text::BODY).color(theme::TEXT_MUTED)); }
        ui.add_space(4.0);
        if m.doc.trim().is_empty() { ui.label(RichText::new("No description yet.").size(crate::theme::text::BODY).color(theme::TEXT_MUTED)); } else { render(ui, &blocks_for(&m.doc, &owner.name), nav); }
        if owner.origin == Origin::Kiln && m.line > 0 { ui.label(RichText::new(format!("Defined in {} at line {}", owner.file, m.line + 1)).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED)); }
    });
}

fn type_span(ty: &str) -> Vec<Span> {
    let inner = ty.strip_prefix("Array[").and_then(|t| t.strip_suffix(']'));
    if let Some(inner) = inner {
        let mut out = type_span("Array");
        out.push(Span::Code("[".into()));
        out.extend(type_span(inner));
        out.push(Span::Code("]".into()));
        return out;
    }
    if ty.is_empty() || ty == "void" || !ty.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return vec![Span::Code(ty.to_string())];
    }
    vec![Span::Link(ty.to_string(), Target::Class(ty.to_string()))]
}

fn signature_spans(m: &docs::Member) -> Vec<Span> {
    let code = |t: &str| Span::Code(t.to_string());
    match m.kind {
        Kind::Method | Kind::Operator | Kind::Constructor | Kind::Signal => {
            let mut out = vec![code(&format!("{}(", if m.kind == Kind::Constructor { &m.ret } else { &m.name }))];
            for (i, a) in m.args.iter().enumerate() {
                if i > 0 {
                    out.push(code(", "));
                }
                out.push(code(&a.name));
                if !a.ty.is_empty() {
                    out.push(code(": "));
                    out.extend(type_span(&a.ty));
                }
                if !a.default.is_empty() {
                    out.push(code(&format!(" = {}", a.default)));
                }
            }
            out.push(code(")"));
            if m.kind == Kind::Method && !m.ret.is_empty() && m.ret != "void" {
                out.push(code(" -> "));
                out.extend(type_span(&m.ret));
            }
            out
        }
        _ if !m.ty.is_empty() => {
            let mut out = vec![code(&format!("{}: ", m.name))];
            out.extend(type_span(&m.ty));
            out
        }
        _ => vec![code(&m.signature())],
    }
}

fn entry_page(ui: &mut egui::Ui, e: &docs::Entry, nav: &mut Option<Target>) {
    ui.label(RichText::new(e.group.as_str()).size(crate::theme::text::SMALL).color(theme::TEXT));
    ui.label(RichText::new(&e.title).font(egui::FontId::new(crate::theme::text::TITLE, theme::display())).color(theme::TEXT));
    if !e.sig.is_empty() {
        ui.add_space(4.0);
        code_box(ui, &e.sig);
    }
    if !e.aliases.is_empty() {
        ui.label(RichText::new(format!("Also: {}", e.aliases.join(", "))).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
    }
    ui.add_space(4.0);
    render(ui, &docs::blocks_md(&e.body), nav);
}

fn home(ui: &mut egui::Ui, d: &Docs, nav: &mut Option<Target>) {
    use crate::theme::Tone;
    ui.label(RichText::new("Reference").font(egui::FontId::new(crate::theme::text::DISPLAY, theme::display())).color(theme::TEXT));
    ui.label(
        RichText::new("Shift+F1 on a word in the code editor opens its page.").size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY),
    );
    ui.add_space(10.0);
    let icons: [(&str, &str); 6] = [
        ("Guide", "book"),
        ("Language", "text"),
        ("Annotations", "plug"),
        ("Types", "cube"),
        ("C# style", "frame"),
        ("Event commands", "play"),
    ];
    for (g, ic) in icons {
        let list: Vec<&docs::Entry> = d.entries.iter().filter(|e| e.group == g).collect();
        if list.is_empty() {
            continue;
        }
        crate::theme::kit::section_card(ui, g, &format!("{} page{}", list.len(), if list.len() == 1 { "" } else { "s" }), ic, |ui| {
            ui.horizontal_wrapped(|ui| {
                for e in list.iter().take(70) {
                    let r = ui
                        .add(
                            egui::Label::new(RichText::new(&e.title).size(crate::theme::text::BODY).color(accent()))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if crate::ui::tip::titled(r, &e.title, &e.summary).clicked() {
                        *nav = Some(Target::Entry(e.id.clone()));
                    }
                    ui.add_space(6.0);
                }
            });
        });
    }
    let mut kiln: Vec<&docs::ClassDoc> = d.classes.values().filter(|c| c.origin == Origin::Kiln).collect();
    kiln.sort_by(|a, b| a.name.cmp(&b.name));
    crate::theme::kit::section_card(ui, "Kiln plugins", &format!("{} plugins you can switch on", kiln.len()), "plug", |ui| {
        ui.horizontal_wrapped(|ui| {
            for c in kiln {
                let r = ui
                    .add(
                        egui::Label::new(RichText::new(&c.name).size(crate::theme::text::BODY).color(accent())).sense(egui::Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if crate::ui::tip::titled(r, &c.name, &c.brief).clicked() {
                    *nav = Some(Target::Class(c.name.clone()));
                }
                ui.add_space(6.0);
            }
        });
    });
    let godot = d.classes.values().filter(|c| c.origin == Origin::Godot).count();
    crate::theme::kit::section_card(ui, "Engine classes", &format!("{godot} classes: search by name, or start here"), "chip", |ui| {
        ui.horizontal_wrapped(|ui| {
            for n in [
                "Node",
                "Node2D",
                "Node3D",
                "Control",
                "CharacterBody2D",
                "CharacterBody3D",
                "Sprite2D",
                "AnimationPlayer",
                "Input",
                "Vector2",
                "Vector3",
                "Color",
                "Array",
                "Dictionary",
                "String",
                "Tween",
                "Timer",
                "AudioStreamPlayer",
                "Camera2D",
                "Camera3D",
                "@GlobalScope",
                "@GDScript",
            ] {
                if let Some(c) = d.class(n) {
                    let r = ui
                        .add(egui::Label::new(RichText::new(n).size(crate::theme::text::BODY).color(accent())).sense(egui::Sense::click()))
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if crate::ui::tip::titled(r, n, &docs::tooltip(&c.brief, n, false)).clicked() {
                        *nav = Some(Target::Class(n.to_string()));
                    }
                    ui.add_space(6.0);
                }
            }
        });
    });
    let _ = Tone::Plain;
}

impl Reference {
    pub fn page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut nav: Option<Target> = None;
        let mut step = 0;
        docs::warm();
        let d = docs::get();
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
            let Some(d) = d else { ui.label(RichText::new("Loading the reference…").color(theme::TEXT_MUTED)); ctx.request_repaint_after(std::time::Duration::from_millis(100)); return };
            let st = &mut *self;
            ui.horizontal(|ui| {
                if crate::ui::tip::titled(crate::theme::btn_if(ui, !st.back.is_empty(), "Back").on_disabled_hover_text("Nothing to go back to"), "Back", "Return to the page you were reading.").clicked() { step = -1; }
                if crate::ui::tip::titled(crate::theme::btn_if(ui, !st.fwd.is_empty(), "Forward").on_disabled_hover_text("Nothing to go forward to"), "Forward", "Go to the page you came back from.").clicked() { step = 1; }
                if crate::ui::tip::titled(crate::theme::btn(ui, "Home"), "Reference home", "The overview: the guide, the language, Kiln plugins and engine classes.").clicked() { st.cur = None; st.top = true; }
                let r = crate::ui::tip::titled(ui.add(crate::theme::kit::TextEdit::search(&mut st.query, "Search Ember, Kiln plugins, event commands and engine classes").desired_width(f32::INFINITY)), "Search", "Type a word, a class (Node2D) or a member (CharacterBody2D.velocity). Everything is searched at once."); if r.changed() && !st.query.trim().is_empty() { st.cur = None; }
            });
            ui.separator();
            let full = ui.available_size(); let list_w = 300.0; let h = full.y.max(300.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(list_w, h), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(list_w); ui.set_height(h);
                egui::ScrollArea::vertical().id_salt("docs_list").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(list_w - 14.0);
                    if st.query.trim().is_empty() {
                        for g in GROUPS { let list: Vec<&docs::Entry> = d.entries.iter().filter(|e| e.group == *g).collect(); if list.is_empty() { continue; } crate::theme::kit::Fold::new(*g).default_open(*g == "Guide").show(ui, |ui| { for e in list { let on = st.cur == Some(Target::Entry(e.id.clone())); if crate::theme::kit::selectable_label(ui, on, &e.title).clicked() { nav = Some(Target::Entry(e.id.clone())); } } }); }
                        let mut kiln: Vec<&docs::ClassDoc> = d.classes.values().filter(|c| c.origin == Origin::Kiln).collect(); kiln.sort_by(|a, b| a.name.cmp(&b.name));
                        crate::theme::kit::Fold::new(format!("Kiln plugins ({})", kiln.len())).show(ui, |ui| { for c in kiln { let on = matches!(&st.cur, Some(Target::Class(n)) | Some(Target::Member(n, _)) if *n == c.name); if crate::theme::kit::selectable_label(ui, on, &c.name).clicked() { nav = Some(Target::Class(c.name.clone())); } } });
                        let family = |name: &str| -> &'static str {
                            let chain: Vec<String> = d.chain(name).iter().map(|x| x.name.clone()).collect();
                            let has = |n: &str| chain.iter().any(|x| x == n);
                            if has("Node2D") || has("CanvasItem") && !has("Control") { "2D nodes" } else if has("Node3D") { "3D nodes" } else if has("Control") { "Interface (Control)" } else if has("Node") { "Other nodes" } else if has("Resource") { "Resources" } else { "Everything else" }
                        };
                        let mut godot: Vec<&docs::ClassDoc> = d.classes.values().filter(|c| c.origin == Origin::Godot).collect();
                        godot.sort_by(|a, b| a.name.cmp(&b.name));
                        for fam in ["2D nodes", "3D nodes", "Interface (Control)", "Other nodes", "Resources", "Everything else"] {
                            let list: Vec<&&docs::ClassDoc> = godot.iter().filter(|c| family(&c.name) == fam).collect();
                            if list.is_empty() { continue; }
                            crate::theme::kit::Fold::new(format!("Engine: {fam} ({})", list.len())).id_salt(("docs_fam", fam)).show(ui, |ui| {
                                for c in list {
                                    let on = matches!(&st.cur, Some(Target::Class(n)) | Some(Target::Member(n, _)) if *n == c.name);
                                    if crate::theme::kit::selectable_label(ui, on, &c.name).clicked() { nav = Some(Target::Class(c.name.clone())); }
                                }
                            });
                        }
                    } else {
                        let hits = d.search(&st.query, 80); let mut last = String::new();
                        for h in &hits { if h.group != last { heading(ui, &h.group); last = h.group.clone(); } let r = crate::theme::kit::selectable_label(ui, st.cur == Some(h.target.clone()), &h.label); if !h.detail.is_empty() { r.clone().on_hover_text(&h.detail); } if r.clicked() { nav = Some(h.target.clone()); } }
                        if hits.is_empty() { crate::theme::empty_note(ui, "search", "Nothing found", "Try fewer letters, or search for a class name."); }
                    }
                });
                });
                ui.separator();
                let page_w = (ui.available_width() - 8.0).max(300.0);
                ui.allocate_ui_with_layout(egui::vec2(page_w, h), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(page_w); ui.set_height(h);
                let mut sa = egui::ScrollArea::vertical().id_salt("docs_page").auto_shrink([false, false]); if st.top { sa = sa.vertical_scroll_offset(0.0); st.top = false; }
                sa.show(ui, |ui| {
                    ui.set_width(page_w - 14.0);
                    match st.cur.clone() {
                        None => home(ui, d, &mut nav),
                        Some(Target::Entry(id)) => match d.entry(&id) { Some(e) => entry_page(ui, e, &mut nav), None => { ui.label(RichText::new(format!("No page for {id}")).color(theme::TEXT_MUTED)); } },
                        Some(Target::Class(n)) => match d.class(&n) { Some(c) => class_page(ui, d, c, None, &mut st.filter, &mut nav), None => { ui.label(RichText::new(format!("{n} is not in the reference")).color(theme::TEXT_MUTED)); } },
                        Some(Target::Member(c, m)) => match d.member(&c, &m) { Some((owner, _)) => { let owner = owner.name.clone(); match d.class(&c) { Some(cl) => class_page(ui, d, cl, Some(&m), &mut st.filter, &mut nav), None => { if let Some(o) = d.class(&owner) { class_page(ui, d, o, Some(&m), &mut st.filter, &mut nav); } } } } None => { ui.label(RichText::new(format!("{c}.{m} is not in the reference")).color(theme::TEXT_MUTED)); if let Some(cl) = d.class(&c) { class_page(ui, d, cl, None, &mut st.filter, &mut nav); } } },
                        Some(Target::Word(w)) => match crate::lang::dot_ember::help(&w) { Some(page) => render(ui, &docs::blocks_md(&page), &mut nav), None => { ui.label(RichText::new(format!("No page for {w}")).color(theme::TEXT_MUTED)); } },
                        Some(Target::Url(u)) => { ui.ctx().open_url(egui::OpenUrl::new_tab(u)); st.cur = None; }
                    }
                    ui.add_space(14.0); ui.label(RichText::new("Godot class text: Godot Engine documentation, CC BY 3.0 (godotengine.org). Ember, event command and Kiln plugin text: Kiln.").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                });
                });
            });
        });
        if step != 0 {
            self.step(step);
        }
        if let Some(t) = nav {
            match t {
                Target::Url(u) => ctx.open_url(egui::OpenUrl::new_tab(u.replace("$DOCS_URL", "https://docs.godotengine.org/en/stable"))),
                other => self.go(other),
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/reference/tests.rs"]
mod tests;
