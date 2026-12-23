use crate::gpu::Gpu;
use crate::modules::*;
use crate::ui::dialog::{self, Answer, Dialog};
#[allow(unused_imports)]
use eframe::egui_wgpu;
use egui::{Color32, RichText, pos2, vec2};
use std::collections::HashSet;
#[allow(unused_imports)]
use std::{any::Any, collections::HashMap, path::Path, sync::Arc, sync::Mutex};

pub(crate) mod addon;
use crate::formats::dialogue::{expr, ink_read, model};
mod canvas;
mod characters;
mod docks;
mod ink;
mod ink_panel;
mod playtest;
mod properties;
mod runner;
mod tables;
use model::*;
use runner::{Event, Runner, State, TagVal};

pub fn new(_gpu: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(DialogueTab::new())
}

use crate::theme::{DANGER as RED, TEXT, TEXT_SECONDARY as DIM};
/// Why a control of the bar is greyed.
const NO_GRAPH: &str = "Make a conversation first";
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

use crate::util::text::b64;
pub(crate) use crate::util::text::unb64_lossy as unb64;
/// The picture of a speaker for a mood, or any picture it has.
fn portrait_tex(speaker: Option<&Character>, expr: &str) -> Option<u32> {
    let c = speaker?;
    c.portraits
        .iter()
        .find(|p| p.name == expr && p.tex.is_some())
        .or_else(|| c.portraits.iter().find(|p| p.tex.is_some()))
        .and_then(|p| p.tex)
}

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
    /// Give the keyboard to the main field of the Properties panel at the next frame.
    type_main: bool,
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
            type_main: false,
            ink_typed: None,
            ink_seen: (0, None),
        }
    }
    fn mark_struct(&mut self) {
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
            self.more.retain(|id| self.d.graphs[gi].node(id).is_some());
        } else {
            self.sel.clear();
        }
        self.runner = None;
        self.stage = Stage::default();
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
                    self.stage.face = portrait_tex(speaker.as_ref(), &expression);
                    self.stage.right = tags.iter().any(|(k, v)| k == "side" && *v == TagVal::Val("right".into()));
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
                    self.stage.tags = extra;
                }
                Event::Choices(c) => {
                    self.stage.choices = c;
                    self.stage.wait = None;
                }
                Event::Call(f, _) => {
                    if !self.d.functions.iter().any(|x| x.name == f) {
                        self.rlog.push(format!("! {f} is not declared in Functions"));
                    }
                }
                Event::Wait(s) => {
                    self.stage.full = format!("[i]... {}s ...[/i]", num_text(s));
                    self.stage.tags.clear();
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

    fn ask_new_graph(&mut self) {
        let text = format!("Conversation {}", self.d.graphs.len() + 1);
        self.prompt = Some(Prompt { kind: PromptKind::NewGraph, title: "New conversation", text });
    }
    fn ask_rename_graph(&mut self) {
        if let Some(gi) = self.gi() {
            let text = self.d.graphs[gi].name.clone();
            self.prompt = Some(Prompt { kind: PromptKind::RenameGraph, title: "Rename conversation", text });
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let (mut add, mut act, mut act_l): (Option<egui::Pos2>, Option<&str>, Option<&str>) = (None, None, None);
        let open = self.gi().is_some();
        crate::theme::module_bar(
            ui,
            "dialogue",
            |ui| {
                let tip = "Add a node after the selected one, or in the middle of the view (or right-click the canvas)";
                crate::theme::enabled_group(ui, open, NO_GRAPH, |ui| {
                    let r = crate::theme::icon_text_button(ui, "plus", "Add node", false, tip);
                    if r.clicked() {
                        add = Some(r.rect.left_bottom() + vec2(0.0, 4.0));
                    }
                    ui.add_space(crate::theme::size::GAP_L);
                    if crate::theme::quiet_button(ui, "Tidy", "Lay the nodes out neatly, left to right").clicked() {
                        act_l = Some("tidy");
                    }
                    if crate::theme::tool_button(ui, "fit", false, "Fit", "", "Show the whole conversation").clicked() {
                        act_l = Some("fit");
                    }
                });
            },
            |ui| {
                let tip = "Your story with the Godot addon, or a JSON file";
                let r = crate::theme::enabled_group(ui, open, NO_GRAPH, |ui| crate::theme::primary_button(ui, "export", "Export", tip));
                let r = r.inner;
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
                let tip = "Play the conversation from its start, as the player sees it";
                let r = crate::theme::enabled_group(ui, open, NO_GRAPH, |ui| {
                    crate::theme::icon_text_button(ui, "play", "Play test", false, tip)
                });
                if r.inner.clicked() {
                    act = Some("play");
                }
            },
        );
        if add.is_some() {
            self.add_after_selected(add);
        }
        let act = act.or(act_l);
        match act {
            Some("tidy") => self.auto_layout(),
            Some("fit") => self.cv.view.fit(),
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
            Some("play") => {
                // A play test out of sight goes on where it was.
                let in_sight = std::mem::take(&mut self.panels.play_test);
                self.panels.want = Some(docks::PLAY);
                if in_sight || !self.stage.active {
                    self.start_test(false);
                }
            }
            _ => {}
        }
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        let Some(name) = &mut self.export else { return };
        let nodes: usize = self.d.graphs.iter().map(|g| g.nodes.len()).sum();
        let ports: usize = self.d.characters.iter().map(|c| c.portraits.iter().filter(|p| p.tex.is_some()).count()).sum();
        let form = Dialog::new("Export the dialogue")
            .main("Export…")
            .tip("Pick the game folder")
            .other("Save .zip…", "The same files in one archive");
        let answer = form.show(ctx, |ui, _| {
            ui.label(crate::util::text::pl(format!(
                "{} conversations - {} node(s) - {} character(s) - {} portraits",
                self.d.graphs.len(),
                nodes,
                self.d.characters.len(),
                ports
            )));
            ui.horizontal(|ui| {
                ui.label("File name");
                ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(f32::INFINITY));
            });
            {
                crate::theme::note(ui, crate::theme::Tone::Teal, "Kiln writes these into the game folder:");
                ui.label(
                    RichText::new(
                        "addons/kiln_dialogue/   <- the parser addon\ndialogue/<name>.kdlg    <- your story\ndialogue/portraits/*.png",
                    )
                    .monospace()
                    .small(),
                );
                crate::theme::note(
                    ui,
                    crate::theme::Tone::Teal,
                    "Turn on \"KILN Dialogue\" in Forge, under Settings, Plugins. See addons/kiln_dialogue/README.md.",
                );
            }
        });
        let nm = addon::slug(name);
        match answer {
            Answer::Main => {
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
                            .map(|_| crate::util::text::pl(format!("Wrote {} file(s) into {}", files.len(), dir.display())))
                            .map_err(|e| anyhow::anyhow!("Export failed: {e}"))
                    },
                );
            }
            Answer::Other(_) => {
                let files = self.files(&nm);
                self.export = None;
                crate::ui::files::save(
                    || crate::ui::files::Dialog::new().add_filter("zip", &["zip"]).set_file_name("kiln_dialogue.zip"),
                    move |p| {
                        addon::write_zip(p, &files)
                            .map(|_| crate::util::text::pl(format!("Zipped dialogue + addon ({} file(s)) to {}", files.len(), p.display())))
                            .map_err(|e| anyhow::anyhow!("Zip failed: {e}"))
                    },
                );
            }
            Answer::Cancel => self.export = None,
            Answer::Waiting => {}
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

impl DialogueTab {
    fn status_bar(&self, ui: &mut egui::Ui) {
        let open = self.gi().map(|gi| &self.d.graphs[gi]);
        crate::theme::status_bar(
            ui,
            "story",
            |ui| {
                if let Some(g) = open {
                    crate::theme::fact(
                        ui,
                        "nodes",
                        crate::util::text::pl(format!("{} node(s), {} selected", g.nodes.len(), self.picked_ids().len())),
                    );
                }
                if !self.test_result.is_empty() {
                    crate::theme::hint(ui, &self.test_result);
                }
            },
            |ui| {
                crate::theme::fact(ui, "characters", crate::util::text::pl(format!("{} character(s)", self.d.characters.len())));
                crate::theme::fact(ui, "conversations", format!("{} conversations", self.d.graphs.len()));
                if crate::theme::dev() {
                    let (nodes, wires) = self.cv.view.drawn;
                    crate::theme::fact(
                        ui,
                        "drawn",
                        crate::util::text::pl(format!("{nodes} node(s), {wires} wires in {:.2} ms", self.canvas_ms)),
                    );
                }
            },
        );
    }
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
        let mut look = crate::wallpaper::config();
        if crate::ui::menu::check(ui, &mut look.ligatures, "Ligatures")
            .on_hover_text("Join pairs such as -> and != into one symbol, everywhere in Kiln. Turn off to see every character you typed")
            .changed()
        {
            crate::wallpaper::set_config(look);
            crate::wallpaper::apply_look(ui.ctx());
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if self.prompt.is_none() && !ui.ctx().text_edit_focused() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
            self.ask_rename_graph();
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
                self.cv.fit_next = false;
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
        self.export_window(&ctx);
        self.prompt_window(&ctx);
        self.flush_undo(&ctx);
        flush_status(&mut self.status);
    }
    fn help(&self) -> &'static str {
        "Right: conversations, characters and the settings of the selected node (Properties). Click a node to edit it there; double-click it to type at once. Below: the play test, the ink text, variables and functions; ☰ > Panels shows, hides and resets the panels. + Choices under a line hangs them off that line. Ink text writes the story as you type and the graph follows. Export (top right): game files, JSON or an ink script\nAdd node (top left) or right-click canvas - add a node      Drag from a port - connect\nRight-click a node - what can be done with it      Ctrl+Enter - add after the selected node\nDrag a node - move it      Drag a wire - bend it      Double-click a wire - cut it\nScroll - zoom      Drag empty canvas / middle drag - pan\nDelete - remove selected node      Ctrl+Z / Ctrl+Y - undo / redo\nDrop a .kdlg file - import a story      Drop images (this tab active) - new portraits for the selected character\nPAINT button under a portrait - edit it in the Paint tab"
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
                    self.panels.want = Some(docks::INK);
                    self.ink_typed = None;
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
        self.ink_typed = None;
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
        self.ink_typed = None;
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
        self.load_sample(cx);
        let mut r = Runner::new(&self.d, 99);
        r.start(&self.d, "Sample: The Gatekeeper", "");
        r.advance(&self.d);
        r.choose(&self.d, 0);
        let lines = r.events.iter().filter(|e| matches!(e, Event::Line { .. })).count();
        r.advance(&self.d);
        assert_eq!(r.vars.get("gold"), Some(&expr::V::Int(5)), "bribe should cost 5 gold");
        report.push(crate::util::text::pl(format!(
            "playtest ok ({lines} line(s), gold={})",
            r.vars.get("gold").map(|v| v.display()).unwrap_or_default()
        )));
        let files = self.files("story");
        let kdlg = files.iter().find(|f| f.0.ends_with(".kdlg")).map(|f| f.1.len()).unwrap_or(0);
        report.push(crate::util::text::pl(format!("export {} file(s) ({} byte kdlg)", files.len(), kdlg)));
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
                nd.text = crate::util::text::pl(format!("Stress line number {i} with some word(s) to wrap onto several rows of text."));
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
                self.cv.view.full_size(pos2(4350.0, 950.0));
            }
            self.mark_struct();
            report.push(crate::util::text::pl(format!("stress graph {n} node(s)")));
        } else {
            if let Some(gi) = self.gi() {
                if let Some(n) = self.d.graphs[gi].nodes.iter().find(|n| n.ty == Ty::Choice) {
                    self.sel = n.id.clone();
                }
            }
            self.panels.want = Some(docks::PLAY);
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
