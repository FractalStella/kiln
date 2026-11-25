use super::*;
use crate::ember::docs::{self, Block, Docs, Kind, Origin, Span, Target};
use eframe::egui::{Color32, RichText};

const GROUPS: &[&str] = &["Guide", "Language", "Annotations", "Types", "C# style", "Event commands"];

#[derive(Default)]
pub(super) struct DocsUi { pub query: String, pub cur: Option<Target>, back: Vec<Target>, fwd: Vec<Target>, filter: String, top: bool }

impl DocsUi {
    pub fn go(&mut self, t: Target) { if self.cur.as_ref() == Some(&t) { return; } if let Some(c) = self.cur.take() { self.back.push(c); } self.fwd.clear(); self.cur = Some(t); self.top = true; self.filter.clear(); }
    fn step(&mut self, dir: i32) { if dir < 0 { if let Some(p) = self.back.pop() { if let Some(c) = self.cur.take() { self.fwd.push(c); } self.cur = Some(p); self.top = true; } } else if let Some(n) = self.fwd.pop() { if let Some(c) = self.cur.take() { self.back.push(c); } self.cur = Some(n); self.top = true; } }
}

fn accent() -> Color32 { Color32::from_rgb(130, 190, 255) }

fn is_rich(s: &str) -> bool { s.contains("```") }

pub(super) fn blocks_for(text: &str, ctx: &str) -> Vec<Block> { if is_rich(text) { docs::blocks_md(text) } else { docs::blocks_bbcode(text, ctx) } }

fn spans(ui: &mut egui::Ui, spans: &[Span], nav: &mut Option<Target>, size: f32) {
    ui.scope(|ui| { ui.spacing_mut().item_spacing = egui::vec2(0.0, 5.0); ui.spacing_mut().interact_size.y = size + 6.0; spans_inner(ui, spans, nav, size); });
}

fn spans_inner(ui: &mut egui::Ui, spans: &[Span], nav: &mut Option<Target>, size: f32) {
    ui.horizontal_wrapped(|ui| {
        for s in spans {
            match s {
                Span::Text(t) => { ui.label(RichText::new(t).size(size).line_height(Some(size * 1.5)).color(theme::BONE)); }
                Span::Bold(t) => { ui.label(RichText::new(t).size(size).line_height(Some(size * 1.5)).strong().color(theme::BONE)); }
                Span::Italic(t) => { ui.label(RichText::new(t).size(size).line_height(Some(size * 1.5)).italics().color(theme::BONE)); }
                Span::Code(t) => { ui.label(RichText::new(t).monospace().size(size).line_height(Some(size * 1.5)).color(theme::EMBER_HI)); }
                Span::Link(t, target) => { let r = ui.add(egui::Label::new(RichText::new(t).size(size).line_height(Some(size * 1.5)).color(accent()).underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand); if r.clicked() { *nav = Some(target.clone()); } }
            }
        }
    });
}

fn render(ui: &mut egui::Ui, blocks: &[Block], nav: &mut Option<Target>) {
    for b in blocks {
        match b {
            Block::Heading(h) => { ui.add_space(6.0); ui.label(RichText::new(h).size(15.0).strong().color(theme::BONE)); }
            Block::Para(s) => { spans(ui, s, nav, 13.0); ui.add_space(4.0); }
            Block::List(items) => { for i in items { ui.horizontal_top(|ui| { ui.label(RichText::new("•").color(theme::BONE3)); ui.vertical(|ui| spans(ui, i, nav, 13.0)); }); } ui.add_space(4.0); }
            Block::Code(c) => { code_box(ui, c); }
        }
    }
}

fn code_box(ui: &mut egui::Ui, code: &str) {
    egui::Frame::NONE.fill(theme::INK0).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if ui.small_button("Copy").clicked() { ui.ctx().copy_text(code.to_string()); } egui::ScrollArea::horizontal().id_salt(("code", code.len(), code.chars().take(12).collect::<String>())).show(ui, |ui| { ui.add(egui::Label::new(RichText::new(code).monospace().size(12.0).color(theme::BONE)).extend().selectable(true)); });
    });
    ui.add_space(6.0);
}

fn heading(ui: &mut egui::Ui, text: &str) { ui.add_space(10.0); ui.label(RichText::new(text.to_uppercase()).size(11.0).extra_letter_spacing(1.2).color(theme::BONE3)); ui.add_space(2.0); }

