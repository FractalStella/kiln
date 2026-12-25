use crate::gpu::Gpu;
use crate::modules::*;
use crate::ui::dialog::{self, Answer};
use eframe::egui_wgpu;
use egui::{Color32, RichText, pos2, vec2};
use std::collections::{HashMap, HashSet};
use std::path::Path;

pub(crate) mod addon;
use crate::formats::dialogue::{expr, ink_compile, ink_read, model};
mod canvas;
mod characters;
mod docks;
mod export;
mod images;
mod import;
mod ink;
mod ink_merge;
mod ink_panel;
mod playtest;
mod properties;
mod runner;
mod scenario;
mod tables;
mod undo;
use images::{Images, Img, portrait_tex};
use model::*;
use runner::{Event, Runner, State, TagVal};

pub fn new(_gpu: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(DialogueTab::new())
}

use crate::theme::{DANGER as RED, TEXT, TEXT_SECONDARY as DIM};
use crate::util::text::{b64, pl, unb64_lossy as unb64};
/// Why a control of the bar is greyed.
const NO_GRAPH: &str = "Make a conversation first";
const CHAR_COLORS: [&str; 5] = ["#e8400c", "#1f5fd6", "#2f7d32", "#8a5cd6", "#b57a00"];

#[derive(Default, Clone)]
struct Stage {
    who: String,
    color: Option<Color32>,
    face: Option<u32>,
    /// They stand at the right of the scene.
    right: bool,
    full: String,
    tags: Vec<String>,
    shown: f32,
    choices: Vec<String>,
    wait: Option<f32>,
    active: bool,
}
#[derive(Clone, Copy)]
enum PromptKind {
    NewGraph,
    RenameGraph,
    NewChar,
}
struct Prompt {
    kind: PromptKind,
    title: &'static str,
    text: String,
}
struct PickTex {
    name: String,
    sel: Option<usize>,
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/story/tabs/dialogue/ink_roundtrip_tests.rs"]
mod ink_roundtrip_tests;
#[cfg(test)]
#[path = "../../../../tests/unit/modules/story/tabs/dialogue/shared_script_tests.rs"]
mod shared_script_tests;

pub struct DialogueTab {
    d: Dialogue,
    images: Images,
    gid: String,
    /// The conversations with a tab, in order.
    open: Vec<String>,
    sel: String,
    charid: String,
    cv: canvas::Cv,
    undo: undo::Past,
    runner: Option<Runner>,
    stage: Stage,
    rlog: Vec<String>,
    seed: u64,
    status: String,
    export: export::ExportPick,
    prompt: Option<Prompt>,
    reopen: Option<(PromptKind, &'static str)>,
    pick: Option<PickTex>,
    canvas_ms: f32,
    test_result: String,
    want_size: Option<egui::Vec2>,
    ev_cursor: u64,
    panels: docks::State,
    /// Add the sample story at the end of this frame.
    sample_asked: bool,
    last_sel: String,
    more: std::collections::BTreeSet<String>,
    inline: Option<canvas::Inline>,
    past: Vec<(Runner, Stage, usize)>,
    follow: bool,
    followed: String,
    ink_text: Option<(String, Vec<String>)>,
    /// The story that text was written from.
    ink_base: Option<Dialogue>,
    /// The text is an ink file with mistakes: once it reads correctly its conversations are added to the story.
    ink_file: bool,
    /// Give the keyboard to the main field of the Properties panel at the next frame.
    type_main: bool,
    ink_typed: Option<std::time::Instant>,
    /// The conversation in front and the changes of the story when the text was last written.
    ink_seen: Option<(u64, String)>,
    /// The character the picture dialog was opened for.
    portraits_for: String,
    /// The conversation the play test was started in.
    played: String,
    /// The changes of the story when the idle play test last read its variables.
    starts_seen: u64,
}

impl DialogueTab {
    fn new() -> Self {
        DialogueTab {
            d: Dialogue::default(),
            images: Images::default(),
            gid: String::new(),
            open: vec![],
            sel: String::new(),
            charid: String::new(),
            cv: canvas::Cv::default(),
            undo: undo::Past::new(),
            runner: None,
            stage: Stage::default(),
            rlog: vec![],
            seed: 0x2545F4914F6CDD1D,
            status: String::new(),
            export: export::ExportPick::default(),
            prompt: None,
            reopen: None,
            pick: None,
            canvas_ms: 0.0,
            test_result: String::new(),
            want_size: None,
            ev_cursor: 0,
            panels: docks::State::default(),
            sample_asked: false,
            last_sel: String::new(),
            more: Default::default(),
            inline: None,
            past: vec![],
            follow: true,
            followed: String::new(),
            ink_text: None,
            ink_base: None,
            ink_file: false,
            type_main: false,
            ink_typed: None,
            ink_seen: None,
            portraits_for: String::new(),
            played: String::new(),
            starts_seen: 0,
        }
    }
    fn gi(&self) -> Option<usize> {
        self.d.graphs.iter().position(|g| g.id == self.gid)
    }
    fn remove_node(&mut self, id: &str) {
        let Some(gi) = self.gi() else { return };
        self.d.graphs[gi].remove_node(id);
        if self.sel == id {
            self.sel.clear();
        }
        self.mark_struct();
    }
    fn fix_refs(&mut self) {
        if self.gi().is_none() {
            self.gid = self.d.graphs.first().map(|g| g.id.clone()).unwrap_or_default();
            self.cv.open_next = true;
        }
        if !self.d.characters.iter().any(|c| c.id == self.charid) {
            self.charid = self.d.characters.first().map(|c| c.id.clone()).unwrap_or_default();
        }
        if let Some(gi) = self.gi() {
            if !self.sel.is_empty() && self.d.graphs[gi].node(&self.sel).is_none() {
                self.sel.clear();
            }
            self.more.retain(|id| self.d.graphs[gi].node(id).is_some());
        } else {
            self.sel.clear();
        }
        self.runner = None;
        self.stage = Stage::default();
    }

