use crate::gpu::Gpu;
use crate::modules::*;
use crate::ui::window;
use crate::ui::window::StillPanel as _;
#[allow(unused_imports)]
use eframe::egui_wgpu;
use egui::{Color32, RichText, pos2, vec2};
use std::collections::HashSet;
#[allow(unused_imports)]
use std::{any::Any, collections::HashMap, path::Path, sync::Arc, sync::Mutex};

pub(crate) mod addon;
use crate::formats::dialogue::{expr, ink_read, model};
mod canvas;
mod ink;
mod runner;
use model::*;
use runner::{Event, Runner, State, TagVal};

pub fn new(_gpu: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(DialogueTab::new())
}

use crate::theme::{DANGER as RED, SEPARATOR, TEXT, TEXT_SECONDARY as DIM};
const CHAR_COLORS: [&str; 5] = ["#e8400c", "#1f5fd6", "#2f7d32", "#8a5cd6", "#b57a00"];

pub struct Img {
    pub id: u32,
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub rgba: std::sync::Arc<Vec<u8>>,
    tex: Option<egui::TextureHandle>,
    pub shared: Option<u32>,
    pub rev: u32,
}
#[derive(Default)]
pub struct Images {
    pub list: Vec<Img>,
    pub next: u32,
}
impl Images {
    pub fn add(&mut self, name: &str, w: u32, h: u32, rgba: Vec<u8>) -> u32 {
        self.next += 1;
        let id = self.next;
        self.list.push(Img { id, name: name.into(), w, h, rgba: std::sync::Arc::new(rgba), tex: None, shared: None, rev: 0 });
        id
    }
    pub fn link(&mut self, id: u32, shared: u32, rev: u32) {
        if let Some(i) = self.list.iter_mut().find(|i| i.id == id) {
            i.shared = Some(shared);
            i.rev = rev;
        }
    }
    pub fn get(&self, id: u32) -> Option<&Img> {
        self.list.iter().find(|i| i.id == id)
    }
    pub fn tex(&mut self, ctx: &egui::Context, id: u32) -> Option<egui::TextureId> {
        let im = self.list.iter_mut().find(|i| i.id == id)?;
        if im.tex.is_none() {
            let ci = egui::ColorImage::from_rgba_unmultiplied([im.w as usize, im.h as usize], &im.rgba);
            im.tex = Some(ctx.load_texture(format!("dlg_img_{id}"), ci, egui::TextureOptions::NEAREST));
        }
        im.tex.as_ref().map(|t| t.id())
    }
    pub fn png(&self, id: u32) -> Option<Vec<u8>> {
        let i = self.get(id)?;
        crate::imgfmt::png(i.w, i.h, &i.rgba, image::ExtendedColorType::Rgba8).ok()
    }
}