fn member_row(ui: &mut egui::Ui, class: &docs::ClassDoc, m: &docs::Member, nav: &mut Option<Target>) {
    let brief = docs::tooltip(&m.doc, &class.name, false);
    ui.horizontal_wrapped(|ui| {
        let r = ui.add(egui::Label::new(RichText::new(m.signature()).monospace().size(12.0).color(accent())).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.clicked() { *nav = Some(Target::Member(class.name.clone(), m.name.clone())); }
        if !m.q.is_empty() { ui.label(RichText::new(&m.q).size(10.5).color(theme::BONE3)); }
        if !brief.is_empty() { let first: String = brief.split('\n').next().unwrap_or("").chars().take(110).collect(); ui.label(RichText::new(format!("  {first}")).size(11.5).color(theme::BONE3)); }
    });
}

fn class_page(ui: &mut egui::Ui, d: &Docs, c: &docs::ClassDoc, selected: Option<&str>, filter: &mut String, nav: &mut Option<Target>) {
    ui.horizontal(|ui| { ui.label(RichText::new(&c.name).size(20.0).strong().color(theme::BONE)); ui.label(RichText::new(match c.origin { Origin::Godot => "Godot class", Origin::Kiln => "Kiln plugin", Origin::Project => "Your script" }).size(11.0).color(theme::BONE3)); });
    if c.origin == Origin::Kiln && !c.file.is_empty() { ui.label(RichText::new(format!("Script: addons/kiln_kit/{}  ·  switch the plugin on in Engine > Plugins", c.file)).size(11.5).color(theme::BONE3)); }
    let chain: Vec<&docs::ClassDoc> = d.chain(&c.name); if chain.len() > 1 || !c.inherits.is_empty() { ui.horizontal_wrapped(|ui| { ui.label(RichText::new("Inherits:").size(12.0).color(theme::BONE3)); for (i, p) in chain.iter().skip(1).enumerate() { if i > 0 { ui.label(RichText::new("<").size(12.0).color(theme::BONE3)); } if ui.link(RichText::new(&p.name).size(12.0)).clicked() { *nav = Some(Target::Class(p.name.clone())); } } if chain.len() <= 1 { ui.label(RichText::new(&c.inherits).size(12.0).color(theme::BONE2)); } }); }
    let kids = d.derived(&c.name); if !kids.is_empty() && c.origin == Origin::Godot { ui.horizontal_wrapped(|ui| { ui.label(RichText::new("Inherited by:").size(12.0).color(theme::BONE3)); for k in kids.iter().take(12) { if ui.link(RichText::new(*k).size(12.0)).clicked() { *nav = Some(Target::Class(k.to_string())); } } if kids.len() > 12 { ui.label(RichText::new(format!("and {} more", kids.len() - 12)).size(12.0).color(theme::BONE3)); } }); }
    if let Some(name) = selected { if let Some((owner, m)) = d.member(&c.name, name) { member_detail(ui, owner, m, nav); } }
    if !c.brief.is_empty() { ui.add_space(6.0); render(ui, &blocks_for(&c.brief, &c.name), nav); }
    if !c.desc.is_empty() && c.desc != c.brief { render(ui, &blocks_for(&c.desc, &c.name), nav); }
    for (title, url) in &c.tutorials { let url = url.replace("$DOCS_URL", "https://docs.godotengine.org/en/stable"); if ui.link(RichText::new(format!("Tutorial: {title}")).size(12.0)).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(url)); } }
    let own: Vec<&docs::Member> = c.members.iter().collect(); if own.len() > 8 { ui.add_space(6.0); ui.add(egui::TextEdit::singleline(filter).hint_text("Filter members").desired_width(240.0)); }
    let q = filter.trim().to_lowercase();
    for (kind, title) in [(Kind::Constructor, "Constructors"), (Kind::Property, "Properties"), (Kind::Method, "Methods"), (Kind::Signal, "Signals"), (Kind::Constant, "Constants"), (Kind::Operator, "Operators")] {
        let list: Vec<&docs::Member> = own.iter().copied().filter(|m| m.kind == kind && (q.is_empty() || m.name.to_lowercase().contains(&q))).collect(); if list.is_empty() { continue; }
        heading(ui, &format!("{title} ({})", list.len())); for m in list { member_row(ui, c, m, nav); }
    }
}