    /// Adds a character and shows it.
    fn add_character(&mut self, name: &str) {
        let colour = CHAR_COLORS[self.d.characters.len() % CHAR_COLORS.len()];
        let c = Character::new(name, colour);
        self.charid = c.id.clone();
        self.d.characters.push(c);
        self.mark_struct();
    }

    fn auto_layout(&mut self) {
        if let Some(gi) = self.gi() {
            model::auto_layout(&mut self.d.graphs[gi], &|n| (canvas::node_w(n.ty), canvas::node_h(n)));
            self.cv.open_next = true;
            self.mark_struct();
        }
    }
    fn load_sample(&mut self, cx: &mut TabCtx) {
        let images = &mut self.images;
        let shared = &mut *cx.shared;
        let id = make_sample(&mut self.d, &mut |name, px| {
            let sid = shared.add_texture(name, 32, 32, px.clone());
            let iid = images.add(name, 32, 32, px);
            images.link(iid, sid, 1);
            iid
        });
        self.gid = id;
        self.sel.clear();
        self.charid = self.d.characters.first().map(|c| c.id.clone()).unwrap_or_default();
        self.cv.open_next = true;
        self.runner = None;
        self.stage = Stage::default();
        self.mark_struct();
        self.commit_now();
        self.status = "Added \"Sample: The Gatekeeper\". Press Start under Play test to try it.".into();
    }
    fn edit_in_paint(&mut self, img_id: u32, cx: &mut TabCtx) {
        let Some(im) = self.images.list.iter_mut().find(|i| i.id == img_id) else { return };
        let sid = match im.shared.filter(|s| cx.shared.texture(*s).is_some()) {
            Some(s) => s,
            None => {
                let s = cx.shared.add_texture(&im.name, im.w, im.h, (*im.rgba).clone());
                im.shared = Some(s);
                im.rev = 1;
                self.undo.touch();
                s
            }
        };
        cx.shared.request_focus(sid);
        request_tab("paint");
        self.status = format!("Editing \"{}\" in Paint - changes come back here automatically", im.name);
    }
    fn sync_shared(&mut self, cx: &mut TabCtx) {
        for ev in cx.shared.poll(&mut self.ev_cursor) {
            match ev {
                SharedEvent::Updated(id) => {
                    if let (Some(im), Some(t)) = (self.images.list.iter_mut().find(|i| i.shared == Some(id)), cx.shared.texture(id)) {
                        if t.rev != im.rev {
                            im.w = t.w;
                            im.h = t.h;
                            im.rgba = t.rgba.clone();
                            im.rev = t.rev;
                            im.tex = None;
                            self.undo.touch();
                        }
                    }
                }
                SharedEvent::Removed(id) => {
                    for im in self.images.list.iter_mut().filter(|i| i.shared == Some(id)) {
                        im.shared = None;
                    }
                }
                SharedEvent::Reset => {
                    for im in self.images.list.iter_mut() {
                        im.shared = None;
                    }
                }
                _ => {}
            }
        }
    }