use crate::util::color::rgb_hex as color_hex;
use crate::util::text::b64;
pub(crate) use crate::util::text::unb64_lossy as unb64;
const LEFT_TABS: &[crate::ui::dock::PanelTab<'static>] = &[
    crate::ui::dock::PanelTab { glyph: "text", name: "Story", colour: crate::theme::GROUP_2 },
    crate::ui::dock::PanelTab { glyph: "key", name: "Variables", colour: crate::theme::GROUP_3 },
    crate::ui::dock::PanelTab { glyph: "gear", name: "Functions", colour: crate::theme::GROUP_5 },
];
const RIGHT_TABS: &[crate::ui::dock::PanelTab<'static>] = &[
    crate::ui::dock::PanelTab { glyph: "play", name: "Play test", colour: crate::theme::GROUP_1 },
    crate::ui::dock::PanelTab { glyph: "user", name: "Character", colour: crate::theme::GROUP_4 },
];
const INK_TAB: &[crate::ui::dock::PanelTab<'static>] =
    &[crate::ui::dock::PanelTab { glyph: "text", name: "Ink text", colour: crate::theme::GROUP_2 }];

fn spec(id: &'static str, tabs: &'static [crate::ui::dock::PanelTab<'static>], active: usize) -> crate::ui::dock::PanelSpec<'static> {
    crate::ui::dock::PanelSpec { id, tabs, active, menu: false, fold: false, control_rows: 0, footer: false }
}

fn parse_hex(s: &str) -> [u8; 3] {
    canvas::hex_color(s).map(|c| [c.r(), c.g(), c.b()]).unwrap_or([232, 64, 12])
}

#[derive(Default, Clone)]
struct Stage {
    who: String,
    color: Option<Color32>,
    face: Option<u32>,
    full: String,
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
    sel: String,
    charid: String,
    cv: canvas::Cv,
    undo: Vec<String>,
    redo: Vec<String>,
    dirty: bool,
    runner: Option<Runner>,
    stage: Stage,
    rlog: Vec<String>,
    seed: u64,
    status: String,
    export: Option<String>,
    prompt: Option<Prompt>,
    reopen: Option<(PromptKind, &'static str)>,
    pick: Option<PickTex>,
    canvas_ms: f32,
    test_result: String,
    want_size: Option<egui::Vec2>,
    hide_left: bool,
    left_tab: usize,
    hide_right: bool,
    ev_cursor: u64,
    side: u8,
    last_sel: String,
    more: std::collections::BTreeSet<String>,
    inline: Option<canvas::Inline>,
    past: Vec<(Runner, Stage, usize)>,
    follow: bool,
    followed: String,
    ink_text: Option<(String, Vec<String>)>,
    look: Option<std::sync::Arc<egui::Style>>,
    ink_typed: Option<std::time::Instant>,
    ink_seen: (u64, Option<std::time::Instant>),
}

impl DialogueTab {
    fn new() -> Self {
        let d = Dialogue::default();
        let snap = serde_json::to_string(&d).unwrap_or_default();
        DialogueTab {
            d,
            images: Images::default(),
            gid: String::new(),
            sel: String::new(),
            charid: String::new(),
            cv: canvas::Cv::default(),
            undo: vec![snap],
            redo: vec![],
            dirty: false,
            runner: None,
            stage: Stage::default(),
            rlog: vec![],
            seed: 0x2545F4914F6CDD1D,
            status: String::new(),
            export: None,
            prompt: None,
            reopen: None,
            pick: None,
            canvas_ms: 0.0,
            test_result: String::new(),
            want_size: None,
            hide_left: false,
            left_tab: 0,
            hide_right: false,
            ev_cursor: 0,
            side: 0,
            last_sel: String::new(),
            more: Default::default(),
            inline: None,
            past: vec![],
            follow: true,
            followed: String::new(),
            ink_text: None,
            look: None,
            ink_typed: None,
            ink_seen: (0, None),
        }
    }
    fn mark_struct(&mut self) {
        self.cv.rev += 1;
        self.dirty = true;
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
            self.cv.fit_next = true;
        }
        if !self.d.characters.iter().any(|c| c.id == self.charid) {
            self.charid = self.d.characters.first().map(|c| c.id.clone()).unwrap_or_default();
        }
        if let Some(gi) = self.gi() {
            if !self.sel.is_empty() && self.d.graphs[gi].node(&self.sel).is_none() {
                self.sel.clear();
            }
        } else {
            self.sel.clear();
        }
        self.runner = None;
        self.stage = Stage::default();
        self.cv.rev += 1;
    }
    fn flush_undo(&mut self, ctx: &egui::Context) {
        if !self.dirty || ctx.input(|i| i.pointer.any_down()) || ctx.text_edit_focused() {
            return;
        }
        self.dirty = false;
        let s = serde_json::to_string(&self.d).unwrap_or_default();
        if self.undo.last() != Some(&s) {
            self.undo.push(s);
            self.redo.clear();
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
    }
    fn restore(&mut self, s: &str) {
        if let Ok(d) = serde_json::from_str(s) {
            self.d = d;
            self.fix_refs();
        }
    }
    fn do_undo(&mut self) {
        if self.undo.len() > 1 {
            let cur = self.undo.pop().unwrap();
            self.redo.push(cur);
            let s = self.undo.last().unwrap().clone();
            self.restore(&s);
            self.dirty = false;
        }
    }
    fn do_redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.restore(&s);
            self.undo.push(s);
            self.dirty = false;
        }
    }
    fn commit_now(&mut self) {
        self.dirty = false;
        let s = serde_json::to_string(&self.d).unwrap_or_default();
        if self.undo.last() != Some(&s) {
            self.undo.push(s);
            self.redo.clear();
        }
    }

    fn add_node_toolbar(&mut self, ty: Ty) {
        let Some(gi) = self.gi() else {
            self.status = "Create or pick a conversation first".into();
            return;
        };
        let g = &self.d.graphs[gi];
        let k = (g.nodes.len() % 5) as f32 * 18.0;
        let mut p = pos2(
            (self.cv.size.x / 2.0 - self.cv.pan.x) / self.cv.zoom - 110.0 + k,
            (self.cv.size.y / 2.0 - self.cv.pan.y) / self.cv.zoom - 60.0 + k,
        );
        let mut from = None;
        if let Some(f) = g.node(&self.sel) {
            if f.ty != Ty::Comment && ty != Ty::Comment {
                if let Some(i) = (0..f.port_count()).find(|i| f.port_target(&f.port_id(*i)).is_empty()) {
                    p = pos2(f.x + 290.0, f.y + i as f32 * 60.0);
                    from = Some((f.id.clone(), i));
                }
            }
        }
        self.add_node_at(ty, p, from);
    }
    fn auto_layout(&mut self) {
        if let Some(gi) = self.gi() {
            model::auto_layout(&mut self.d.graphs[gi], &|n| (canvas::node_w(n.ty), canvas::node_h(n)));
            self.cv.fit_next = true;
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
        self.cv.fit_next = true;
        self.runner = None;
        self.stage = Stage::default();
        self.mark_struct();
        self.commit_now();
        self.status = "Added \"Sample: The Gatekeeper\". Press Play test (top right) to try it.".into();
    }
    fn import_images(&mut self, ch_id: &str, paths: Vec<std::path::PathBuf>, cx: &mut TabCtx) -> usize {
        let mut n = 0;
        for p in paths {
            let Ok(img) = crate::imgfmt::open(&p) else {
                self.status = format!("Could not read {}", p.display());
                continue;
            };
            let rgba = img.to_rgba8();
            let (w, h) = (rgba.width(), rgba.height());
            let base = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "portrait".into());
            let Some(ci) = self.d.characters.iter().position(|c| c.id == ch_id) else { break };
            let cname = self.d.characters[ci].name.to_lowercase();
            let nm = format!("{cname}_{base}").to_lowercase();
            let sid = cx.shared.add_texture(&nm, w, h, rgba.clone().into_raw());
            let tex = self.images.add(&nm, w, h, rgba.into_raw());
            self.images.link(tex, sid, 1);
            let ch = &mut self.d.characters[ci];
            if ch.portraits.len() == 1 && ch.portraits[0].tex.is_none() {
                ch.portraits[0] = Portrait { name: base, tex: Some(tex) };
            } else {
                ch.portraits.push(Portrait { name: base, tex: Some(tex) });
            }
            n += 1;
        }
        if n > 0 {
            self.mark_struct();
            self.commit_now();
        }
        n
    }
    fn placeholder(&mut self, ch_id: &str, cx: &mut TabCtx) {
        let Some(ci) = self.d.characters.iter().position(|c| c.id == ch_id) else { return };
        let ch = &self.d.characters[ci];
        let have: HashSet<&str> = ch.portraits.iter().map(|p| p.name.as_str()).collect();
        let mood = ["neutral", "happy", "angry", "surprised"].into_iter().find(|m| !have.contains(m)).unwrap_or("neutral");
        let k = ci % 4;
        let skin = ["#d9a679", "#f0c8a0", "#b98a62", "#8a5a3a"][k];
        let hair = ["#5a3a1e", "#a8441a", "#222222", "#c9b07a"][k];
        let nm = format!("{}_{mood}", ch.name).to_lowercase();
        let px = face_pixels(&Face { bg: "#3b3f4a", skin, hair, mood, helmet: false, beard: false });
        let sid = cx.shared.add_texture(&nm, 32, 32, px.clone());
        let tex = self.images.add(&nm, 32, 32, px);
        self.images.link(tex, sid, 1);
        let ch = &mut self.d.characters[ci];
        let p = Portrait { name: mood.into(), tex: Some(tex) };
        if let Some(e) = ch.portraits.iter_mut().find(|p| p.tex.is_none()) {
            *e = p;
        } else {
            ch.portraits.push(p);
        }
        self.mark_struct();
        self.commit_now();
    }
    fn portrait_tex(&self, speaker: Option<&Character>, expr: &str) -> Option<u32> {
        let c = speaker?;
        c.portraits
            .iter()
            .find(|p| p.name == expr && p.tex.is_some())
            .or_else(|| c.portraits.iter().find(|p| p.tex.is_some()))
            .and_then(|p| p.tex)
    }

    fn start_test(&mut self, from_sel: bool) {
        let Some(gi) = self.gi() else {
            self.status = "Pick a conversation first".into();
            return;
        };
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.past.clear();
        self.followed.clear();
        self.stage = Stage::default();
        self.rlog.clear();
        let mut r = Runner::new(&self.d, self.seed >> 1);
        let g = &self.d.graphs[gi];
        let n = if from_sel { g.node(&self.sel).filter(|n| n.ty != Ty::Comment) } else { None };
        self.rlog.push(format!("> {}{}", g.name, n.map(|n| format!(" @ {}", n.ty.label())).unwrap_or_default()));
        r.start(&self.d, &self.gid.clone(), n.map(|n| n.id.as_str()).unwrap_or(""));
        self.runner = Some(r);
        self.pump();
    }
    fn pump(&mut self) {
        let Some(r) = &mut self.runner else { return };
        for l in r.log.drain(..) {
            self.rlog.push(l);
        }
        let events: Vec<Event> = r.events.drain(..).collect();
        for e in events {
            match e {
                Event::Started | Event::Vars => {}
                Event::Line { speaker, expression, text, tags } => {
                    self.stage.who = speaker.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| "(narrator)".into());
                    self.stage.color = speaker.as_ref().and_then(|c| canvas::hex_color(&c.color));
                    self.stage.face = self.portrait_tex(speaker.as_ref(), &expression);
                    self.stage.full = text;
                    self.stage.shown = 0.0;
                    self.stage.choices.clear();
                    self.stage.wait = None;
                    self.stage.active = true;
                    let extra: Vec<String> = tags
                        .iter()
                        .filter(|(k, _)| k != "side")
                        .map(|(k, v)| match v {
                            TagVal::Flag => k.clone(),
                            TagVal::Val(s) => format!("{k}={s}"),
                        })
                        .collect();
                    if !extra.is_empty() {
                        self.rlog.push(format!("tags: {}", extra.join(", ")));
                    }
                }
                Event::Choices(c) => {
                    self.stage.choices = c;
                    self.stage.wait = None;
                }
                Event::Call(f, _) => {
                    if !self.d.functions.iter().any(|x| x.name == f) {
                        self.rlog.push(format!("! {f} is not declared in Custom functions"));
                    }
                }
                Event::Wait(s) => {
                    self.stage.full = format!("[i]... {}s ...[/i]", num_text(s));
                    self.stage.shown = 1e9;
                    self.stage.wait = Some((s as f32).min(1.5));
                }
                Event::Finished => {
                    self.stage.choices.clear();
                    self.stage.wait = None;
                }
            }
        }
        if self.rlog.len() > 60 {
            let k = self.rlog.len() - 60;
            self.rlog.drain(..k);
        }
    }
    fn finish_typing(&mut self) -> bool {
        let v = runner::visible_len(&self.stage.full) as f32;
        if self.stage.shown < v {
            self.stage.shown = 1e9;
            true
        } else {
            false
        }
    }
    fn remember_step(&mut self) {
        if let Some(r) = &self.runner {
            self.past.push((r.clone(), self.stage.clone(), self.rlog.len()));
            if self.past.len() > 300 {
                self.past.remove(0);
            }
        }
    }
    fn step_back(&mut self) {
        if let Some((r, mut stage, log)) = self.past.pop() {
            stage.shown = 1e9;
            self.runner = Some(r);
            self.stage = stage;
            self.rlog.truncate(log);
        }
    }
    fn advance(&mut self) {
        if self.finish_typing() {
            return;
        }
        self.remember_step();
        if let Some(mut r) = self.runner.take() {
            r.advance(&self.d);
            self.runner = Some(r);
            self.pump();
        }
    }
    fn choose(&mut self, i: usize) {
        self.remember_step();
        if let Some(mut r) = self.runner.take() {
            r.choose(&self.d, i);
            self.runner = Some(r);
            self.pump();
        }
    }
    fn tick_stage(&mut self, dt: f32, ctx: &egui::Context) {
        let v = runner::visible_len(&self.stage.full) as f32;
        if self.stage.shown < v {
            self.stage.shown += dt * 55.0;
            ctx.request_repaint();
        } else if self.stage.choices.is_empty()
            && self.runner.as_ref().is_some_and(|r| r.choice_follows(&self.d))
            && let Some(mut r) = self.runner.take()
        {
            r.advance(&self.d);
            self.runner = Some(r);
            self.pump();
        }
        if let Some(w) = &mut self.stage.wait {
            *w -= dt;
            ctx.request_repaint();
            if *w <= 0.0 {
                self.stage.wait = None;
                if let Some(mut r) = self.runner.take() {
                    r.advance(&self.d);
                    self.runner = Some(r);
                    self.pump();
                }
            }
        }
    }

    fn files(&self, name: &str) -> Vec<(String, Vec<u8>)> {
        addon::build_files(&self.d, name, &|t| self.images.png(t))
    }
    fn json_doc(&self) -> serde_json::Value {
        let used: HashSet<u32> = self.d.characters.iter().flat_map(|c| c.portraits.iter()).filter_map(|p| p.tex).collect();
        let imgs: Vec<_> = self
            .images
            .list
            .iter()
            .filter(|i| used.contains(&i.id))
            .filter_map(|i| Some(serde_json::json!({"id": i.id, "name": i.name, "png": b64(&self.images.png(i.id)?)})))
            .collect();
        serde_json::json!({"kiln": model::GRAPHS_KIND, "format": 1, "dialogue": self.d, "images": imgs})
    }
    fn import_json(&mut self, bytes: &[u8]) -> anyhow::Result<String> {
        let v: serde_json::Value = serde_json::from_slice(bytes)?;
        if v["kiln"] != model::GRAPHS_KIND {
            return Err(anyhow::anyhow!("not a KILN dialogue graphs file"));
        }
        let mut d: Dialogue = serde_json::from_value(v["dialogue"].clone())?;
        let mut map = std::collections::HashMap::new();
        for im in v["images"].as_array().cloned().unwrap_or_default() {
            let Some((w, h, px)) = crate::imgfmt::decode_rgba(&unb64(im["png"].as_str().unwrap_or(""))) else { continue };
            map.insert(im["id"].as_u64().unwrap_or(0) as u32, self.images.add(im["name"].as_str().unwrap_or("portrait"), w, h, px));
        }
        for c in &mut d.characters {
            for p in &mut c.portraits {
                p.tex = p.tex.and_then(|t| map.get(&t).copied());
            }
        }
        let (ng, nc) = (d.graphs.len(), d.characters.len());
        for c in d.characters {
            if let Some(e) = self.d.characters.iter_mut().find(|x| x.id == c.id) {
                *e = c;
            } else {
                self.d.characters.push(c);
            }
        }
        let mut first = true;
        for g in d.graphs {
            if first {
                self.gid = g.id.clone();
                first = false;
            }
            if let Some(e) = self.d.graphs.iter_mut().find(|x| x.id == g.id) {
                *e = g;
            } else {
                self.d.graphs.push(g);
            }
        }
        for v in d.variables {
            if !self.d.variables.iter().any(|x| x.name == v.name) {
                self.d.variables.push(v);
            }
        }
        for f in d.functions {
            if !self.d.functions.iter().any(|x| x.name == f.name) {
                self.d.functions.push(f);
            }
        }
        self.sel.clear();
        self.cv.fit_next = true;
        self.fix_refs();
        self.mark_struct();
        self.commit_now();
        Ok(crate::pl(format!("Imported {ng} conversation(s), {nc} character(s)")))
    }

    fn edit_in_paint(&mut self, img_id: u32, cx: &mut TabCtx) {
        let Some(im) = self.images.list.iter_mut().find(|i| i.id == img_id) else { return };
        let sid = match im.shared.filter(|s| cx.shared.texture(*s).is_some()) {
            Some(s) => s,
            None => {
                let s = cx.shared.add_texture(&im.name, im.w, im.h, (*im.rgba).clone());
                im.shared = Some(s);
                im.rev = 1;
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
                            self.cv.rev += 1;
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
    fn import_kdlg(&mut self, p: &Path, cx: &mut TabCtx) -> anyhow::Result<String> {
        let bytes = std::fs::read(p)?;
        let v: serde_json::Value = serde_json::from_slice(&bytes)?;
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "dialogue".into());
        self.import_kdlg_value(&v, p.parent().unwrap_or(Path::new("")), &stem, &mut *cx.shared)
    }
    fn import_kdlg_value(&mut self, v: &serde_json::Value, dir: &Path, stem: &str, shared: &mut Shared) -> anyhow::Result<String> {
        if v["kiln"] != model::KIND {
            return Err(anyhow::anyhow!("not a .kdlg dialogue file"));
        }
        let mut cmap: HashMap<String, String> = HashMap::new();
        let mut gmap: HashMap<String, String> = HashMap::new();
        let mut first_gid = None;
        for c in v["characters"].as_array().cloned().unwrap_or_default() {
            let old = c["id"].as_str().unwrap_or("").to_string();
            let name = c["name"].as_str().unwrap_or("Character").to_string();
            let id = if old.is_empty() { model::uid("c") } else { old.clone() };
            cmap.insert(old, id.clone());
            let mut ch =
                Character { id, name: name.clone(), color: c["color"].as_str().unwrap_or("#e8400c").to_string(), portraits: vec![] };
            if let Some(o) = c["portraits"].as_object() {
                for (pname, path) in o {
                    let file = dir.join(path.as_str().unwrap_or(""));
                    let known: Option<u32> = self
                        .d
                        .characters
                        .iter()
                        .find(|x| x.id == ch.id)
                        .and_then(|x| x.portraits.iter().find(|q| q.name == *pname))
                        .and_then(|q| q.tex)
                        .filter(|t| self.images.list.iter().any(|i| i.id == *t));
                    if known.is_some() {
                        ch.portraits.push(Portrait { name: pname.clone(), tex: known });
                        continue;
                    }
                    let tex = crate::imgfmt::open(&file).ok().map(|im| {
                        let r = im.to_rgba8();
                        let (w, h) = (r.width(), r.height());
                        let nm = format!("{}_{}", name, pname).to_lowercase();
                        let sid = shared.add_texture(&nm, w, h, r.clone().into_raw());
                        let iid = self.images.add(&nm, w, h, r.into_raw());
                        self.images.link(iid, sid, 1);
                        iid
                    });
                    ch.portraits.push(Portrait { name: pname.clone(), tex });
                }
            }
            if ch.portraits.is_empty() {
                ch.portraits.push(Portrait::default());
            }
            if let Some(e) = self.d.characters.iter_mut().find(|x| x.id == ch.id) {
                *e = ch;
            } else {
                self.d.characters.push(ch);
            }
        }
        for var in v["variables"].as_array().cloned().unwrap_or_default() {
            if let Ok(x) = serde_json::from_value::<Var>(var) {
                if !self.d.variables.iter().any(|y| y.name == x.name) {
                    self.d.variables.push(x);
                }
            }
        }
        for f in v["functions"].as_array().cloned().unwrap_or_default() {
            if let Ok(x) = serde_json::from_value::<Func>(f) {
                if !self.d.functions.iter().any(|y| y.name == x.name) {
                    self.d.functions.push(x);
                }
            }
        }
        let gv = v["graphs"].as_array().cloned().unwrap_or_default();
        for g in &gv {
            let old = g["id"].as_str().unwrap_or("").to_string();
            let id = if old.is_empty() { model::uid("g") } else { old.clone() };
            gmap.insert(old, id);
        }
        let mut n_nodes = 0;
        for g in gv {
            let old = g["id"].as_str().unwrap_or("").to_string();
            let mut gr = Graph {
                id: gmap[&old].clone(),
                name: g["name"].as_str().unwrap_or("Imported").to_string(),
                start: g["start"].as_str().unwrap_or("").to_string(),
                nodes: vec![],
                groups: serde_json::from_value(g["groups"].clone()).unwrap_or_default(),
            };
            if let Some(o) = g["nodes"].as_object() {
                for (nid, nv) in o {
                    let mut n: Node = serde_json::from_value(nv.clone()).map_err(|e| anyhow::anyhow!("node {nid}: {e}"))?;
                    if n.id.is_empty() {
                        n.id = nid.clone();
                    }
                    if let Some(c) = cmap.get(&n.speaker) {
                        n.speaker = c.clone();
                    }
                    if n.ty == Ty::Jump {
                        if let Some(g2) = gmap.get(&n.graph) {
                            n.graph = g2.clone();
                        }
                    }
                    gr.nodes.push(n);
                }
            }
            if gr.node(&gr.start).is_none() {
                if let Some(s) = gr.nodes.iter().find(|n| n.ty == Ty::Start) {
                    gr.start = s.id.clone();
                } else {
                    let s = Node::new(Ty::Start, 0.0, 0.0);
                    gr.start = s.id.clone();
                    gr.nodes.insert(0, s);
                }
            }
            model::auto_layout(&mut gr, &|n| (canvas::node_w(n.ty), canvas::node_h(n)));
            n_nodes += gr.nodes.len();
            first_gid.get_or_insert(gr.id.clone());
            if let Some(e) = self.d.graphs.iter_mut().find(|x| x.id == gr.id) {
                *e = gr;
            } else {
                self.d.graphs.push(gr);
            }
        }
        if let Some(g) = first_gid {
            self.gid = g;
        }
        self.sel.clear();
        self.cv.fit_next = true;
        self.fix_refs();
        self.mark_struct();
        self.commit_now();
        Ok(crate::pl(format!("Imported {stem}.kdlg: {} conversation(s), {} node(s), {} character(s)", gmap.len(), n_nodes, cmap.len())))
    }

    fn top_bar(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let (mut add, mut act, mut act_l): (Option<Ty>, Option<&str>, Option<&str>) = (None, None, None);
        let playing = self.side == 2;
        let ink_open = self.ink_text.is_some();
        crate::theme::top_bar(
            ui,
            "dialogue",
            |ui| {
                let r = crate::theme::icon_text_button(
                    ui,
                    "plus",
                    "Add node",
                    false,
                    "Add a node in the middle of the view (or right-click the canvas)",
                );
                crate::ui::menu::of(&r).show(|ui| {
                    ui.set_min_width(250.0);
                    for t in ADD_ORDER {
                        if canvas::type_row(ui, t) {
                            add = Some(t);
                            ui.close();
                        }
                    }
                });
                ui.add_space(6.0);
                ui.add_space(6.0);
                if crate::theme::quiet_button(ui, "Tidy", "Lay the nodes out neatly, left to right").clicked() {
                    act_l = Some("tidy");
                }
                if crate::theme::tool_button(ui, "fit", false, "Fit", "", "Show the whole conversation").clicked() {
                    act_l = Some("fit");
                }
            },
            |ui| {
                let r = crate::theme::primary_button(ui, "export", "Export", "Your story with the Godot addon, or a JSON file");
                crate::theme::export_window(&r, |ui| {
                    if crate::theme::btn_any(ui, "Game files (story + addon)…")
                        .on_hover_text("Writes everything your game needs into the project folder, or a .zip")
                        .clicked()
                    {
                        act = Some("export");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "JSON file (all conversations)…")
                        .on_hover_text("Kiln's own format, for other tools or a backup")
                        .clicked()
                    {
                        act = Some("json");
                        ui.close();
                    }
                    if crate::theme::btn_any(ui, "Ink script (.ink)…")
                        .on_hover_text("inkle's ink: one knot per conversation, for Inky, Unity/Godot ink runtimes")
                        .clicked()
                    {
                        act = Some("ink");
                        ui.close();
                    }
                });
                if ui
                    .add(crate::theme::kit::Button::new("Ink text").selected(ink_open))
                    .on_hover_text("Write the whole story as ink, and bring it back into the graph")
                    .clicked()
                {
                    act = Some("inktext");
                }
                if ui
                    .add(crate::theme::kit::Button::new("Characters").selected(self.side == 1))
                    .on_hover_text("Names, colours and portraits")
                    .clicked()
                {
                    act = Some("people");
                }
                if crate::theme::icon_text_button(
                    ui,
                    "play",
                    "Play test",
                    playing,
                    "Play the conversation from its start, as the player sees it",
                )
                .clicked()
                {
                    act = Some("play");
                }
                crate::ui::menu::more(ui, "More", |ui| {
                    if crate::ui::menu::item(ui, "import", "Import JSON…")
                        .on_hover_text("Adds the conversations of a Kiln dialogue JSON file")
                        .clicked()
                    {
                        act = Some("import");
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "plus", "Add the sample story").clicked() {
                        act = Some("sample");
                        ui.close();
                    }
                    ui.separator();
                    let (mut l, mut r) = (!self.hide_left, !self.hide_right);
                    if crate::ui::menu::check(ui, &mut l, "Show the story panel (left)").changed() {
                        self.hide_left = !l;
                    }
                    if crate::ui::menu::check(ui, &mut r, "Show the side panel (right)").changed() {
                        self.hide_right = !r;
                    }
                    let mut look = crate::wallpaper::config();
                    if crate::ui::menu::check(ui, &mut look.ligatures, "Ligatures")
                        .on_hover_text(
                            "Join pairs such as -> and != into one symbol, everywhere in Kiln. Turn off to see every character you typed",
                        )
                        .changed()
                    {
                        crate::wallpaper::set_config(look);
                        crate::wallpaper::apply_look(ui.ctx());
                    }
                });
            },
        );
        if let Some(t) = add {
            self.add_node_toolbar(t);
        }
        let act = act.or(act_l);
        match act {
            Some("undo") => self.do_undo(),
            Some("redo") => self.do_redo(),
            Some("tidy") => self.auto_layout(),
            Some("fit") => {
                if let Some(gi) = self.gi() {
                    self.fit(gi, self.cv.size, canvas::FIT_ALL_ZOOM);
                }
            }
            Some("export") => self.export = Some(addon::slug("story")),
            Some("json") => {
                let b = serde_json::to_vec_pretty(&self.json_doc()).unwrap_or_default();
                crate::ui::files::save_bytes(
                    || crate::ui::files::Dialog::new().add_filter("KILN dialogue graphs", &["json"]).set_file_name("dialogue.json"),
                    b,
                );
            }
            Some("ink") => {
                let b = ink::to_ink(&self.d, "story", "").into_bytes();
                crate::ui::files::save_bytes(
                    || crate::ui::files::Dialog::new().add_filter("ink script", &["ink"]).set_file_name("story.ink"),
                    b,
                );
            }
            Some("import") => {
                crate::ui::files::pick("dlg_json", || crate::ui::files::Dialog::new().add_filter("KILN dialogue graphs", &["json"]))
            }
            Some("sample") => self.load_sample(cx),
            Some("inktext") => {
                if self.ink_text.take().is_none() {
                    self.ink_text = Some((ink::to_ink(&self.d, "story", &self.gid), vec![]));
                }
            }
            Some("people") => {
                if self.side == 1 {
                    self.side = 0;
                } else {
                    self.side = 1;
                    self.hide_right = false;
                }
            }
            Some("play") => {
                if self.side == 2 {
                    self.side = 0;
                } else {
                    self.side = 2;
                    self.hide_right = false;
                    if !self.stage.active {
                        self.start_test(false);
                    }
                }
            }
            _ => {}
        }
    }

    fn left_ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        egui::ScrollArea::vertical().id_salt("dlg_left_scroll").show(ui, |ui| {
            let tab = self.left_tab;
            let head = |ui: &mut egui::Ui, t: &str, tip: &str| -> bool { let mut add = false; ui.horizontal(|ui| { crate::theme::section(ui, t); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { add = ui.add(crate::theme::kit::Button::new(RichText::new("+").size(crate::theme::text::ICON)).frame_when_inactive(false)).on_hover_text(tip).clicked(); }); }); add };
            if tab == 0 && head(ui, "Conversations", "New conversation") { self.prompt = Some(Prompt { kind: PromptKind::NewGraph, title: "New conversation", text: format!("Conversation {}", self.d.graphs.len() + 1) }); }
            let (mut pick, mut rename, mut delete) = (None, None, None);
            for g in self.d.graphs.iter().filter(|_| tab == 0) { let r = ui.add(crate::theme::kit::Button::selectable(g.id == self.gid, &g.name).right_text("").min_size(vec2(ui.available_width(), 24.0))).on_hover_text("Right-click to rename or delete");
                if r.clicked() { pick = Some(g.id.clone()); } if r.double_clicked() { rename = Some(g.id.clone()); }
                crate::ui::menu::right_click(&r, |ui| { if crate::ui::menu::item(ui, "pen", "Rename…").clicked() { rename = Some(g.id.clone()); ui.close(); } if crate::ui::menu::item(ui, "delete", "Delete conversation").clicked() { delete = Some(g.id.clone()); ui.close(); } }); }
            if tab == 0 && self.d.graphs.is_empty() { crate::forge_ui::empty(ui, "dialogue", "No conversations yet", ""); if crate::theme::quiet_button(ui, "Add the sample story", "A small finished story to look at").clicked() { self.load_sample(cx); } }
            if let Some(id) = pick.or(rename.clone()).or(delete.clone()) { if id != self.gid { self.gid = id; self.sel.clear(); self.cv.fit_next = true; self.runner = None; self.stage = Stage::default(); } }
            if rename.is_some() { if let Some(gi) = self.gi() { self.prompt = Some(Prompt { kind: PromptKind::RenameGraph, title: "Rename conversation", text: self.d.graphs[gi].name.clone() }); } }
            if delete.is_some() { if let Some(gi) = self.gi() { self.d.graphs.remove(gi); self.fix_refs(); self.mark_struct(); self.commit_now(); } }
            ui.add_space(6.0);
            if tab == 0 && head(ui, "Characters", "New character") { self.prompt = Some(Prompt { kind: PromptKind::NewChar, title: "New character", text: format!("Character {}", self.d.characters.len() + 1) }); }
            let mut pick = None;
            for c in self.d.characters.iter().filter(|_| tab == 0) { let on = c.id == self.charid && self.side == 1; let n = c.portraits.iter().filter(|p| p.tex.is_some()).count(); let r = ui.add(crate::theme::kit::Button::selectable(on, RichText::new(format!("    {}", c.name))).shortcut_text(if n > 0 { n.to_string() } else { String::new() }).min_size(vec2(ui.available_width(), 24.0))).on_hover_text("Name, colour, expressions and portraits (in the inspector)");
                ui.painter().circle_filled(pos2(r.rect.min.x + 12.0, r.rect.center().y), 5.0, canvas::hex_color(&c.color).unwrap_or(TEXT));
                if r.clicked() { pick = Some(c.id.clone()); } }
            if tab == 0 && self.d.characters.is_empty() { crate::forge_ui::empty(ui, "select", "No characters yet", ""); }
            if let Some(p) = pick { self.charid = p; self.side = 1; self.hide_right = false; }
            if tab == 1 { egui::Frame::NONE.show(ui, |ui| {
                let mut del = None; let mut ch = false;
                for (i, v) in self.d.variables.iter_mut().enumerate() { crate::theme::kit::group(ui, |ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut v.name).desired_width((ui.available_width() - 42.0).max(40.0)).hint_text("name")); if r.changed() { v.name = v.name.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect(); ch = true; }
                        if crate::theme::icon_btn(ui, "close", "Remove this variable").clicked() { del = Some(i); }
                    });
                    ui.horizontal(|ui| {
                        crate::theme::kit::ComboBox::from_id_salt(("vty", i)).width(70.0).selected_text(&v.ty).show_ui(ui, |ui| { for t in ["int", "float", "bool", "string"] { if crate::theme::kit::selectable_value(ui, &mut v.ty, t.to_string(), t).changed() { ch = true; } } });
                        ui.label(RichText::new("start").size(crate::theme::text::BODY).color(DIM));
                        ch |= ui.add(crate::theme::kit::TextEdit::singleline(&mut v.default).desired_width((ui.available_width() - 6.0).max(36.0)).hint_text("default")).changed();
                    });
                }); }
                if let Some(i) = del { self.d.variables.remove(i); ch = true; }
                if crate::theme::quiet_button(ui, "+ Variable", "Add a variable").clicked() { let n = self.d.variables.len() + 1; self.d.variables.push(Var { name: format!("var{n}"), ..Default::default() }); ch = true; }
                if !self.d.variables.is_empty() { ui.add(egui::Label::new(RichText::new("In text: {name}. In conditions: gold >= 5").size(crate::theme::text::SMALL).color(DIM)).wrap()); }
                if ch { self.dirty = true; }
            }); }
            if tab == 2 { egui::Frame::NONE.show(ui, |ui| {
                let mut del = None; let mut ch = false;
                for (i, f) in self.d.functions.iter_mut().enumerate() { crate::theme::kit::group(ui, |ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut f.name).desired_width((ui.available_width() - 42.0).max(40.0)).hint_text("function_name")); if r.changed() { f.name = f.name.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect(); ch = true; }
                        if crate::theme::icon_btn(ui, "close", "Remove this function").clicked() { del = Some(i); }
                    });
                    let mut a = f.args.join(", "); if ui.add(crate::theme::kit::TextEdit::singleline(&mut a).desired_width(f32::INFINITY).hint_text("arguments, separated by commas")).changed() { f.args = a.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(); ch = true; }
                }); }
                if let Some(i) = del { self.d.functions.remove(i); ch = true; }
                if crate::theme::quiet_button(ui, "+ Function", "Add a custom function").clicked() { self.d.functions.push(Func { name: "my_function".into(), args: vec!["arg".into()], description: String::new() }); ch = true; }
                crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Call nodes run these in your game: dlg.register_function(\"name\", callable) in Godot. The signal function_called fires too.");
                if ch { self.dirty = true; }
            }); }
        });
    }

    fn character_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, ci: usize, cx: &mut TabCtx) {
        ui.separator();
        let mut ch = false;
        let mut remove_char = false;
        let mut remove_portrait = None;
        let mut edit_portrait: Option<u32> = None;
        let cid = self.d.characters[ci].id.clone();
        {
            let c = &mut self.d.characters[ci];
            let n_portraits = c.portraits.len();
            ui.horizontal_wrapped(|ui| {
                ui.label("name");
                ch |= ui.add(crate::theme::kit::TextEdit::singleline(&mut c.name).desired_width(f32::INFINITY)).changed();
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("color");
                let mut rgb = parse_hex(&c.color);
                if crate::theme::kit::color_edit_button_srgb(ui, &mut rgb).changed() {
                    c.color = color_hex(rgb);
                    ch = true;
                }
            });
            ui.label(RichText::new("expressions & portraits").small().color(DIM));
            let cols = ((ui.available_width() / 82.0) as usize).max(1);
            egui::Grid::new("dlg_portraits").num_columns(cols).spacing([6.0, 6.0]).show(ui, |ui| {
                for (i, p) in c.portraits.iter_mut().enumerate() {
                    ui.vertical(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, 0.0, crate::theme::BAR);
                        if let Some(t) = p.tex.and_then(|t| self.images.tex(ctx, t)) {
                            ui.painter().image(t, r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                        }
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut p.name).desired_width(72.0)).changed().then(|| ch = true);
                        ui.vertical(|ui| {
                            if ui
                                .add_enabled(n_portraits > 1, crate::theme::kit::Button::new("remove").small())
                                .on_disabled_hover_text("The last one has to stay")
                                .on_hover_text(if n_portraits > 1 {
                                    "Remove this portrait"
                                } else {
                                    "A character keeps at least one portrait slot"
                                })
                                .clicked()
                            {
                                remove_portrait = Some(i);
                            }
                            if ui
                                .add_enabled(p.tex.is_some(), crate::theme::kit::Button::new("Paint").small())
                                .on_disabled_hover_text("This portrait has no picture yet")
                                .on_hover_text("Edit this portrait in the Paint tab")
                                .clicked()
                            {
                                edit_portrait = p.tex;
                            }
                        });
                    });
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        }
        if let Some(t) = edit_portrait {
            self.edit_in_paint(t, cx);
        }
        if let Some(i) = remove_portrait {
            let ps = &mut self.d.characters[ci].portraits;
            if ps.len() > 1 {
                ps.remove(i);
                ch = true;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "+ From texture…").clicked() {
                self.pick = Some(PickTex { name: "happy".into(), sel: None });
            }
            if crate::theme::btn(ui, "Import image…").clicked() {
                crate::ui::files::pick_many("dlg_portraits", || crate::ui::files::Dialog::new().add_filter("images", &crate::imgfmt::EXTS));
            }
            if let Some(ps) = crate::ui::files::take_many("dlg_portraits") {
                let n = self.import_images(&cid, ps, cx);
                self.status = crate::pl(format!("Imported {n} portrait(s)"));
            }
            if crate::theme::btn(ui, "Placeholder").clicked() {
                self.placeholder(&cid, cx);
            }
            if crate::theme::btn_any(ui, RichText::new("Delete char").color(RED)).clicked() {
                remove_char = true;
            }
        });
        if remove_char {
            self.d.characters.remove(ci);
            for g in &mut self.d.graphs {
                for n in &mut g.nodes {
                    if n.speaker == cid {
                        n.speaker.clear();
                    }
                }
            }
            self.fix_refs();
            self.mark_struct();
            self.commit_now();
        } else if ch {
            self.dirty = true;
        }
        if self.pick.is_some() {
            let mut open = true;
            let mut add = false;
            let mut close = false;
            window::Window::new("Add expression")
                .open(&mut open)
                .collapsible(false)
                .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    let p = self.pick.as_mut().unwrap();
                    ui.horizontal_wrapped(|ui| {
                        ui.label("name");
                        let name_box = crate::theme::kit::text_edit_singleline(ui, &mut p.name);
                        crate::theme::autofocus(&name_box);
                        if p.sel.is_some() && crate::theme::submitted(ui, &name_box) {
                            add = true;
                        }
                    });
                    egui::ScrollArea::vertical().max_height(220.0).min_scrolled_height(220.0).show(ui, |ui| {
                        for (i, t) in cx.shared.textures.iter().enumerate() {
                            if crate::theme::kit::selectable_label(ui, p.sel == Some(i), format!("{} ({}px)", t.name, t.w)).clicked() {
                                p.sel = Some(i);
                            }
                        }
                        if cx.shared.textures.is_empty() {
                            ui.label(RichText::new("No shared textures yet - draw some in Paint, or use Import image.").color(DIM));
                        }
                    });
                    ui.label(RichText::new("32-128 px square pixel art works well.").small().color(DIM));
                    ui.horizontal_wrapped(|ui| {
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            close = true;
                        }
                        if ui
                            .add_enabled(p.sel.is_some(), crate::theme::kit::Button::new("Add"))
                            .on_disabled_hover_text("Select something first")
                            .clicked()
                        {
                            add = true;
                        }
                    });
                });
            if add {
                let p = self.pick.take().unwrap();
                if let Some(t) = p.sel.and_then(|i| cx.shared.textures.get(i)) {
                    let id = self.images.add(&t.name, t.w, t.h, (*t.rgba).clone());
                    let nm = if p.name.trim().is_empty() { "expr".to_string() } else { p.name.trim().to_string() };
                    if let Some(ch) = self.d.characters.iter_mut().find(|c| c.id == cid) {
                        if let Some(e) = ch.portraits.iter_mut().find(|q| q.tex.is_none() && q.name == nm) {
                            e.tex = Some(id);
                        } else {
                            ch.portraits.push(Portrait { name: nm, tex: Some(id) });
                        }
                    }
                    self.mark_struct();
                    self.commit_now();
                }
            } else if close || !open {
                self.pick = None;
            }
        }
    }

    fn expr_field(ui: &mut egui::Ui, text: &mut String, vars: &expr::Vars, hint: &str) -> bool {
        let msg = expr::check_typed(text, vars);
        let bad = !text.trim().is_empty() && !msg.is_empty();
        let r = ui.add(
            crate::theme::kit::TextEdit::singleline(text)
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .hint_text(hint)
                .text_color(if bad { RED } else { ui.visuals().text_color() }),
        );
        if bad {
            ui.label(RichText::new(format!("x {msg}")).small().color(RED));
        }
        r.changed()
    }

    fn inspector(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(gi) = self.gi() else { return };
        let picked = self.picked_ids();
        if picked.len() > 1 {
            ui.label(RichText::new(format!("{} nodes picked", picked.len())).strong());
            if crate::theme::btn(ui, "Group them (Ctrl+G)").on_hover_text("A named frame you can drag as one").clicked() {
                self.group_picked();
            }
            if crate::theme::btn(ui, "Duplicate (Ctrl+D)").clicked() {
                self.duplicate_picked();
            }
            if crate::theme::btn_any(ui, RichText::new("Delete them (Del)").color(RED)).clicked() {
                self.delete_picked();
            }
            return;
        }
        let Some(ni) = self.d.graphs[gi].nodes.iter().position(|n| n.id == self.sel) else {
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Click a node to edit it. Nodes: Line (speech), Choice (player options), If (branch), Set var, Call (custom function), Jump, Random, Wait, End, Note.",
            );
            return;
        };
        let names = self.d.var_names();
        let tv = expr::Vars(self.d.variables.iter().map(|v| (v.name.clone(), v.default_value())).collect());
        let chars: Vec<(String, String)> = self.d.characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
        let graphs: Vec<(String, String)> = self.d.graphs.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
        let funcs = self.d.functions.clone();
        let speaker_ch = {
            let n = &self.d.graphs[gi].nodes[ni];
            self.d.character(&n.speaker).cloned()
        };
        let jump_nodes: Vec<(String, String)> = {
            let n = &self.d.graphs[gi].nodes[ni];
            self.d
                .graphs
                .iter()
                .find(|g| g.id == n.graph)
                .map(|g| {
                    g.nodes
                        .iter()
                        .filter(|x| x.ty == Ty::Line || x.ty == Ty::Choice)
                        .map(|x| {
                            (
                                x.id.clone(),
                                format!(
                                    "{}: {}",
                                    x.ty.label(),
                                    x.text
                                        .chars()
                                        .chain(x.options.first().map(|o| o.text.as_str()).unwrap_or("").chars())
                                        .take(24)
                                        .collect::<String>()
                                ),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let face_tex = {
            let n = &self.d.graphs[gi].nodes[ni];
            self.portrait_tex(speaker_ch.as_ref(), &n.expression)
        };
        let face = face_tex.and_then(|t| self.images.tex(ctx, t));
        let mut delete = false;
        let mut ch = false;
        let mut structural = false;
        let n = &mut self.d.graphs[gi].nodes[ni];
        let ty = n.ty;
        ui.horizontal_wrapped(|ui| {
            crate::theme::kit::chip(ui, ty.label(), canvas::ty_colour(ty));
            ui.label(RichText::new(ty.desc()).size(crate::theme::text::BODY).color(DIM));
        });
        match ty {
            Ty::Line => {
                ui.horizontal_wrapped(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(84.0, 84.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 0.0, crate::theme::BAR);
                    if let Some(t) = face {
                        ui.painter().image(t, r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    }
                    ui.vertical(|ui| {
                        let cur = chars.iter().find(|c| c.0 == n.speaker).map(|c| c.1.clone()).unwrap_or_else(|| "(narrator)".into());
                        ui.horizontal_wrapped(|ui| {
                            ui.label("speaker");
                            crate::theme::kit::ComboBox::from_id_salt("insp_spk").selected_text(cur).show_ui(ui, |ui| {
                                if crate::theme::kit::selectable_value(ui, &mut n.speaker, String::new(), "(narrator)").changed() {
                                    ch = true;
                                }
                                for (id, nm) in &chars {
                                    if crate::theme::kit::selectable_value(ui, &mut n.speaker, id.clone(), nm).changed() {
                                        ch = true;
                                    }
                                }
                            });
                        });
                        let exprs: Vec<String> = speaker_ch
                            .as_ref()
                            .map(|c| c.portraits.iter().map(|p| p.name.clone()).collect())
                            .unwrap_or_else(|| vec!["neutral".into()]);
                        let missing = !exprs.contains(&n.expression);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("face");
                            if missing {
                                ui.label(RichText::new("!").color(RED)).on_hover_text(
                                    "This speaker has no portrait with this name; the first portrait is used. Pick a face to fix it.",
                                );
                            }
                            crate::theme::kit::ComboBox::from_id_salt("insp_face").selected_text(&n.expression).show_ui(ui, |ui| {
                                for e in &exprs {
                                    if crate::theme::kit::selectable_value(ui, &mut n.expression, e.clone(), e).changed() {
                                        ch = true;
                                    }
                                }
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("side");
                            crate::theme::kit::ComboBox::from_id_salt("insp_side").selected_text(&n.side).show_ui(ui, |ui| {
                                for s in ["left", "right"] {
                                    if crate::theme::kit::selectable_value(ui, &mut n.side, s.to_string(), s).changed() {
                                        ch = true;
                                    }
                                }
                            });
                        });
                    });
                });
                ch |= ui
                    .add(
                        crate::theme::kit::TextEdit::multiline(&mut n.text)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY)
                            .hint_text("What they say...  {gold}  [b]bold[/b]  [shake]  [mood=sad]"),
                    )
                    .on_hover_text("{variable} puts a value in the text. [b] [i] [color=red] [shake] [wave] style it")
                    .changed();
                ui.horizontal_wrapped(|ui| {
                    ui.label("tags");
                    ch |= ui
                        .add(crate::theme::kit::TextEdit::singleline(&mut n.tags).desired_width(f32::INFINITY).hint_text("key=value, flag"))
                        .changed();
                });
            }
            Ty::Choice => {
                let mut del = None;
                for (i, o) in n.options.iter_mut().enumerate() {
                    crate::theme::kit::group(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("#{}", i + 1));
                            ch |= ui
                                .add(crate::theme::kit::TextEdit::singleline(&mut o.text).desired_width(ui.available_width() - 34.0))
                                .changed();
                            if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                del = Some(i);
                            }
                        });
                        ch |= Self::expr_field(ui, &mut o.cond, &tv, "show only if... (optional)");
                        ch |= crate::theme::kit::checkbox(ui, &mut o.once, "Hide once picked")
                            .on_hover_text("Like ink's * choice: gone for the rest of the play-through. Unticked is ink's + choice")
                            .changed();
                    });
                }
                if let Some(i) = del {
                    n.options.remove(i);
                    structural = true;
                }
                if crate::theme::small(ui, "+ Option").clicked() {
                    n.options.push(Opt { text: "New option".into(), ..Default::default() });
                    structural = true;
                }
            }
            Ty::Condition => {
                ui.label("if");
                ch |= Self::expr_field(ui, &mut n.expr, &tv, "expression");
                ui.label(RichText::new("== != < > <= >= and or not + - * /").small().color(DIM));
            }
            Ty::Set => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("variable");
                    ch |= ui
                        .add(crate::theme::kit::TextEdit::singleline(&mut n.variable).desired_width(f32::INFINITY).hint_text("variable"))
                        .changed();
                });
                if !names.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for v in &names {
                            if crate::theme::small(ui, v).clicked() {
                                n.variable = v.clone();
                                ch = true;
                            }
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("operator");
                    crate::theme::kit::ComboBox::from_id_salt("insp_op").selected_text(&n.op).show_ui(ui, |ui| {
                        for o in ["=", "+=", "-="] {
                            if crate::theme::kit::selectable_value(ui, &mut n.op, o.to_string(), o).changed() {
                                ch = true;
                            }
                        }
                    });
                });
                ui.label("value");
                ch |= Self::expr_field(ui, &mut n.value, &tv, "expression");
                if !n.variable.is_empty() && !names.contains(&n.variable) {
                    ui.label(RichText::new("! not declared in Variables (it will still be created at runtime).").small().color(RED));
                }
            }
            Ty::Call => {
                let cur = if n.func.is_empty() { "- function -".to_string() } else { n.func.clone() };
                ui.horizontal_wrapped(|ui| {
                    ui.label("function");
                    crate::theme::kit::ComboBox::from_id_salt("insp_fn").selected_text(cur).show_ui(ui, |ui| {
                        for f in &funcs {
                            if crate::theme::kit::selectable_label(ui, n.func == f.name, format!("{}({})", f.name, f.args.join(", ")))
                                .clicked()
                            {
                                n.func = f.name.clone();
                                let old = n.args.clone();
                                n.args = (0..f.args.len())
                                    .map(|i| old.get(i).cloned().filter(|s| !s.is_empty()).unwrap_or_else(|| "\"\"".into()))
                                    .collect();
                                ch = true;
                            }
                        }
                    });
                });
                let labels: Vec<String> = match funcs.iter().find(|f| f.name == n.func) {
                    Some(f) if !f.args.is_empty() => f.args.clone(),
                    _ => (0..n.args.len()).map(|i| format!("arg{i}")).collect(),
                };
                if n.args.len() < labels.len() {
                    n.args.resize(labels.len(), String::new());
                }
                for (i, l) in labels.iter().enumerate() {
                    ui.label(l);
                    ch |= Self::expr_field(ui, &mut n.args[i], &tv, "e.g. \"sword\" or gold");
                }
                ui.label(RichText::new("Declare functions in the left panel.").small().color(DIM))
                    .on_hover_text("In your game: dlg.register_function(name, callable)");
            }
            Ty::Jump => {
                let cur = graphs.iter().find(|g| g.0 == n.graph).map(|g| g.1.clone()).unwrap_or_else(|| "- conversation -".into());
                ui.horizontal_wrapped(|ui| {
                    ui.label("go to");
                    crate::theme::kit::ComboBox::from_id_salt("insp_jg").selected_text(cur).show_ui(ui, |ui| {
                        for (id, nm) in &graphs {
                            if crate::theme::kit::selectable_label(ui, &n.graph == id, nm).clicked() {
                                n.graph = id.clone();
                                n.node.clear();
                                ch = true;
                            }
                        }
                    });
                });
                if graphs.iter().any(|g| g.0 == n.graph) {
                    let cur = jump_nodes.iter().find(|j| j.0 == n.node).map(|j| j.1.clone()).unwrap_or_else(|| "(its start)".into());
                    ui.horizontal_wrapped(|ui| {
                        ui.label("at node");
                        crate::theme::kit::ComboBox::from_id_salt("insp_jn").selected_text(cur).show_ui(ui, |ui| {
                            if crate::theme::kit::selectable_label(ui, n.node.is_empty(), "(its start)").clicked() {
                                n.node.clear();
                                ch = true;
                            }
                            for (id, nm) in &jump_nodes {
                                if crate::theme::kit::selectable_label(ui, &n.node == id, nm).clicked() {
                                    n.node = id.clone();
                                    ch = true;
                                }
                            }
                        });
                    });
                }
            }
            Ty::Random => {
                let mut del = None;
                for (i, o) in n.outs.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("branch {}", i + 1));
                        ch |= ui.add(crate::theme::drag_value(&mut o.weight).speed(0.1).range(0.0..=1000.0).prefix("w ")).changed();
                        if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                            del = Some(i);
                        }
                    });
                }
                if let Some(i) = del {
                    n.outs.remove(i);
                    structural = true;
                }
                if crate::theme::small(ui, "+ Branch").clicked() {
                    n.outs.push(Out::default());
                    structural = true;
                }
            }
            Ty::Wait => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("seconds");
                    ch |= ui.add(crate::theme::drag_value(&mut n.seconds).speed(0.05).range(0.0..=3600.0)).changed();
                });
            }
            Ty::Comment => {
                ch |= ui.add(crate::theme::kit::TextEdit::multiline(&mut n.text).desired_rows(4).desired_width(f32::INFINITY)).changed();
            }
            Ty::End => {
                ui.label(RichText::new("The conversation ends here.").small().color(DIM));
            }
            Ty::Start => {}
        }
        if ty != Ty::Start && crate::theme::btn_any(ui, RichText::new("Delete node (Del)").color(RED)).clicked() {
            delete = true;
        }
        if delete {
            let id = n.id.clone();
            self.remove_node(&id);
        } else if structural {
            self.mark_struct();
        } else if ch {
            self.dirty = true;
        }
    }

    fn playtest(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut act: Option<u8> = None;
        let mut choose = None;
        let wide = ui.available_width();
        let box_h = if self.stage.active { (wide * 0.3).clamp(120.0, 190.0) } else { 52.0 };
        egui::Frame::new()
            .fill(crate::theme::BAR)
            .stroke(egui::Stroke::new(1.0, SEPARATOR))
            .corner_radius(10.0)
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(box_h - 24.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if !self.stage.active {
                        ui.label(RichText::new("Press Start to play").color(DIM));
                    }
                    if let Some(t) = self.stage.face.and_then(|t| self.images.tex(ctx, t)) {
                        let (r, _) = ui.allocate_exact_size(vec2(88.0, 88.0), egui::Sense::hover());
                        ui.painter().rect_filled(r.expand(2.0), 8.0, crate::theme::DOCK);
                        ui.painter().image(t, r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        if self.stage.active && !self.stage.who.is_empty() {
                            ui.label(
                                RichText::new(&self.stage.who)
                                    .size(crate::theme::text::BODY)
                                    .strong()
                                    .color(self.stage.color.unwrap_or(TEXT)),
                            );
                        }
                        let vis = runner::visible_len(&self.stage.full);
                        let shown = self.stage.shown;
                        let done = shown >= vis as f32;
                        let text = if done { self.stage.full.clone() } else { runner::type_prefix(&self.stage.full, shown as usize + 1) };
                        let resp =
                            ui.add(egui::Label::new(bbcode_job(&text, (ui.available_width() - 4.0).max(60.0))).sense(egui::Sense::click()));
                        if resp.clicked() {
                            act = Some(1);
                        }
                        if self.stage.active && done && self.stage.choices.is_empty() {
                            let blink = (ctx.input(|i| i.time) * 2.0) as i64 % 2 == 0;
                            ui.label(
                                RichText::new(if blink { "▼  click, Space or Enter" } else { "    click, Space or Enter" })
                                    .size(crate::theme::text::SMALL)
                                    .color(DIM),
                            );
                            ctx.request_repaint_after(std::time::Duration::from_millis(500));
                        }
                    });
                });
            });
        ui.add_space(8.0);
        for (i, c) in self.stage.choices.iter().enumerate() {
            let label = RichText::new(format!("{}   {}", i + 1, c)).size(crate::theme::text::BODY);
            if ui.add(crate::theme::kit::Button::new(label).corner_radius(6.0).wide(ui.available_width())).clicked() {
                choose = Some(i);
            }
            ui.add_space(4.0);
        }
        if self.stage.active && !ctx.egui_wants_keyboard_input() {
            let (go, pick) = ctx.input(|i| {
                let go = i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter);
                let nums = [
                    egui::Key::Num1,
                    egui::Key::Num2,
                    egui::Key::Num3,
                    egui::Key::Num4,
                    egui::Key::Num5,
                    egui::Key::Num6,
                    egui::Key::Num7,
                    egui::Key::Num8,
                    egui::Key::Num9,
                ];
                (go, nums.iter().position(|k| i.key_pressed(*k)))
            });
            if let Some(n) = pick.filter(|n| *n < self.stage.choices.len()) {
                choose = Some(n);
            } else if go && self.stage.choices.is_empty() {
                act = Some(1);
            }
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if crate::theme::primary_button(ui, "", "Start", "").clicked() {
                act = Some(2);
            }
            if crate::theme::btn(ui, "From selected").clicked() {
                act = Some(3);
            }
            let can = self.runner.as_ref().is_some_and(|r| r.state == State::Line || r.state == State::Wait);
            if ui
                .add_enabled(can, crate::theme::kit::Button::new("Continue"))
                .on_disabled_hover_text("Nothing to continue here. Pick a choice or start again")
                .clicked()
            {
                act = Some(1);
            }
            if crate::theme::btn(ui, "Reset vars").clicked() {
                act = Some(4);
            }
            if ui
                .add_enabled(!self.past.is_empty(), crate::theme::kit::Button::new("◀ Back"))
                .on_disabled_hover_text("Nothing to go back to")
                .on_hover_text("Undo the last step, variables included")
                .clicked()
            {
                act = Some(5);
            }
        });
        crate::theme::kit::checkbox(ui, &mut self.follow, "Follow along on the canvas")
            .on_hover_text("The node being played is outlined; the view follows it, even into other conversations");
        ui.label(RichText::new("variables (change them while you play)").small().color(DIM));
        if self.runner.is_none() {
            self.runner = Some(Runner::new(&self.d, self.seed >> 1));
        }
        let mut changed = vec![];
        if let Some(r) = &mut self.runner {
            if r.vars.0.is_empty() {
                ui.label(RichText::new("none").color(DIM));
            }
            egui::Grid::new("story_play_vars").num_columns(2).spacing(vec2(10.0, 4.0)).show(ui, |ui| {
                for (name, value) in r.vars.0.iter_mut() {
                    ui.label(RichText::new(name.as_str()).small());
                    let edited = match value {
                        expr::V::Bool(b) => crate::theme::kit::checkbox(ui, b, if *b { "true" } else { "false" }).changed(),
                        expr::V::Int(n) => ui.add(crate::theme::kit::DragValue::new(n).speed(0.2)).changed(),
                        expr::V::Float(n) => ui.add(crate::theme::kit::DragValue::new(n).speed(0.05)).changed(),
                        expr::V::Str(text) => ui.add(crate::theme::kit::TextEdit::singleline(text).desired_width(140.0)).changed(),
                        expr::V::Null => {
                            ui.label("null");
                            false
                        }
                    };
                    if edited {
                        changed.push(format!("{name} set to {} by hand", value.display()));
                    }
                    ui.end_row();
                }
            });
        }
        self.rlog.extend(changed);
        ui.label(RichText::new("log").small().color(DIM));
        egui::ScrollArea::vertical().id_salt("dlg_log").max_height(120.0).show(ui, |ui| {
            for l in self.rlog.iter().rev() {
                ui.label(RichText::new(l).monospace().small().color(DIM));
            }
        });
        match act {
            Some(1) => self.advance(),
            Some(2) => self.start_test(false),
            Some(3) => self.start_test(true),
            Some(4) => {
                self.runner = None;
                self.stage = Stage::default();
                let r = Runner::new(&self.d, self.seed >> 1);
                self.runner = Some(r);
                self.pump();
                self.rlog.push("- variables reset -".into());
            }
            Some(5) => self.step_back(),
            _ => {}
        }
        if let Some(i) = choose {
            self.choose(i);
        }
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        let Some(name) = &mut self.export else { return };
        let mut open = true;
        let mut run: Option<u8> = None;
        let nodes: usize = self.d.graphs.iter().map(|g| g.nodes.len()).sum();
        let ports: usize = self.d.characters.iter().map(|c| c.portraits.iter().filter(|p| p.tex.is_some()).count()).sum();
        window::Window::new("Export the dialogue")
            .open(&mut open)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(format!(
                    "{} conversations - {} nodes - {} characters - {} portraits",
                    self.d.graphs.len(),
                    nodes,
                    self.d.characters.len(),
                    ports
                ));
                ui.horizontal(|ui| {
                    ui.label("file name");
                    crate::theme::kit::text_edit_singleline(ui, name);
                });
                {
                    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Kiln writes these into the game folder:");
                    ui.label(
                        RichText::new(
                            "addons/kiln_dialogue/   <- the parser addon\ndialogue/<name>.kdlg    <- your story\ndialogue/portraits/*.png",
                        )
                        .monospace()
                        .small(),
                    );
                    crate::forge_ui::callout(
                        ui,
                        crate::forge_ui::Tone::Teal,
                        "Turn on \"KILN Dialogue\" in Forge, under Settings, Plugins. See addons/kiln_dialogue/README.md.",
                    );
                }
                ui.horizontal(|ui| {
                    if crate::theme::primary_button(ui, "", "Export…", "").clicked() {
                        run = Some(1);
                    }
                    if crate::theme::btn(ui, "Save .zip…").clicked() {
                        run = Some(2);
                    }
                });
            });
        let nm = addon::slug(name);
        if !open {
            self.export = None;
        }
        match run {
            Some(1) => {
                let files = self.files(&nm);
                self.export = None;
                let game = crate::workspace::current_folder().and_then(|f| crate::workspace::games_in(&f).into_iter().next());
                crate::ui::files::save_into(
                    move || {
                        let d = crate::ui::files::Dialog::new().set_title("The game folder");
                        match game {
                            Some(g) => d.set_directory(g),
                            None => d,
                        }
                    },
                    move |dir| {
                        addon::write_dir(dir, &files)
                            .map(|_| format!("Wrote {} files into {}", files.len(), dir.display()))
                            .map_err(|e| anyhow::anyhow!("Export failed: {e}"))
                    },
                );
            }
            Some(2) => {
                let files = self.files(&nm);
                self.export = None;
                crate::ui::files::save(
                    || crate::ui::files::Dialog::new().add_filter("zip", &["zip"]).set_file_name("kiln_dialogue.zip"),
                    move |p| {
                        addon::write_zip(p, &files)
                            .map(|_| format!("Zipped dialogue + addon ({} files) to {}", files.len(), p.display()))
                            .map_err(|e| anyhow::anyhow!("Zip failed: {e}"))
                    },
                );
            }
            _ => {}
        }
    }

    fn apply_ink(&mut self, source: &str) -> Result<(), Vec<String>> {
        let mut new = ink_read::from_ink(source, &self.d)?;
        for g in &mut new.graphs {
            let kept = self.d.graphs.iter().find(|o| o.name == g.name).is_some_and(|old| ink_read::keep_places(g, old));
            if !kept {
                model::auto_layout(g, &|n| (canvas::node_w(n.ty), canvas::node_h(n)));
            }
        }
        let old_name = self.gi().map(|gi| self.d.graphs[gi].name.clone());
        self.d = new;
        self.gid = old_name
            .and_then(|n| self.d.graphs.iter().find(|g| g.name == n).map(|g| g.id.clone()))
            .or_else(|| self.d.graphs.first().map(|g| g.id.clone()))
            .unwrap_or_default();
        self.sel.clear();
        self.more.clear();
        self.inline = None;
        self.runner = None;
        self.past.clear();
        self.stage = Stage::default();
        self.cv.fit_next = true;
        self.fix_refs();
        self.mark_struct();
        self.commit_now();
        Ok(())
    }

    fn ink_editor(&mut self, ui: &mut egui::Ui) {
        let Some((mut text, mut errors)) = self.ink_text.take() else { return };
        let mut close = false;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Ink").strong());
            ui.label(
                RichText::new(if errors.is_empty() {
                    "The graph follows as you type"
                } else {
                    "The graph waits until this reads correctly"
                })
                .small()
                .color(if errors.is_empty() { crate::theme::SUCCESS } else { crate::theme::WARNING }),
            );
            if crate::theme::btn(ui, "Close").clicked() {
                close = true;
            }
        });
        if !errors.is_empty() {
            egui::ScrollArea::vertical().id_salt("ink_errors").max_height(90.0).show(ui, |ui| {
                for e in &errors {
                    ui.add(egui::Label::new(RichText::new(e).small().color(RED)).wrap());
                }
            });
        }
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        egui::ScrollArea::vertical().id_salt("ink_text").auto_shrink([false, false]).show(ui, |ui| {
            changed = ui
                .add(
                    crate::theme::kit::TextEdit::multiline(&mut text)
                        .id(egui::Id::unique("story_ink_text"))
                        .font(egui::FontId::new(crate::theme::text::BODY, font.family))
                        .desired_width(f32::INFINITY)
                        .desired_rows(30)
                        .lock_focus(true),
                )
                .changed();
        });
        let typing = ui.ctx().memory(|m| m.has_focus(egui::Id::unique("story_ink_text")));
        if changed {
            self.ink_typed = Some(std::time::Instant::now());
        }
        if let Some(at) = self.ink_typed {
            if at.elapsed().as_millis() >= 250 {
                self.ink_typed = None;
                match self.apply_ink_live(&text) {
                    Ok(()) => {
                        errors.clear();
                        self.ink_seen.1 = None;
                    }
                    Err(e) => errors = e,
                }
            } else {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(260));
            }
        }
        let sig = |s: &str| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            s.hash(&mut h);
            h.finish()
        };
        if self.ink_seen.1.is_none_or(|t| t.elapsed().as_millis() >= 400) && self.ink_typed.is_none() {
            let now = ink::to_ink(&self.d, "story", &self.gid);
            let s = sig(&now);
            if self.ink_seen.1.is_some() && s != self.ink_seen.0 && !typing && errors.is_empty() {
                text = now;
            }
            self.ink_seen = (s, Some(std::time::Instant::now()));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(450));
        }
        if !close {
            self.ink_text = Some((text, errors));
        }
    }

    fn apply_ink_live(&mut self, source: &str) -> Result<(), Vec<String>> {
        let (pan, zoom, fit) = (self.cv.pan, self.cv.zoom, self.cv.fit_next);
        self.apply_ink(source)?;
        self.cv.pan = pan;
        self.cv.zoom = zoom;
        self.cv.fit_next = fit;
        self.cv.card = None;
        Ok(())
    }

    fn prompt_window(&mut self, ctx: &egui::Context) {
        if self.prompt.is_none()
            && let Some((kind, title)) = self.reopen.take()
        {
            self.prompt = Some(Prompt { kind, title, text: String::new() });
        }
        let Some(p) = &mut self.prompt else { return };
        let mut open = true;
        let mut ok = false;
        let mut cancel = false;
        window::Window::new(p.title).open(&mut open).collapsible(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(
            ctx,
            |ui| {
                let r = crate::theme::kit::text_edit_singleline(ui, &mut p.text);
                if !r.has_focus() && !r.lost_focus() {
                    r.request_focus();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    ok = true;
                }
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "OK").clicked() {
                        ok = true;
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() {
                        cancel = true;
                    }
                });
            },
        );
        if !open || cancel {
            self.prompt = None;
            return;
        }
        if ok {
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
                    let g = Graph::new(&name);
                    self.gid = g.id.clone();
                    self.d.graphs.push(g);
                    self.sel.clear();
                    self.cv.fit_next = true;
                    self.runner = None;
                }
                PromptKind::RenameGraph => {
                    if let Some(gi) = self.gi() {
                        self.d.graphs[gi].name = name;
                    }
                }
                PromptKind::NewChar => {
                    let c = Character::new(&name, CHAR_COLORS[self.d.characters.len() % 5]);
                    self.charid = c.id.clone();
                    self.d.characters.push(c);
                }
            }
            self.mark_struct();
            self.commit_now();
        }
    }
}