fn member_detail(ui: &mut egui::Ui, owner: &docs::ClassDoc, m: &docs::Member, nav: &mut Option<Target>) {
    ui.add_space(8.0);
    egui::Frame::NONE.fill(theme::INK2).corner_radius(8).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(format!("{} · {}", owner.name, match m.kind { Kind::Method => "method", Kind::Property => "property", Kind::Signal => "signal", Kind::Constant => "constant", Kind::Constructor => "constructor", Kind::Operator => "operator" })).size(11.0).color(theme::BONE3));
        ui.label(RichText::new(m.signature()).monospace().size(14.0).strong().color(theme::BONE));
        if !m.default.is_empty() && m.kind == Kind::Property { ui.label(RichText::new(format!("Default: {}", m.default)).size(11.5).color(theme::BONE3)); }
        if m.doc.trim().is_empty() { ui.label(RichText::new("No description yet.").size(12.0).color(theme::BONE3)); } else { render(ui, &blocks_for(&m.doc, &owner.name), nav); }
        if owner.origin == Origin::Kiln && m.line > 0 { ui.label(RichText::new(format!("Defined in {} at line {}", owner.file, m.line + 1)).size(11.0).color(theme::BONE3)); }
    });
}

fn entry_page(ui: &mut egui::Ui, e: &docs::Entry, nav: &mut Option<Target>) {
    ui.label(RichText::new(&e.group).size(11.0).color(theme::BONE3)); ui.label(RichText::new(&e.title).size(20.0).strong().color(theme::BONE));
    if !e.sig.is_empty() { ui.add_space(4.0); code_box(ui, &e.sig); }
    if !e.aliases.is_empty() { ui.label(RichText::new(format!("Also: {}", e.aliases.join(", "))).size(11.5).color(theme::BONE3)); }
    ui.add_space(4.0); render(ui, &docs::blocks_md(&e.body), nav);
}

fn home(ui: &mut egui::Ui, d: &Docs, nav: &mut Option<Target>) {
    ui.label(RichText::new("Reference").size(20.0).strong().color(theme::BONE));
    ui.label(RichText::new("Everything a Kiln program can use: the Ember language, the Kiln plugins' functions, the event commands and the full Godot class reference. Press F1 on a word in the code editor, or Ctrl+click a function, to land here.").size(12.5).color(theme::BONE2));
    ui.add_space(8.0);
    for g in GROUPS { let list: Vec<&docs::Entry> = d.entries.iter().filter(|e| e.group == *g).collect(); if list.is_empty() { continue; } heading(ui, g); ui.horizontal_wrapped(|ui| { for e in list.iter().take(60) { if ui.link(RichText::new(&e.title).size(12.5)).on_hover_text(&e.summary).clicked() { *nav = Some(Target::Entry(e.id.clone())); } } }); }
    let mut kiln: Vec<&docs::ClassDoc> = d.classes.values().filter(|c| c.origin == Origin::Kiln).collect(); kiln.sort_by(|a, b| a.name.cmp(&b.name));
    heading(ui, &format!("Kiln plugins ({})", kiln.len())); ui.horizontal_wrapped(|ui| { for c in kiln { if ui.link(RichText::new(&c.name).size(12.5)).on_hover_text(&c.brief).clicked() { *nav = Some(Target::Class(c.name.clone())); } } });
    let godot = d.classes.values().filter(|c| c.origin == Origin::Godot).count(); heading(ui, &format!("Godot classes ({godot})")); ui.label(RichText::new("Type a class name in the search box. Common starting points:").size(12.0).color(theme::BONE3));
    ui.horizontal_wrapped(|ui| { for n in ["Node", "Node2D", "Node3D", "Control", "CharacterBody2D", "CharacterBody3D", "Sprite2D", "AnimationPlayer", "Input", "Vector2", "Vector3", "Color", "Array", "Dictionary", "String", "Tween", "Timer", "AudioStreamPlayer", "Camera2D", "Camera3D", "@GlobalScope", "@GDScript"] { if d.class(n).is_some() && ui.link(RichText::new(n).size(12.5)).clicked() { *nav = Some(Target::Class(n.to_string())); } } });
}

impl Engine {
    pub(super) fn docs_open_at(&mut self, t: Target) { docs::warm(); self.xf.docs.go(t); self.xf.x.ep.doc_open = true; }