    /// Shows another conversation, from its start.
    fn show_graph(&mut self, id: String) {
        if id == self.gid {
            return;
        }
        self.gid = id;
        self.sel.clear();
        self.cv.open_next = true;
        self.runner = None;
        self.stage = Stage::default();
    }

    /// The open conversations as tabs. A tab that is closed stays in the Conversations panel.
    fn conversation_tabs(&mut self, ui: &mut egui::Ui) {
        use crate::ui::open_items::{self, Item, Picture, Strip};
        if self.d.graphs.is_empty() {
            return;
        }
        let ids: Vec<String> = self.d.graphs.iter().map(|g| g.id.clone()).collect();
        let cur = self.gi().map(|gi| ids[gi].clone());
        open_items::settle(&mut self.open, &ids, cur.as_ref());
        let mut new = false;
        let graphs = &self.d.graphs;
        let strip = Strip { id: "story_tabs", thing: "conversation", open: &mut self.open, cur };
        let out = strip.show(
            ui,
            |id| {
                let g = graphs.iter().find(|g| g.id == *id)?;
                Some(Item { name: g.name.clone(), tip: String::new(), unsaved: false, picture: Picture::Glyph("dialogue") })
            },
            |ui| new = crate::theme::icon_btn(ui, "plus", "New conversation").clicked(),
        );
        if let Some(id) = out.show.or(out.rename.clone()) {
            self.show_graph(id);
        }
        if out.rename.is_some() {
            self.ask_rename_graph();
        }
        if new {
            self.ask_new_graph();
        }
    }