fn bbcode_job(text: &str, width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    for s in runner::spans(text) {
        let color = s.color.as_deref().and_then(canvas::hex_color).unwrap_or(if s.bold { crate::theme::TEXT } else { TEXT });
        job.append(
            &s.text,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::proportional(crate::theme::text::BODY),
                color,
                italics: s.italic,
                underline: if s.underline { egui::Stroke::new(1.0, color) } else { egui::Stroke::NONE },
                strikethrough: if s.strike { egui::Stroke::new(1.0, color) } else { egui::Stroke::NONE },
                ..Default::default()
            },
        );
    }
    job
}

impl Tab for DialogueTab {
    fn undo_step(&mut self, redo: bool) -> bool {
        if redo {
            self.do_redo()
        } else {
            self.do_undo()
        }
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.d.graphs.iter().all(|g| g.nodes.len() < 2) {
            return vec![];
        }
        let name = addon::slug(stem);
        let mut files = self.files(&name);
        {
            files.push((format!("kiln_samples/story/{name}.tscn"), addon::sample_scene(&name).into_bytes()));
        }
        files.into_iter().map(|(path, bytes)| crate::auto_export::ForgeFile::new("", path, bytes)).collect()
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        if self.d.graphs.is_empty() {
            return vec![];
        }
        let files = addon::build_files(&self.d, "story", &|id| self.images.png(id));
        vec![crate::project::assets::Provided {
            source: "dialogue".into(),
            kind: crate::project::assets::Kind::Dialogue,
            name: "Dialogue addon".into(),
            detail: crate::pl(format!("{} conversation(s)", self.d.graphs.len())),
            files: std::sync::Arc::new(move || files.clone()),
        }]
    }
    fn id(&self) -> &'static str {
        "dialogue"
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if self.prompt.is_none() && !ui.ctx().text_edit_focused() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
            if let Some(gi) = self.gi() {
                self.prompt =
                    Some(Prompt { kind: PromptKind::RenameGraph, title: "Rename conversation", text: self.d.graphs[gi].name.clone() });
            }
        }
        let ctx = ui.ctx().clone();
        if !ctx.text_edit_focused() && ctx.input(|i| i.modifiers.command) {
            let (z, y, shift) = ctx.input(|i| (i.key_pressed(egui::Key::Z), i.key_pressed(egui::Key::Y), i.modifiers.shift));
            if z && !shift {
                self.flush_undo(&ctx);
                self.do_undo();
            } else if y || (z && shift) {
                self.do_redo();
            }
        }
        self.sync_shared(cx);
        self.tick_stage(cx.dt, &ctx);
        if self.side == 2
            && self.follow
            && let Some((graph, node)) = self.runner.as_ref().filter(|r| r.state != State::Idle).map(|r| (r.graph.clone(), r.node.clone()))
            && self.followed != node
        {
            self.followed = node.clone();
            if graph != self.gid {
                self.gid = graph;
                self.sel.clear();
                self.more.clear();
                self.cv.fit_next = false;
            }
            if let Some(n) = self.gi().and_then(|gi| self.d.graphs[gi].node(&node)) {
                let size = vec2(canvas::node_w(n.ty), canvas::node_h(n));
                let at = n.x * self.cv.zoom + self.cv.pan.x;
                let top = n.y * self.cv.zoom + self.cv.pan.y;
                if at < 0.0 || top < 0.0 || at + size.x * self.cv.zoom > self.cv.size.x || top + size.y * self.cv.zoom > self.cv.size.y {
                    self.cv.pan = self.cv.size * 0.5 - (vec2(n.x, n.y) + size * 0.5) * self.cv.zoom;
                }
            }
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
            if !self.sel.is_empty() && self.side != 2 {
                self.side = 0;
            }
            self.last_sel = self.sel.clone();
        }
        self.top_bar(ui, cx);
        let aw = ui.available_width();
        if !self.hide_left {
            egui::Panel::left("dlg_left")
                .default_size((aw * 0.2).clamp(230.0, 290.0))
                .size_range(170.0..=420.0)
                .frame(crate::theme::flush_dock())
                .show_still(ui, |ui| {
                    let out = crate::ui::dock::show(ui, &spec("dlg_left", LEFT_TABS, self.left_tab), Default::default(), |ui| {
                        crate::theme::fixed_panel(ui, |ui| self.left_ui(ui, cx))
                    });
                    if let Some(t) = out.picked {
                        self.left_tab = t;
                    }
                });
        }
        self.look = Some(ui.style().clone());
        if !self.hide_right && self.side != 0 {
            egui::Panel::right("dlg_right")
                .default_size((aw * 0.25).clamp(260.0, 340.0))
                .size_range(220.0..=480.0)
                .frame(crate::theme::flush_dock())
                .show_still(ui, |ui| {
                    let active = if self.side == 2 { 0 } else { 1 };
                    let out = crate::ui::dock::show(ui, &spec("dlg_right", RIGHT_TABS, active), Default::default(), |ui| {
                        crate::theme::fixed_panel(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if crate::theme::icon_btn(ui, "close", "").on_hover_text("Close this panel").clicked() {
                                        self.side = 0;
                                    }
                                });
                            });
                            egui::ScrollArea::vertical().id_salt("dlg_right_scroll").show(ui, |ui| match self.side {
                                1 => match self.d.characters.iter().position(|c| c.id == self.charid) {
                                    Some(ci) => self.character_ui(ui, &ctx, ci, cx),
                                    None => {
                                        ui.label(
                                            RichText::new(
                                                "Pick a character in the list on the left, or make one with + next to Characters.",
                                            )
                                            .color(DIM),
                                        );
                                    }
                                },
                                2 => self.playtest(ui, &ctx),
                                _ => {}
                            });
                        })
                    });
                    match out.picked {
                        Some(0) => self.side = 2,
                        Some(_) => self.side = 1,
                        None => {}
                    }
                });
        }
        if self.ink_text.is_some() {
            egui::Panel::left("dlg_ink")
                .default_size((aw * 0.34).clamp(300.0, 520.0))
                .size_range(260.0..=760.0)
                .frame(crate::theme::flush_dock())
                .show_still(ui, |ui| {
                    crate::ui::dock::show(ui, &spec("dlg_ink", INK_TAB, 0), Default::default(), |ui| {
                        crate::theme::fixed_panel(ui, |ui| self.ink_editor(ui))
                    });
                });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            egui::Panel::bottom("dlg_status").show(ui, |ui| {
                let info = match self.gi() {
                    Some(gi) => {
                        if crate::theme::dev() {
                            format!(
                                "{} - {} nodes - drawn {} nodes / {} wires ({:.2} ms)",
                                self.d.graphs[gi].name,
                                self.d.graphs[gi].nodes.len(),
                                self.cv.drawn.0,
                                self.cv.drawn.1,
                                self.canvas_ms
                            )
                        } else {
                            format!("{} · {} nodes", self.d.graphs[gi].name, self.d.graphs[gi].nodes.len())
                        }
                    }
                    None => String::new(),
                };
                ui.label(
                    RichText::new(if self.status.is_empty() { info } else { format!("{}   |   {}", self.status, info) }).small().color(DIM),
                );
                if !self.test_result.is_empty() {
                    ui.label(RichText::new(&self.test_result).small().color(crate::theme::SUCCESS));
                }
            });
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                let t = std::time::Instant::now();
                let mut imgs = std::mem::take(&mut self.images);
                self.canvas(ui, &mut imgs);
                self.images = imgs;
                self.canvas_ms = self.canvas_ms * 0.9 + t.elapsed().as_secs_f32() * 1000.0 * 0.1;
            });
        });
        self.export_window(&ctx);
        self.prompt_window(&ctx);
        self.flush_undo(&ctx);
        flush_status(&mut self.status);
    }
    fn help(&self) -> &'static str {
        "Left: conversations, characters and variables. Click a node to open its settings on the node itself; Esc folds it back. + Choices under a line hangs them off that line. Ink text writes the story as you type and the graph follows. Export (top right): game files, JSON or an ink script\nAdd node (top left) or right-click canvas - add a node      Drag from a port - connect\nDrag a node - move it      Double-click a wire - cut it\nScroll - zoom      Drag empty canvas / middle drag - pan\nDelete - remove selected node      Ctrl+Z / Ctrl+Y - undo / redo\nDrop a .kdlg file - import a story      Drop images (this tab active) - new portraits for the selected character\nPAINT button under a portrait - edit it in the Paint tab"
    }
    fn open_path_active(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) {
            if self.charid.is_empty() || !self.d.characters.iter().any(|c| c.id == self.charid) {
                let n = self.d.characters.len();
                let c = Character::new(&format!("Character {}", n + 1), CHAR_COLORS[n % CHAR_COLORS.len()]);
                self.charid = c.id.clone();
                self.d.characters.push(c);
            }
            let id = self.charid.clone();
            let n = self.import_images(&id, vec![p.to_path_buf()], cx);
            self.status = if n > 0 { format!("Added portrait from {}", p.display()) } else { format!("Could not read {}", p.display()) };
            return true;
        }
        self.open_path(p, cx)
    }
    fn open_path(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ink")) {
            let Ok(source) = std::fs::read_to_string(p) else {
                self.status = "Could not read that ink file".into();
                return true;
            };
            match self.apply_ink(&source) {
                Ok(()) => {
                    self.ink_text = None;
                    self.status = "Opened the ink file as conversations".into();
                }
                Err(errors) => {
                    self.side = 0;
                    self.ink_text = Some((source, errors));
                }
            }
            return true;
        }
        if p.extension().is_some_and(|e| e == "kdlg") {
            self.status = match self.import_kdlg(p, cx) {
                Ok(s) => s,
                Err(e) => format!("Import failed: {e}"),
            };
            return true;
        }
        if p.extension().is_some_and(|e| e == "json") {
            if let Ok(b) = std::fs::read(p) {
                if serde_json::from_slice::<serde_json::Value>(&b).is_ok_and(|v| v["kiln"] == model::GRAPHS_KIND) {
                    self.status = match self.import_json(&b) {
                        Ok(s) => s,
                        Err(e) => format!("{e:#}"),
                    };
                    return true;
                }
            }
        }
        false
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
            if !e.get(&format!("img/{id}.png")).is_some_and(|b| crate::imgfmt::decode_rgba(b).is_some()) {
                crate::project::note_damage(format!("portrait {id}"));
            }
            if let Some((w, h, px)) = e.get(&format!("img/{id}.png")).and_then(|b| crate::imgfmt::decode_rgba(b)) {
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
        self.ink_text = None;
        self.runner = None;
        self.d = d;
        self.images = images;
        self.gid = v["gid"].as_str().unwrap_or("").into();
        self.charid = v["charid"].as_str().unwrap_or("").into();
        self.sel.clear();
        self.undo = vec![serde_json::to_string(&self.d).unwrap_or_default()];
        self.redo.clear();
        self.dirty = false;
        self.cv.fit_next = true;
        self.fix_refs();
        self.ev_cursor = cx.shared.cursor();
    }
    fn reset(&mut self, cx: &mut TabCtx) -> bool {
        let d = Dialogue::default();
        self.undo = vec![serde_json::to_string(&d).unwrap_or_default()];
        self.redo.clear();
        self.d = d;
        self.images = Images::default();
        self.gid.clear();
        self.sel.clear();
        self.charid.clear();
        self.cv = canvas::Cv::default();
        self.dirty = false;
        self.more.clear();
        self.inline = None;
        self.past.clear();
        self.ink_text = None;
        self.runner = None;
        self.stage = Stage::default();
        self.rlog.clear();
        self.export = None;
        self.prompt = None;
        self.pick = None;
        self.test_result.clear();
        self.status.clear();
        self.ev_cursor = cx.shared.cursor();
        true
    }
    fn revision(&self) -> Option<u64> {
        let mut h = 0xcbf29ce484222325u64;
        if let Some(t) = self.undo.last() {
            for b in t.bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100000001b3);
            }
        }
        for i in &self.images.list {
            h = (h ^ i.id as u64 ^ ((i.rev as u64) << 32) ^ ((i.rgba.len() as u64) << 8)).wrapping_mul(0x100000001b3);
        }
        Some(h)
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        self.scenario(cx);
    }
    fn load_example(&mut self, cx: &mut TabCtx) {
        self.load_sample(cx);
    }
}