    pub(super) fn docs_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.ep.doc_open { return; }
        docs::warm();
        if self.xf.x.ep.doc_query != self.xf.x.ep.doc_for_query { self.xf.x.ep.doc_for_query = self.xf.x.ep.doc_query.clone(); self.xf.docs.query = self.xf.x.ep.doc_query.clone(); if let Some(d) = docs::get() { if let Some(h) = d.search(&self.xf.docs.query, 1).into_iter().next() { self.xf.docs.go(h.target); } } }
        let mut open = true; let mut nav: Option<Target> = None; let mut step = 0;
        let d = docs::get();
        egui::Window::new("Reference").open(&mut open).default_width(1000.0).default_height(640.0).resizable(true).show(ctx, |ui| {
            let Some(d) = d else { ui.label(RichText::new("Loading the reference…").color(theme::BONE3)); ctx.request_repaint_after(std::time::Duration::from_millis(100)); return };
            let st = &mut self.xf.docs;
            ui.horizontal(|ui| {
                if ui.add_enabled(!st.back.is_empty(), egui::Button::new("Back")).clicked() { step = -1; }
                if ui.add_enabled(!st.fwd.is_empty(), egui::Button::new("Forward")).clicked() { step = 1; }
                if ui.button("Home").clicked() { st.cur = None; st.top = true; }
                let r = ui.add(egui::TextEdit::singleline(&mut st.query).hint_text("Search Ember, Kiln plugins, event commands and Godot classes").desired_width(f32::INFINITY)); if r.changed() && !st.query.trim().is_empty() { st.cur = None; }
            });
            ui.separator();
            let full = ui.available_size(); let list_w = 300.0; let h = full.y.max(300.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(list_w, h), egui::Layout::top_down(egui::Align::Min), |ui| { ui.set_width(list_w); ui.set_height(h);
                egui::ScrollArea::vertical().id_salt("docs_list").auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(list_w - 14.0);
                    if st.query.trim().is_empty() {
                        for g in GROUPS { let list: Vec<&docs::Entry> = d.entries.iter().filter(|e| e.group == *g).collect(); if list.is_empty() { continue; } egui::CollapsingHeader::new(*g).default_open(*g == "Guide" || *g == "Language").show(ui, |ui| { for e in list { let on = st.cur == Some(Target::Entry(e.id.clone())); if ui.selectable_label(on, &e.title).clicked() { nav = Some(Target::Entry(e.id.clone())); } } }); }
                        let mut kiln: Vec<&docs::ClassDoc> = d.classes.values().filter(|c| c.origin == Origin::Kiln).collect(); kiln.sort_by(|a, b| a.name.cmp(&b.name));
                        egui::CollapsingHeader::new(format!("Kiln plugins ({})", kiln.len())).show(ui, |ui| { for c in kiln { let on = matches!(&st.cur, Some(Target::Class(n)) | Some(Target::Member(n, _)) if *n == c.name); if ui.selectable_label(on, &c.name).clicked() { nav = Some(Target::Class(c.name.clone())); } } });
                        ui.label(RichText::new("Godot classes: use the search box").size(11.5).color(theme::BONE3));
                    } else {
                        let hits = d.search(&st.query, 80); let mut last = String::new();
                        for h in &hits { if h.group != last { heading(ui, &h.group); last = h.group.clone(); } let r = ui.selectable_label(st.cur == Some(h.target.clone()), &h.label); if !h.detail.is_empty() { r.clone().on_hover_text(&h.detail); } if r.clicked() { nav = Some(h.target.clone()); } }
                        if hits.is_empty() { ui.label(RichText::new("Nothing found").color(theme::BONE3)); }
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
                        Some(Target::Entry(id)) => match d.entry(&id) { Some(e) => entry_page(ui, e, &mut nav), None => { ui.label(RichText::new(format!("No page for {id}")).color(theme::BONE3)); } },
                        Some(Target::Class(n)) => match d.class(&n) { Some(c) => class_page(ui, d, c, None, &mut st.filter, &mut nav), None => { ui.label(RichText::new(format!("{n} is not in the reference")).color(theme::BONE3)); } },
                        Some(Target::Member(c, m)) => match d.member(&c, &m) { Some((owner, _)) => { let owner = owner.name.clone(); match d.class(&c) { Some(cl) => class_page(ui, d, cl, Some(&m), &mut st.filter, &mut nav), None => { if let Some(o) = d.class(&owner) { class_page(ui, d, o, Some(&m), &mut st.filter, &mut nav); } } } } None => { ui.label(RichText::new(format!("{c}.{m} is not in the reference")).color(theme::BONE3)); if let Some(cl) = d.class(&c) { class_page(ui, d, cl, None, &mut st.filter, &mut nav); } } },
                        Some(Target::Url(u)) => { ui.ctx().open_url(egui::OpenUrl::new_tab(u)); st.cur = None; }
                    }
                    ui.add_space(14.0); ui.label(RichText::new("Godot class text: Godot Engine documentation, CC BY 3.0 (godotengine.org). Ember, event command and Kiln plugin text: Kiln.").size(10.5).color(theme::BONE3));
                });
                });
            });
        });
        if step != 0 { self.xf.docs.step(step); }
        if let Some(t) = nav { match t { Target::Url(u) => ctx.open_url(egui::OpenUrl::new_tab(u.replace("$DOCS_URL", "https://docs.godotengine.org/en/stable"))), other => self.xf.docs.go(other) } }
        if !open { self.xf.x.ep.doc_open = false; }
    }
}