    fn ask_new_graph(&mut self) {
        let text = free_name("Conversation 1", self.d.graphs.iter().map(|g| g.name.as_str()));
        self.prompt = Some(Prompt { kind: PromptKind::NewGraph, title: "New conversation", text });
    }
    fn ask_rename_graph(&mut self) {
        if let Some(gi) = self.gi() {
            let text = self.d.graphs[gi].name.clone();
            self.prompt = Some(Prompt { kind: PromptKind::RenameGraph, title: "Rename conversation", text });
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        // With every name out, then the kinds of node as icons.
        const FOLDS: usize = 2;
        let (mut add, mut tidy, mut zoom) = (None, false, None);
        let open = self.gi().is_some();
        let scale = self.cv.view.scale();
        let height = crate::theme::size::BAR;
        crate::theme::tool_strip(ui, "dialogue", |ui| {
            crate::theme::folding_bar(ui, "dialogue", "nodes", height, FOLDS, |ui, end, fold| match end {
                crate::theme::End::Left => {
                    if fold == 0 {
                        ui.label(egui::RichText::new("Add").color(crate::theme::TEXT_MUTED));
                    }
                    crate::theme::enabled_group(ui, open, NO_GRAPH, |ui| {
                        for (kind, ty) in ADD_ORDER.iter().enumerate() {
                            let tip =
                                format!("Add {}. {} It goes after the selected node, or in the middle of the view", ty.label(), ty.desc());
                            let name = if fold == 0 { ty.label() } else { "" };
                            if crate::theme::icon_text_button(ui, canvas::icon(*ty), name, false, &tip).clicked() {
                                add = Some(kind);
                            }
                        }
                    });
                }
                // Laid out from the right end.
                crate::theme::End::Right => {
                    let tips = ["Zoom in", "Zoom out", "Actual size (100%)", "Show the whole conversation"];
                    zoom = crate::ui::canvas2d::zoom_buttons(ui, scale, open, tips);
                    crate::theme::enabled_group(ui, open, NO_GRAPH, |ui| {
                        tidy = crate::theme::quiet_button(ui, "Tidy", "Lay the nodes out neatly, left to right").clicked();
                    });
                }
            });
        });
        if add.is_some() {
            self.add_after_selected(add);
        }
        if tidy {
            self.auto_layout();
        }
        use crate::ui::canvas2d::{ZOOM_STEP, Zoom};
        match zoom {
            Some(Zoom::In) => self.cv.view.zoom_to(scale * ZOOM_STEP),
            Some(Zoom::Out) => self.cv.view.zoom_to(scale / ZOOM_STEP),
            Some(Zoom::Actual) => self.cv.view.zoom_to(1.0),
            Some(Zoom::Fit) => self.cv.view.fit(),
            None => {}
        }
    }

    fn prompt_window(&mut self, ctx: &egui::Context) {
        if self.prompt.is_none()
            && let Some((kind, title)) = self.reopen.take()
        {
            self.prompt = Some(Prompt { kind, title, text: String::new() });
        }
        let Some(p) = &mut self.prompt else { return };
        let verb = if matches!(p.kind, PromptKind::RenameGraph) { "Rename" } else { "Create" };
        let answer = dialog::ask_text(ctx, p.title, &mut p.text, "Name", verb);
        if answer == Answer::Cancel {
            self.prompt = None;
            return;
        }
        if answer == Answer::Main {
            let again = ctx.input(|i| i.modifiers.command);
            let p = self.prompt.take().unwrap();
            if again && !p.text.trim().is_empty() && !matches!(p.kind, PromptKind::RenameGraph) {
                self.reopen = Some((p.kind, p.title));
            }
            let name = p.text.trim().to_string();
            if name.is_empty() {
                return;
            }
            match p.kind {
                PromptKind::NewGraph => {
                    let name = free_name(&name, self.d.graphs.iter().map(|g| g.name.as_str()));
                    let g = Graph::new(&name);
                    self.gid = g.id.clone();
                    self.d.graphs.push(g);
                    self.sel.clear();
                    self.cv.open_next = true;
                    self.runner = None;
                }
                PromptKind::RenameGraph => {
                    if let Some(gi) = self.gi() {
                        let others = self.d.graphs.iter().filter(|g| g.id != self.gid);
                        self.d.graphs[gi].name = free_name(&name, others.map(|g| g.name.as_str()));
                    }
                }
                PromptKind::NewChar => {
                    self.add_character(&name);
                }
            }
            self.mark_struct();
            self.commit_now();
        }
    }
}

/// `name`, or with the next free number when it is taken: "Talk", "Talk 2".
fn free_name<'a>(name: &str, taken: impl Iterator<Item = &'a str>) -> String {
    let taken: HashSet<&str> = taken.collect();
    if !taken.contains(name) {
        return name.to_string();
    }
    let digits = name.len() - name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (stem, number) = name.split_at(name.len() - digits);
    let (stem, from) = if stem.ends_with(' ') { (stem.trim_end(), number.parse().unwrap_or(1)) } else { (name, 1u32) };
    (from.saturating_add(1)..).map(|n| format!("{stem} {n}")).find(|n| !taken.contains(n.as_str())).unwrap_or_default()
}

impl DialogueTab {
    fn status_bar(&self, ui: &mut egui::Ui) {
        let open = self.gi().map(|gi| &self.d.graphs[gi]);
        crate::theme::status_bar(
            ui,
            "story",
            |ui| {
                if let Some(g) = open {
                    crate::theme::fact(ui, "nodes", pl(format!("{} node(s), {} selected", g.nodes.len(), self.picked_ids().len())));
                }
                if !self.test_result.is_empty() {
                    crate::theme::hint(ui, &self.test_result);
                }
            },
            |ui| {
                crate::theme::fact(ui, "characters", pl(format!("{} character(s)", self.d.characters.len())));
                crate::theme::fact(ui, "conversations", pl(format!("{} conversation(s)", self.d.graphs.len())));
                if crate::theme::dev() {
                    let (nodes, wires) = self.cv.view.drawn;
                    crate::theme::fact(ui, "drawn", pl(format!("{nodes} node(s), {wires} wires in {:.2} ms", self.canvas_ms)));
                }
            },
        );
    }
}
impl Tab for DialogueTab {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.step_story(redo);
        true
    }
    fn undo_next(&self, redo: bool) -> UndoNext {
        self.undo.next(redo)
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.d.graphs.iter().all(|g| g.nodes.len() < 2) {
            return vec![];
        }
        let (story, pictures, name) = (self.d.clone(), self.images.pixels(), addon::slug(stem));
        vec![crate::auto_export::ForgeFile::set("", move || {
            let mut files = addon::build_files(&story, &name, &|id| pictures.get(&id)?.png())?;
            files.push((format!("kiln_samples/story/{name}.tscn"), addon::sample_scene(&name).into_bytes()));
            Ok(files)
        })]
    }
    fn asset_bytes(&mut self, ext: &str, _cx: &mut TabCtx) -> Option<anyhow::Result<Vec<u8>>> {
        let made = |files: Vec<(String, Vec<u8>)>| files.into_iter().find(|f| f.0.ends_with(&format!(".{ext}"))).map(|f| f.1);
        (ext == crate::formats::dialogue::GAME_EXT)
            .then(|| self.files("story").and_then(|files| made(files).ok_or_else(|| anyhow::anyhow!("There is no story to save yet"))))
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        if self.d.graphs.is_empty() {
            return vec![];
        }
        let (story, pictures) = (self.d.clone(), self.images.pixels());
        vec![crate::project::assets::Provided {
            source: "dialogue".into(),
            kind: crate::project::assets::Kind::Dialogue,
            name: "Dialogue addon".into(),
            detail: pl(format!("{} conversation(s)", self.d.graphs.len())),
            files: std::sync::Arc::new(move || {
                addon::build_files(&story, "story", &|id| pictures.get(&id)?.png()).unwrap_or_else(|e| {
                    notify(Level::Error, e.to_string());
                    vec![]
                })
            }),
        }]
    }
    fn id(&self) -> &'static str {
        "dialogue"
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if crate::ui::menu::item(ui, "import", "Import JSON…")
            .on_hover_text("Adds the conversations of a Kiln dialogue JSON file")
            .clicked()
        {
            crate::ui::files::pick("dlg_json", || crate::ui::files::Dialog::new().add_filter("KILN dialogue graphs", &["json"]));
            ui.close();
        }
        ui.separator();
        self.panel_rows(ui);
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if self.prompt.is_none() && !ui.ctx().text_edit_focused() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
            self.ask_rename_graph();
        }
        let ctx = ui.ctx().clone();
        if !ctx.text_edit_focused() && ctx.input(|i| i.modifiers.command) {
            let (z, y, shift) = ctx.input(|i| (i.key_pressed(egui::Key::Z), i.key_pressed(egui::Key::Y), i.modifiers.shift));
            if z && !shift {
                self.step_story(false);
            } else if y || (z && shift) {
                self.step_story(true);
            }
        }
        self.sync_shared(cx);
        self.tick_stage(cx.dt, &ctx);
        if self.panels.play_test
            && self.follow
            && let Some((graph, node)) = self.runner.as_ref().filter(|r| r.state != State::Idle).map(|r| (r.graph.clone(), r.node.clone()))
            && self.followed != node
        {
            self.followed = node.clone();
            if graph != self.gid {
                self.gid = graph;
                self.sel.clear();
                self.more.clear();
                self.cv.open_next = false;
            }
            self.follow_node(&node);
        }
        if let Some(sz) = self.want_size.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(sz + vec2(104.0, 0.0)));
        }
        if let Some(p) = crate::ui::files::take("dlg_json") {
            self.status = match std::fs::read(&p).map_err(anyhow::Error::from).and_then(|b| self.import_json(&b)) {
                Ok(s) => s,
                Err(e) => format!("Import failed: {e}"),
            };
        }
        if self.sel != self.last_sel {
            if !self.sel.is_empty() {
                self.show_properties(&ctx);
            }
            self.last_sel = self.sel.clone();
        }
        self.conversation_tabs(ui);
        self.top_bar(ui);
        self.status_bar(ui);
        self.docks_ui(ui, cx);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            let t = std::time::Instant::now();
            self.canvas(ui);
            self.canvas_ms = self.canvas_ms * 0.9 + t.elapsed().as_secs_f32() * 1000.0 * 0.1;
        });
        if std::mem::take(&mut self.sample_asked) {
            self.load_sample(cx);
        }
        self.prompt_window(&ctx);
        self.flush_undo(&ctx);
        flush_status(&mut self.status);
    }
    fn open_path_active(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) {
            if !self.d.characters.iter().any(|c| c.id == self.charid) {
                self.add_character(&format!("Character {}", self.d.characters.len() + 1));
            }
            let id = self.charid.clone();
            self.import_images(&id, vec![p.to_path_buf()], cx);
            return true;
        }
        self.open_path(p, cx)
    }
    fn open_path(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        let Some(done) = self.import_file(p, cx) else { return false };
        self.status = done.unwrap_or_else(|e| format!("Import failed: {e:#}"));
        true
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.d.graphs.is_empty() && self.d.characters.is_empty() && self.d.variables.is_empty() {
            return vec![];
        }
        let used: HashSet<u32> = self.d.characters.iter().flat_map(|c| c.portraits.iter()).filter_map(|p| p.tex).collect();
        let imgs: Vec<_> = self.images.list.iter().filter(|i| used.contains(&i.id)).collect();
        let meta = serde_json::json!({"dialogue": self.d, "images": imgs.iter().map(|i| serde_json::json!({"id": i.id, "name": i.name, "shared": i.shared, "rev": i.rev})).collect::<Vec<_>>(), "next_img": self.images.next, "gid": self.gid, "charid": self.charid});
        let mut out = vec![("doc.json".to_string(), serde_json::to_vec(&meta).unwrap_or_default())];
        for i in imgs {
            if let Some(b) = self.images.png(i.id) {
                out.push((format!("img/{}.png", i.id), b));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let Some(v) = e.get("doc.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)) else {
            notify(Level::Error, "Could not read the Dialogue data of this project");
            return;
        };
        let mut d = match serde_json::from_value::<Dialogue>(v["dialogue"].clone()) {
            Ok(d) => d,
            Err(er) => {
                notify(Level::Error, format!("Could not load the Dialogue data of this project: {er}"));
                return;
            }
        };
        d.drop_broken_links();
        let mut images = Images { list: vec![], next: v["next_img"].as_u64().unwrap_or(0) as u32 };
        for im in v["images"].as_array().cloned().unwrap_or_default() {
            let id = im["id"].as_u64().unwrap_or(0) as u32;
            let picture = e.get(&format!("img/{id}.png")).and_then(|b| crate::imgfmt::decode_rgba(b));
            if picture.is_none() {
                crate::project::note_damage(format!("portrait {id}"));
            }
            if let Some((w, h, px)) = picture {
                let link = im["shared"].as_u64().map(|s| s as u32).and_then(|s| cx.shared.texture(s).map(|t| (s, t.rev)));
                images.list.push(Img {
                    id,
                    name: im["name"].as_str().unwrap_or("portrait").into(),
                    w,
                    h,
                    rgba: std::sync::Arc::new(px),
                    tex: None,
                    shared: link.map(|l| l.0),
                    rev: link.map_or(0, |l| l.1),
                });
                images.next = images.next.max(id);
            }
        }
        self.more.clear();
        self.inline = None;
        self.past.clear();
        self.drop_ink();
        self.runner = None;
        self.d = d;
        self.images = images;
        self.gid = v["gid"].as_str().unwrap_or("").into();
        self.charid = v["charid"].as_str().unwrap_or("").into();
        self.sel.clear();
        self.undo.restart(&self.d);
        self.cv.open_next = true;
        self.fix_refs();
        self.ev_cursor = cx.shared.cursor();
    }
    fn reset(&mut self, cx: &mut TabCtx) -> bool {
        self.d = Dialogue::default();
        self.undo.restart(&self.d);
        self.images = Images::default();
        self.gid.clear();
        self.sel.clear();
        self.charid.clear();
        self.cv = canvas::Cv::default();
        self.more.clear();
        self.inline = None;
        self.past.clear();
        self.drop_ink();
        self.runner = None;
        self.stage = Stage::default();
        self.rlog.clear();
        self.export = export::ExportPick::default();
        self.prompt = None;
        self.pick = None;
        self.test_result.clear();
        self.status.clear();
        self.ev_cursor = cx.shared.cursor();
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.undo.changes())
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        self.scenario(cx);
    }
    fn load_example(&mut self, cx: &mut TabCtx) {
        self.load_sample(cx);
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/story/tabs/dialogue/tests.rs"]
mod tests;