impl DialogueTab {
    fn scenario(&mut self, cx: &mut TabCtx) {
        let mut report: Vec<String> = vec![];
        if let Ok(w) = crate::dev_env("KILN_DLG_WINDOW") {
            if let Some((a, b)) = w.split_once('x') {
                if let (Ok(a), Ok(b)) = (a.parse::<f32>(), b.parse::<f32>()) {
                    self.want_size = Some(vec2(a, b));
                }
            }
        }
        self.hide_left = crate::dev_env("KILN_DLG_HIDE").is_ok_and(|v| v.contains('l'));
        self.hide_right = crate::dev_env("KILN_DLG_HIDE").is_ok_and(|v| v.contains('r'));
        self.load_sample(cx);
        let mut r = Runner::new(&self.d, 99);
        r.start(&self.d, "Sample: The Gatekeeper", "");
        r.advance(&self.d);
        r.choose(&self.d, 0);
        let lines = r.events.iter().filter(|e| matches!(e, Event::Line { .. })).count();
        r.advance(&self.d);
        assert_eq!(r.vars.get("gold"), Some(&expr::V::Int(5)), "bribe should cost 5 gold");
        report.push(format!("playtest ok ({lines} lines, gold={})", r.vars.get("gold").map(|v| v.display()).unwrap_or_default()));
        let files = self.files("story");
        let kdlg = files.iter().find(|f| f.0.ends_with(".kdlg")).map(|f| f.1.len()).unwrap_or(0);
        report.push(format!("export {} files ({} byte kdlg)", files.len(), kdlg));
        if let Ok(dir) = crate::dev_env("KILN_DLG_EXPORT") {
            match addon::write_dir(Path::new(&dir), &files) {
                Ok(_) => report.push(format!("wrote addon to {dir}")),
                Err(e) => report.push(format!("export failed: {e}")),
            }
        }
        let before = self.d.clone();
        let js = serde_json::to_vec(&self.json_doc()).unwrap_or_default();
        let ok =
            self.import_json(&js).is_ok() && self.d.graphs.len() == before.graphs.len() && self.d.graphs[0].nodes == before.graphs[0].nodes;
        report.push(format!("json roundtrip {}", if ok { "ok" } else { "FAILED" }));
        if let Some(n) = crate::dev_env("KILN_DLG_STRESS").ok().and_then(|s| s.parse::<usize>().ok()) {
            let mut g = Graph::new("Stress");
            let mut prev = g.start.clone();
            let spk = self.d.characters[0].id.clone();
            for i in 0..n {
                let mut nd = Node::new(
                    if i % 7 == 3 { Ty::Choice } else { Ty::Line },
                    300.0 + (i % 30) as f32 * 290.0,
                    40.0 + (i / 30) as f32 * 190.0,
                );
                nd.speaker = spk.clone();
                nd.text = format!("Stress line number {i} with some words to wrap onto several rows of text.");
                let id = nd.id.clone();
                if let Some(p) = g.node_mut(&prev) {
                    let pid = p.port_id(0);
                    p.set_port(&pid, &id);
                }
                g.nodes.push(nd);
                prev = id;
            }
            self.gid = g.id.clone();
            self.d.graphs.push(g);
            if crate::dev_env("KILN_DLG_FITALL").is_ok() {
                self.cv.fit_next = true;
            } else {
                self.cv.fit_next = false;
                self.cv.zoom = 0.8;
                self.cv.pan = vec2(-3000.0, -400.0);
            }
            self.mark_struct();
            report.push(format!("stress graph {n} nodes"));
        } else {
            if let Some(gi) = self.gi() {
                if let Some(n) = self.d.graphs[gi].nodes.iter().find(|n| n.ty == Ty::Choice) {
                    self.sel = n.id.clone();
                }
            }
            self.start_test(false);
            self.advance();
            self.advance();
            self.stage.shown = 1e9;
        }
        self.test_result = format!("scenario: {}", report.join(" | "));
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/story/tabs/dialogue/tests.rs"]
mod tests;
