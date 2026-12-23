use crate::gpu::Gpu;
use crate::modules::*;
use crate::sfx::{
    Pcm, bank,
    fx::{self, Fx, FxKind},
};
use crate::theme::{self as theme, BACKGROUND, DANGER, DECORATION, DOCK, INFO, SUCCESS, TEXT, TEXT_MUTED, TEXT_SECONDARY, WARNING};
use crate::ui::window;
use eframe::egui::{Align2, Color32, FontId, Rect, RichText, Sense, Stroke, pos2, vec2};
#[allow(unused_imports)]
use eframe::egui_wgpu;
use serde::{Deserialize, Serialize};
#[allow(unused_imports)]
use std::{any::Any, path::Path, sync::Mutex};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::{Duration, Instant},
};

pub mod kit;
pub mod rec;
mod wave;

pub fn new(_gpu: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(Studio::new())
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
struct Line {
    id: u32,
    who: String,
    text: String,
    takes: Vec<u32>,
    note: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Session {
    name: String,
    lines: Vec<Line>,
    cur: usize,
    chain: Vec<Fx>,
    naming: String,
    noise: Vec<f32>,
    next_id: u32,
    free: Vec<u32>,
}
impl Default for Session {
    fn default() -> Self {
        Session {
            name: "Session 1".into(),
            lines: vec![],
            cur: 0,
            chain: fx::presets()[0].2.clone(),
            naming: "{who}_{line}_{n}".into(),
            noise: vec![],
            next_id: 1,
            free: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Prefs {
    device: Option<String>,
    chan: usize,
    gain_db: f32,
    countdown: u32,
    preroll: f32,
    text: f32,
    hold: bool,
    auto_clip: bool,
    auto_next: bool,
    big: bool,
    contrast: bool,
    bits: u32,
    csv: bool,
    lat_ms: f32,
    mic_off: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            device: None,
            chan: 0,
            gain_db: 0.0,
            countdown: 0,
            preroll: 0.5,
            text: 30.0,
            hold: false,
            auto_clip: true,
            auto_next: false,
            big: true,
            contrast: false,
            bits: 24,
            csv: true,
            lat_ms: 0.0,
            mic_off: false,
        }
    }
}
fn prefs_path() -> Option<std::path::PathBuf> {
    let test = std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off")
        || crate::dev_env("KILN_INPUT").is_ok()
        || crate::dev_env("KILN_SCENARIO").is_ok();
    crate::shell::data_dir(test).map(|d| d.join("studio.json"))
}

pub fn mic_prefs() -> (Option<String>, usize, f32, f32) {
    let p: Prefs = prefs_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    (p.device, p.chan, p.gain_db, p.lat_ms)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Record,
    Clips,
    Bank,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChainFor {
    Session,
    Clip,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RecFor {
    Line(u32),
    Free,
    RoomTone,
}
struct Meter {
    peak: f32,
    rms: f32,
    hold: f32,
    hold_at: Instant,
}

struct Step {
    s: Session,
    sounds: Vec<(u32, Option<bank::Sound>)>,
}
#[derive(Default)]
struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    seen: Option<(Session, Vec<bank::Sound>)>,
    mark: (u64, u64),
    rebase: bool,
}
pub struct Studio {
    rec: Option<rec::Recorder>,
    rec_err: Option<String>,
    inputs: Vec<rec::Input>,
    listed: bool,
    prefs: Prefs,
    prefs_saved: Prefs,
    s: Session,
    view: View,
    take: Option<u32>,
    wave: wave::WaveUi,
    mips: HashMap<u32, (String, Arc<wave::Mip>)>,
    sel: BTreeSet<u32>,
    focus: Option<u32>,
    chain_for: ChainFor,
    count_until: Option<Instant>,
    rec_for: Option<RecFor>,
    rec_at: Option<Instant>,
    r_down: bool,
    meter: Meter,
    script_edit: Option<String>,
    filter: String,
    folder: Option<String>,
    all_sounds: bool,
    stats: HashMap<u32, (bank::Edit, fx::Stats)>,
    bypass: bool,
    play_tag: u64,
    play_rate: f32,
    play_off: f32,
    bank_ed: crate::sfx::ui::Editor,
    status: String,
    export_ids: Vec<u32>,
    tpl: String,
    tag_buf: String,
    renaming: Option<(u32, String, bool)>,
    folder_buf: String,
    confirm_del: Option<Vec<u32>>,
    show_fx: bool,
    export_open: bool,
    export_scope: u8,
    hist: History,
}

fn fill(tpl: &str, who: &str, line: Option<usize>, n: usize, take: usize, session: &str, text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().take(4).collect();
    let s = tpl
        .replace("{who}", if who.is_empty() { "line" } else { who })
        .replace("{line}", &line.map_or("x".into(), |l| format!("{:03}", l + 1)))
        .replace("{n}", &format!("{n:02}"))
        .replace("{take}", &take.to_string())
        .replace("{session}", session)
        .replace("{text}", &words.join("_"));
    let s = s.trim().to_string();
    if s.is_empty() { "clip".into() } else { s }
}
fn parse_script(t: &str) -> Vec<(String, String)> {
    t.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let split = l.find(':').or_else(|| l.find('\t')).filter(|&i| i > 0 && i <= 32 && !l[..i].contains(['.', '!', '?', ',', '"']));
            match split {
                Some(i) => (l[..i].trim().to_string(), l[i + 1..].trim().to_string()),
                None => (String::new(), l.to_string()),
            }
        })
        .filter(|(_, t)| !t.is_empty())
        .collect()
}
fn secs_of(id: u32) -> f32 {
    bank().rendered(id).map_or(0.0, |p| p.secs())
}
fn has_tag(s: &bank::Sound, t: &str) -> bool {
    s.tags.iter().any(|x| x == t)
}

impl Studio {
    fn new() -> Self {
        let prefs: Prefs =
            prefs_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Studio {
            rec: None,
            rec_err: None,
            inputs: vec![],
            listed: false,
            prefs_saved: prefs.clone(),
            prefs,
            s: Session::default(),
            view: View::Record,
            take: None,
            wave: Default::default(),
            mips: HashMap::new(),
            sel: BTreeSet::new(),
            focus: None,
            chain_for: ChainFor::Session,
            count_until: None,
            rec_for: None,
            rec_at: None,
            r_down: false,
            meter: Meter { peak: 0.0, rms: 0.0, hold: 0.0, hold_at: Instant::now() },
            script_edit: None,
            filter: String::new(),
            folder: None,
            all_sounds: false,
            stats: HashMap::new(),
            bypass: false,
            play_tag: 7000,
            play_rate: 48000.0,
            play_off: 0.0,
            bank_ed: Default::default(),
            status: String::new(),
            export_ids: vec![],
            tpl: "{who}_{line}_{n}".into(),
            tag_buf: String::new(),
            renaming: None,
            folder_buf: String::new(),
            confirm_del: None,
            show_fx: true,
            export_open: false,
            export_scope: 0,
            hist: History::default(),
        }
    }
    fn now(&self) -> (Session, Vec<bank::Sound>) {
        (Session { cur: 0, ..self.s.clone() }, bank().sounds.clone())
    }
    fn mark(&self) -> (u64, u64) {
        let rev = bank().rev;
        (self.revision().unwrap_or(0), rev)
    }
    fn remember(&mut self) {
        if self.recording() {
            return;
        }
        let mark = self.mark();
        let rebase = std::mem::take(&mut self.hist.rebase);
        if !rebase && self.hist.seen.is_some() && mark == self.hist.mark {
            return;
        }
        self.hist.mark = mark;
        let now = self.now();
        let Some((was_s, was_b)) = self.hist.seen.replace((now.0.clone(), now.1.clone())) else { return };
        if rebase {
            return;
        }
        let mut sounds: Vec<(u32, Option<bank::Sound>)> =
            was_b.iter().filter(|was| !now.1.iter().any(|is| is == *was)).map(|was| (was.id, Some(was.clone()))).collect();
        sounds.extend(now.1.iter().filter(|is| !was_b.iter().any(|was| was.id == is.id)).map(|is| (is.id, None)));
        if sounds.is_empty() && was_s == now.0 {
            return;
        }
        self.hist.undo.push(Step { s: was_s, sounds });
        if self.hist.undo.len() > 100 {
            self.hist.undo.remove(0);
        }
        self.hist.redo.clear();
    }
    fn travel(&mut self, redo: bool) {
        if self.recording() {
            self.status = "Stop the take first".into();
            return;
        }
        self.remember();
        let Some(step) = (if redo { self.hist.redo.pop() } else { self.hist.undo.pop() }) else {
            self.status = if redo { "Nothing to redo".into() } else { "Nothing to undo".into() };
            return;
        };
        let line = self.s.cur;
        let back_to = Session { cur: 0, ..self.s.clone() };
        let mut sounds = vec![];
        {
            let mut held = bank();
            for (id, was) in step.sounds {
                sounds.push((id, held.get(id).cloned()));
                match was {
                    Some(sound) => held.put_back(sound),
                    None => held.remove(id),
                }
            }
        }
        self.s = step.s;
        self.s.cur = line.min(self.s.lines.len().saturating_sub(1));
        let inverse = Step { s: back_to, sounds };
        if redo {
            self.hist.undo.push(inverse);
        } else {
            self.hist.redo.push(inverse);
        }
        self.hist.seen = Some(self.now());
        self.hist.mark = self.mark();
        {
            let held = bank();
            if self.take.is_some_and(|t| held.get(t).is_none()) {
                self.take = None;
            }
            if self.focus.is_some_and(|f| held.get(f).is_none()) {
                self.focus = None;
            }
            self.sel.retain(|id| held.get(*id).is_some());
        }
        self.mips.clear();
        self.stats.clear();
        self.script_edit = None;
        self.status = if redo { "Redone".into() } else { "Undone".into() };
    }
    fn save_prefs(&mut self) {
        if self.prefs == self.prefs_saved {
            return;
        }
        self.prefs_saved = self.prefs.clone();
        if let Some(p) = prefs_path() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(p, serde_json::to_vec_pretty(&self.prefs).unwrap_or_default());
        }
    }
    fn open_mic(&mut self) {
        if self.rec.as_ref().is_some_and(|r| r.recording()) {
            return;
        }
        self.rec = None;
        match rec::Recorder::open(self.prefs.device.as_deref(), self.prefs.chan, self.prefs.gain_db, self.prefs.preroll) {
            Ok(r) => {
                self.rec_err = None;
                self.rec = Some(r);
            }
            Err(e) => self.rec_err = Some(format!("{e:#}")),
        }
    }
    fn folder_root(&self) -> String {
        format!("Studio/{}", self.s.name.trim())
    }
    fn line_of_take(&self, take: u32) -> Option<usize> {
        self.s.lines.iter().position(|l| l.takes.contains(&take))
    }
    fn line_of(&self, id: u32) -> Option<usize> {
        let b = bank();
        let key = b.get(id)?.key.clone();
        let takes: Vec<(usize, String)> = self
            .s
            .lines
            .iter()
            .enumerate()
            .flat_map(|(i, l)| l.takes.iter().filter_map(|t| b.get(*t).map(|s| (i, s.key.clone()))).collect::<Vec<_>>())
            .collect();
        takes.into_iter().find(|(_, k)| *k == key).map(|(i, _)| i)
    }
    fn clips_of(&self, take: u32) -> Vec<(u32, f32, f32, String, bool)> {
        let mut b = bank();
        let Some(key) = b.get(take).map(|s| s.key.clone()) else { return vec![] };
        let len = b.source(take).map_or(0.0, |p| p.secs());
        b.sounds
            .iter()
            .filter(|s| s.id != take && s.key == key && has_tag(s, "clip"))
            .map(|s| (s.id, s.edit.start, if s.edit.end > 0.0 { s.edit.end } else { len }, s.name.clone(), s.star))
            .collect()
    }
    fn studio_sounds(&self) -> Vec<u32> {
        let q = self.filter.trim().to_lowercase();
        let b = bank();
        b.sounds
            .iter()
            .filter(|s| {
                (self.all_sounds || has_tag(s, "clip"))
                    && self.folder.as_ref().is_none_or(|f| s.folder == *f || s.folder.starts_with(&format!("{f}/")))
                    && (q.is_empty()
                        || s.name.to_lowercase().contains(&q)
                        || s.tags.iter().any(|t| t.to_lowercase().contains(&q))
                        || s.note.to_lowercase().contains(&q))
            })
            .map(|s| s.id)
            .collect()
    }
    fn new_chain(&self) -> Vec<Fx> {
        let mut c = self.s.chain.clone();
        for f in c.iter_mut() {
            if f.kind == FxKind::Denoise && f.profile.is_empty() && self.s.noise.len() == fx::BINS {
                f.profile = self.s.noise.clone();
            }
        }
        c
    }
    fn make_clip(&mut self, take: u32, a: f32, b: f32) -> Option<u32> {
        let li = self.line_of_take(take);
        let (who, text) = li.and_then(|i| self.s.lines.get(i)).map_or((String::new(), String::new()), |l| (l.who.clone(), l.text.clone()));
        let n = self.clips_of(take).len()
            + li.map_or(0, |i| self.s.lines[i].takes.iter().filter(|t| **t != take).map(|t| self.clips_of(*t).len()).sum())
            + 1;
        let tk = li.map_or(1, |i| self.s.lines[i].takes.iter().position(|t| *t == take).unwrap_or(0) + 1);
        let name = fill(&self.s.naming, &who, li, n, tk, &self.s.name, &text);
        let chain = self.new_chain();
        let folder = format!("{}/Clips{}", self.folder_root(), if who.is_empty() { String::new() } else { format!("/{who}") });
        let mut bk = bank();
        let full = b <= a + 1e-4;
        let e = bank::Edit {
            start: if full { 0.0 } else { a },
            end: if full { 0.0 } else { b },
            fade_in: 0.004,
            fade_out: 0.01,
            fx: chain,
            ..Default::default()
        };
        let id = bk.derive(take, &name, e)?;
        if let Some(s) = bk.get_mut(id) {
            s.origin = "studio".into();
            s.folder = folder;
            s.tags = vec!["clip".into()];
            if !who.is_empty() {
                s.tags.push(who);
            }
            s.note = text;
        }
        drop(bk);
        self.sel.clear();
        self.sel.insert(id);
        self.focus = Some(id);
        self.chain_for = ChainFor::Clip;
        Some(id)
    }
    fn auto_split(&mut self, take: u32) {
        let Some(src) = bank().source(take) else { return };
        let regions = bank::split(&src, -38.0, 0.35, 0.15, 0.08);
        if regions.is_empty() {
            self.status = "No speech found in this take (all below the silence threshold)".into();
            return;
        }
        let n = regions.len();
        for (a, b) in regions {
            self.make_clip(take, a, b);
        }
        self.status = format!("Cut {n} clip{} at the pauses", if n == 1 { "" } else { "s" });
    }
    fn arm(&mut self, what: RecFor) {
        if self.rec.is_none() {
            self.prefs.mic_off = false;
            self.open_mic();
        }
        if self.rec.is_none() {
            let what = "Could not open the microphone. Pick another at the top.";
            crate::modules::notify_detail(crate::modules::Level::Error, what, self.rec_err.clone());
            return;
        }
        crate::sfx::play::stop();
        self.rec_for = Some(what);
        let cd = if what == RecFor::RoomTone { 0 } else { self.prefs.countdown };
        if cd > 0 {
            self.count_until = Some(Instant::now() + Duration::from_secs(cd as u64));
        } else {
            self.begin();
        }
    }
    fn begin(&mut self) {
        self.count_until = None;
        if let Some(r) = &self.rec {
            if self.rec_for == Some(RecFor::RoomTone) {
                let _ = r.stop();
            }
            r.start();
            self.rec_at = Some(Instant::now());
        }
    }
    fn recording(&self) -> bool {
        self.rec.as_ref().is_some_and(|r| r.recording()) || self.count_until.is_some()
    }
    fn finish(&mut self, keep: bool) {
        self.count_until = None;
        let what = self.rec_for.take();
        self.rec_at = None;
        let Some(r) = &self.rec else { return };
        let data = r.stop();
        let rate = r.rate as f32;
        if !keep || data.len() < (rate * 0.1) as usize {
            self.status = if keep { "Take too short - nothing kept".into() } else { "Take discarded".into() };
            return;
        }
        let clipped = data.iter().filter(|x| x.abs() >= 0.999).count();
        let root = self.folder_root();
        match what {
            Some(RecFor::RoomTone) => {
                self.s.noise = fx::noise_profile(&data);
                let mut b = bank();
                let id = b.add_take("Room tone", &Pcm { data, rate }, "studio", &format!("{root}/Room tone"));
                if let Some(s) = b.get_mut(id) {
                    s.tags = vec!["roomtone".into()];
                }
                drop(b);
                self.status = "Room tone learned - noise reduction now uses it".into();
            }
            Some(RecFor::Line(lid)) => {
                let Some(li) = self.s.lines.iter().position(|l| l.id == lid) else { return };
                let (who, k) = (self.s.lines[li].who.clone(), self.s.lines[li].takes.len() + 1);
                let name = format!("{}_{:03}_take{k}", if who.is_empty() { "line" } else { &who }, li + 1);
                let mut b = bank();
                let id = b.add_take(&name, &Pcm { data, rate }, "studio", &format!("{root}/Takes"));
                if let Some(s) = b.get_mut(id) {
                    s.tags = vec!["take".into()];
                    if !who.is_empty() {
                        s.tags.push(who);
                    }
                    s.note = self.s.lines[li].text.clone();
                }
                drop(b);
                self.s.lines[li].takes.push(id);
                self.take = Some(id);
                if self.prefs.auto_clip {
                    self.make_clip(id, 0.0, 0.0);
                }
                self.status = format!(
                    "Take {k} of line {} kept{}",
                    li + 1,
                    if clipped > 0 { format!(" - WARNING: {clipped} clipped samples, lower the gain") } else { String::new() }
                );
                if self.prefs.auto_next && li + 1 < self.s.lines.len() {
                    self.s.cur = li + 1;
                }
            }
            _ => {
                let k = self.s.free.len() + 1;
                let mut b = bank();
                let id = b.add_take(&format!("{}_take{k}", self.s.name.trim()), &Pcm { data, rate }, "studio", &format!("{root}/Takes"));
                if let Some(s) = b.get_mut(id) {
                    s.tags = vec!["take".into()];
                }
                drop(b);
                self.s.free.push(id);
                self.take = Some(id);
                if self.prefs.auto_clip {
                    self.make_clip(id, 0.0, 0.0);
                }
                self.status = format!("Take {k} kept");
            }
        }
    }
    fn play(&mut self, p: Arc<Pcm>, off: f32) {
        crate::sfx::play::stop();
        self.play_tag += 1;
        self.play_rate = p.rate;
        self.play_off = off;
        crate::sfx::play::pcm(p, 1.0, 0.0, self.play_tag);
    }
    fn playhead(&self) -> Option<f32> {
        crate::sfx::play::position(self.play_tag, self.play_rate).map(|t| t + self.play_off)
    }
    fn play_sound(&mut self, id: u32) {
        let raw = self.bypass;
        let p = {
            let mut b = bank();
            if raw {
                let (st, en) = b.get(id).map_or((0.0, 0.0), |s| (s.edit.start, s.edit.end));
                b.source(id).map(|src| (slice(&src, st, en), st))
            } else {
                b.rendered(id).map(|p| (p, -1e6))
            }
        };
        if let Some((p, off)) = p {
            self.play(p, off);
        }
    }
    fn play_toggle(&mut self) {
        if self.playhead().is_some() {
            crate::sfx::play::stop();
            self.play_tag += 1;
            return;
        }
        if let (Some(t), Some((a, b))) = (self.take, self.wave.sel_sorted()) {
            let Some(src) = bank().source(t) else { return };
            let mut p = slice(&src, a, b);
            if !self.bypass {
                let mut d = p.data.clone();
                fx::apply_chain(&mut d, p.rate, &self.preview_chain());
                p = Arc::new(Pcm { data: d, rate: p.rate });
            }
            self.play(p, a);
            return;
        }
        if let Some(c) = self.focus {
            self.play_sound(c);
            return;
        }
        if let Some(t) = self.take {
            let p = bank().source(t);
            if let Some(p) = p {
                let at = self.wave.cursor;
                let p2 = slice(&p, at, 0.0);
                self.play(p2, at);
            }
        }
    }
    fn preview_chain(&self) -> Vec<Fx> {
        let c = match (self.chain_for, self.focus) {
            (ChainFor::Clip, Some(id)) => bank().get(id).map(|s| s.edit.fx.clone()).unwrap_or_default(),
            _ => self.new_chain(),
        };
        c.into_iter().filter(|f| f.kind != FxKind::Trim).collect()
    }
    fn mip(&mut self, id: u32) -> Option<Arc<wave::Mip>> {
        let mut b = bank();
        let key = b.get(id)?.key.clone();
        if let Some((k, m)) = self.mips.get(&id) {
            if *k == key {
                return Some(m.clone());
            }
        }
        let src = b.source(id)?;
        drop(b);
        let m = Arc::new(wave::Mip::new(src));
        self.mips.insert(id, (key, m.clone()));
        if self.mips.len() > 24 {
            let k = *self.mips.keys().next().unwrap();
            if k != id {
                self.mips.remove(&k);
            }
        }
        Some(m)
    }
    fn stats_of(&mut self, id: u32) -> Option<fx::Stats> {
        let e = bank().get(id)?.edit.clone();
        if let Some((pe, s)) = self.stats.get(&id) {
            if *pe == e {
                return Some(*s);
            }
        }
        let p = bank().rendered(id)?;
        let s = fx::stats(&p.data, p.rate);
        self.stats.insert(id, (e, s));
        Some(s)
    }
    fn delete(&mut self, ids: &[u32]) {
        let mut b = bank();
        for id in ids {
            b.remove(*id);
        }
        drop(b);
        for l in self.s.lines.iter_mut() {
            l.takes.retain(|t| !ids.contains(t));
        }
        self.s.free.retain(|t| !ids.contains(t));
        if self.take.is_some_and(|t| ids.contains(&t)) {
            self.take = None;
        }
        self.sel.retain(|s| !ids.contains(s));
        if self.focus.is_some_and(|f| ids.contains(&f)) {
            self.focus = None;
        }
        self.status = format!("Deleted {} sound{}", ids.len(), if ids.len() == 1 { "" } else { "s" });
    }
    fn set_script(&mut self, text: &str) {
        let parsed = parse_script(text);
        let mut old = std::mem::take(&mut self.s.lines);
        let mut lines = vec![];
        for (who, t) in parsed {
            if let Some(i) = old.iter().position(|l| l.text == t && l.who == who) {
                lines.push(old.remove(i));
            } else {
                lines.push(Line { id: self.s.next_id, who, text: t, ..Default::default() });
                self.s.next_id += 1;
            }
        }
        for l in old {
            self.s.free.extend(l.takes);
        }
        self.s.lines = lines;
        self.s.cur = self.s.cur.min(self.s.lines.len().saturating_sub(1));
        self.status = format!("Script: {} lines", self.s.lines.len());
    }
    fn send(&mut self, ids: Vec<u32>, to: &str) {
        if ids.is_empty() {
            return;
        }
        let j = serde_json::to_string(&ids).unwrap_or_default();
        if to == "daw" {
            mailbox::post("music", "daw_clips", j);
            request_tab("daw");
        } else {
            mailbox::post("music", "bank_insts", j);
            request_tab("music");
        }
    }
    fn export_to(&mut self, dir: std::path::PathBuf) {
        let ids = std::mem::take(&mut self.export_ids);
        let bits = self.prefs.bits;
        let mut csv = String::from("file,character,line,text\n");
        let mut n = 0;
        let mut used = std::collections::HashSet::new();
        for id in ids {
            let li = self.line_of(id);
            let (name, p) = {
                let mut b = bank();
                (b.get(id).map(|s| s.name.clone()).unwrap_or_default(), b.rendered(id))
            };
            let Some(p) = p else { continue };
            let mut f = crate::sfx::slugify(&name);
            let base = f.clone();
            let mut k = 2;
            while !used.insert(f.clone()) {
                f = format!("{base}_{k}");
                k += 1;
            }
            let file = format!("{f}.wav");
            let bytes = if bits == 16 {
                bank::wav(&p)
            } else if bits == 32 {
                bank::wav_f32(&p)
            } else {
                bank::wav24(&p)
            };
            if std::fs::write(dir.join(&file), bytes).is_ok() {
                n += 1;
            }
            let (who, text) =
                li.and_then(|i| self.s.lines.get(i)).map_or((String::new(), String::new()), |l| (l.who.clone(), l.text.clone()));
            let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            csv += &format!("{},{},{},{}\n", q(&file), q(&who), li.map_or(String::new(), |i| (i + 1).to_string()), q(&text));
        }
        let list_failed = if self.prefs.csv { std::fs::write(dir.join("lines.csv"), csv).err() } else { None };
        self.status = format!("Exported {n} WAV file{} ({bits}-bit) to {}", if n == 1 { "" } else { "s" }, dir.display());
        if let Some(e) = list_failed {
            self.status = format!("{}. lines.csv was not saved: {e}", self.status);
            notify(Level::Error, self.status.clone());
        }
    }
}
fn slice(src: &Pcm, a: f32, b: f32) -> Arc<Pcm> {
    let n = src.data.len();
    let i = ((a.max(0.0) * src.rate) as usize).min(n);
    let j = if b > a { ((b * src.rate) as usize).clamp(i, n) } else { n };
    Arc::new(Pcm { data: src.data[i..j].to_vec(), rate: src.rate })
}

fn meter_ui(ui: &mut egui::Ui, m: &Meter, clipped: bool, w: f32) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn(ui, vec2(w, 30.0), Sense::click(), "Level meter");
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, crate::theme::BAR);
    let x = |db: f32| rect.left() + ((db + 60.0) / 60.0).clamp(0.0, 1.0) * rect.width();
    let bar = Rect::from_min_max(pos2(rect.left(), rect.top() + 3.0), pos2(rect.right(), rect.top() + 17.0));
    let pk = fx::a2db(m.peak);
    let rms = fx::a2db(m.rms);
    for (lo, hi, c) in [(-60.0, -18.0, SUCCESS), (-18.0, -6.0, WARNING), (-6.0, 0.0, DANGER)] {
        let e = pk.min(hi);
        if e > lo {
            p.rect_filled(Rect::from_x_y_ranges(x(lo)..=x(e), bar.y_range()), 0.0, c);
        }
    }
    if rms > -60.0 {
        p.rect_filled(Rect::from_x_y_ranges(rect.left()..=x(rms), (bar.bottom() - 4.0)..=bar.bottom()), 0.0, TEXT);
    }
    let hx = x(fx::a2db(m.hold));
    p.line_segment([pos2(hx, bar.top()), pos2(hx, bar.bottom())], Stroke::new(2.0, TEXT));
    for db in [-48.0, -36.0, -24.0, -18.0, -12.0, -6.0, -3.0, 0.0] {
        let xx = x(db);
        p.line_segment([pos2(xx, bar.bottom()), pos2(xx, bar.bottom() + 3.0)], Stroke::new(1.0, TEXT_MUTED));
        p.text(
            pos2(xx, rect.bottom()),
            if db == 0.0 { Align2::RIGHT_BOTTOM } else { Align2::CENTER_BOTTOM },
            format!("{db:.0}"),
            FontId::monospace(crate::theme::text::SMALL),
            TEXT_MUTED,
        );
    }
    if clipped {
        p.rect_stroke(rect, 3.0, Stroke::new(2.0, DANGER), egui::StrokeKind::Inside);
    }
    resp.on_hover_text("Input level in dBFS (bar = peak, thin line = loudness, tick = peak hold). Aim for peaks around -12 to -6. Click to reset the clip warning.")
}
fn level_words(pk_db: f32, clipped: bool) -> (&'static str, Color32) {
    if clipped {
        ("CLIPPING - lower the gain", DANGER)
    } else if pk_db < -60.0 {
        ("No signal: check the mic", TEXT_MUTED)
    } else if pk_db < -30.0 {
        ("Very quiet", WARNING)
    } else if pk_db < -18.0 {
        ("A bit quiet", TEXT_SECONDARY)
    } else if pk_db < -3.0 {
        ("Good level", SUCCESS)
    } else {
        ("Hot - close to clipping", WARNING)
    }
}

impl Studio {
    fn mic_name(&self) -> String {
        self.rec
            .as_ref()
            .map(|r| r.name.clone())
            .or_else(|| self.prefs.device.as_ref().and_then(|d| self.inputs.iter().find(|i| &i.id == d).map(|i| i.name.clone())))
            .unwrap_or_else(|| "System default".into())
    }
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        if !self.listed {
            self.inputs = rec::list_inputs();
            self.listed = true;
        }
        let mut v = self.view;
        let mut pick: Option<Option<String>> = None;
        let mut chan = self.prefs.chan;
        let (cur, nch, rec_view, inputs, dev) = (
            self.mic_name(),
            self.rec.as_ref().map_or(2, |r| r.channels),
            self.view == View::Record,
            self.inputs.clone(),
            self.prefs.device.clone(),
        );
        let secs = self.rec.as_ref().filter(|r| r.recording()).map(|r| r.take_secs()).or_else(|| self.take.map(secs_of)).unwrap_or(0.0);
        let sub = if self.recording() {
            "RECORDING".to_string()
        } else if self.s.lines.is_empty() {
            "Free take".to_string()
        } else {
            format!("LINE {} OF {}", self.s.cur + 1, self.s.lines.len())
        };
        theme::module_bar_slots(
            ui,
            "st_top",
            theme::Slots {
                left: Some(Box::new(|ui| {
                    theme::segmented(
                        ui,
                        &mut v,
                        &[
                            (View::Record, "Record", "Read the line, press the red button, cut clips out of the take"),
                            (View::Clips, "Clips", "Every clip: play, rename, tag, process, send to Arrange"),
                            (View::Bank, "Sound bank", "The project sound bank: edit, trim and split any sound"),
                        ],
                    );
                    if rec_view {
                        ui.add_space(10.0);
                        ui.label(RichText::new("Mic").color(TEXT_MUTED));
                        crate::theme::kit::ComboBox::from_id_salt("st_dev")
                            .width(190.0)
                            .selected_text(cur)
                            .show_ui(ui, |ui| {
                                if crate::theme::kit::selectable_label(ui, dev.is_none(), "System default").clicked() {
                                    pick = Some(None);
                                }
                                for i in &inputs {
                                    if crate::theme::kit::selectable_label(
                                        ui,
                                        dev.as_deref() == Some(&i.id),
                                        format!("{}  ({} ch, {} Hz)", i.name, i.channels, i.rate),
                                    )
                                    .on_hover_text(&i.id)
                                    .clicked()
                                    {
                                        pick = Some(Some(i.id.clone()));
                                    }
                                }
                                if inputs.is_empty() {
                                    ui.weak("No input devices found");
                                }
                            })
                            .response
                            .on_hover_text("The microphone to record from (more mic options in ☰)");
                        if nch > 1 {
                            crate::theme::kit::ComboBox::from_id_salt("st_ch")
                                .width(84.0)
                                .selected_text(if chan == 0 { "All inputs".to_string() } else { format!("Input {chan}") })
                                .show_ui(ui, |ui| {
                                    for c in 0..=nch as usize {
                                        crate::theme::kit::selectable_value(
                                            ui,
                                            &mut chan,
                                            c,
                                            if c == 0 { "Mix all inputs".to_string() } else { format!("Input {c} only") },
                                        );
                                    }
                                })
                                .response
                                .on_hover_text("Interfaces with several inputs: pick the one your mic is plugged into");
                        }
                    }
                })),
                centre: Some(Box::new(|ui| {
                    if rec_view {
                        kit::lcd(ui, &format!("{}:{:04.1}", (secs / 60.0) as u32, secs % 60.0), &sub, kit::LCD_W)
                            .on_hover_text("Length of the take (counts up while recording)");
                    }
                })),
                right: Some(Box::new(|ui| {
                    if theme::primary_button(ui, "export", "Export", "Save clips as WAV files (and a lines.csv for the script)").clicked() {
                        self.export_open = true;
                    }
                    if rec_view {
                        let on = self.rec.is_some();
                        if ui
                            .add_enabled(
                                !self.recording(),
                                crate::theme::kit::Button::new(if on { "Mic on" } else { "Mic off" }).selected(on),
                            )
                            .on_disabled_hover_text("Stop recording first")
                            .on_hover_text(if on {
                                "The microphone is open and the meter listens. Click to stop. It also closes when you leave this module"
                            } else {
                                "Click to open the microphone"
                            })
                            .clicked()
                        {
                            if on {
                                self.rec = None;
                                self.prefs.mic_off = true;
                            } else {
                                self.prefs.mic_off = false;
                                self.rec_err = None;
                                self.open_mic();
                            }
                        }
                    }
                    if self.view != View::Bank
                        && theme::icon_text_button(
                            ui,
                            "effect",
                            "Effects",
                            self.show_fx,
                            "Show / hide the processing chain: noise reduction, EQ, de-ess, loudness ...",
                        )
                        .clicked()
                    {
                        self.show_fx = !self.show_fx;
                    }
                })),
            },
        );
        self.view = v;
        if let Some(d) = pick {
            self.prefs.device = d;
            self.prefs.chan = 0;
            self.open_mic();
        }
        if chan != self.prefs.chan {
            self.prefs.chan = chan;
            if let Some(r) = &self.rec {
                r.set_chan(chan);
            }
        }
    }
    fn more_items(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Microphone");
        if crate::ui::menu::item(ui, "loop", "Look for new microphones").on_hover_text("After plugging one in").clicked() {
            self.inputs = rec::list_inputs();
        }
        if self.rec.is_some() {
            if crate::ui::menu::item_if(ui, !self.recording(), "stop", "Turn the microphone off")
                .on_disabled_hover_text("Stop recording first")
                .on_hover_text("Close the input device until you turn it on or record")
                .clicked()
            {
                self.rec = None;
                self.prefs.mic_off = true;
            }
        } else if crate::ui::menu::item(ui, "record", "Turn the microphone on").clicked() {
            self.prefs.mic_off = false;
            self.open_mic();
        }
        if crate::ui::menu::item_if(ui, !self.recording(), "record", "Record room tone (5 s)")
            .on_disabled_hover_text("Stop recording first")
            .on_hover_text("Stay silent for 5 seconds: Kiln learns your room's noise and the noise reduction removes exactly that")
            .clicked()
        {
            self.arm(RecFor::RoomTone);
            ui.close();
        }
        theme::section(ui, "Recording");
        ui.horizontal(|ui| {
            ui.label("Countdown before recording");
            ui.add(crate::theme::slider(&mut self.prefs.countdown, 0..=5).suffix(" s"));
        });
        ui.horizontal(|ui| {
            ui.label("Keep audio from before you press R");
            if ui.add(crate::theme::slider(&mut self.prefs.preroll, 0.0..=3.0).suffix(" s")).changed() {
                if let Some(r) = &self.rec {
                    r.set_preroll(self.prefs.preroll);
                }
            }
        });
        crate::ui::menu::check(ui, &mut self.prefs.hold, "Hold R to record, release to stop (push-to-talk)");
        crate::ui::menu::check(ui, &mut self.prefs.auto_clip, "Make a processed clip from every take automatically");
        crate::ui::menu::check(ui, &mut self.prefs.auto_next, "Jump to the next script line after a take");
        ui.horizontal(|ui| { ui.label("Extra Arrange recording latency"); ui.add(crate::theme::slider(&mut self.prefs.lat_ms, -50.0..=200.0).suffix(" ms")).on_hover_text("Arrange already lines recordings up using the delays your sound drivers report. If takes recorded there still sit late on the timeline, raise this by the amount they are late (early: lower it)."); });
        theme::section(ui, "Display");
        crate::ui::menu::check(ui, &mut self.prefs.big, "Larger text everywhere in Record");
        crate::ui::menu::check(ui, &mut self.prefs.contrast, "High-contrast script (white on black)");
        ui.horizontal(|ui| {
            ui.label("Script text size");
            ui.add(crate::theme::slider(&mut self.prefs.text, 16.0..=72.0));
        });
    }

    fn script_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Script").size(crate::theme::text::HEADING).strong().color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.s.name)
                        .desired_width(ui.available_width().min(150.0))
                        .hint_text("session name"),
                )
                .on_hover_text("Session name (used for folders and file names)");
            });
        });
        ui.add_space(4.0);
        if let Some(buf) = self.script_edit.as_mut() {
            ui.label(
                RichText::new("One line per take. 'NAME: text' sets the character. Lines starting with # are ignored.")
                    .small()
                    .color(TEXT_MUTED),
            );
            egui::ScrollArea::vertical().id_salt("st_scr_ed").max_height(ui.available_height() - 44.0).show(ui, |ui| {
                ui.add(
                    crate::theme::kit::TextEdit::multiline(buf)
                        .desired_rows(18)
                        .desired_width(f32::INFINITY)
                        .hint_text("BOB: Hello there!\nALICE: Hi Bob.\n…"),
                );
            });
            let mut done = None;
            ui.horizontal(|ui| {
                if crate::theme::primary_button(ui, "", "Use this script", "").clicked() {
                    done = Some(true);
                }
                if theme::quiet_button(ui, "Cancel", "").clicked() {
                    done = Some(false);
                }
            });
            if let Some(ok) = done {
                let t = self.script_edit.take().unwrap_or_default();
                if ok {
                    self.set_script(&t);
                }
            }
            return;
        }
        let edit_text = |s: &Session| {
            s.lines
                .iter()
                .map(|l| if l.who.is_empty() { l.text.clone() } else { format!("{}: {}", l.who, l.text) })
                .collect::<Vec<_>>()
                .join("\n")
        };
        if self.s.lines.is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new("No script yet").size(crate::theme::text::HEADING).color(TEXT));
            ui.add_space(2.0);
            ui.label(RichText::new("Paste lines to name takes after them, or just record.").color(TEXT_SECONDARY));
            ui.add_space(8.0);
            if ui.add(crate::theme::kit::Button::new(RichText::new("Paste a script").strong())).clicked() {
                self.script_edit = Some(String::new());
            }
            if theme::quiet_button(ui, "Load a .txt…", "A text file: one line per take, 'NAME: text' sets the character").clicked() {
                crate::ui::files::pick("st_script", || crate::ui::files::Dialog::new().add_filter("Script", &["txt", "md", "csv", "tsv"]));
            }
            return;
        }
        let done = self.s.lines.iter().filter(|l| !l.takes.is_empty()).count();
        ui.add(crate::theme::look::progress(done as f32 / self.s.lines.len() as f32).desired_height(6.0));
        ui.label(RichText::new(format!("{done} of {} lines recorded", self.s.lines.len())).small().color(TEXT_MUTED));
        let mut pick = None;
        let cur = self.s.cur;
        let recording = self.recording();
        egui::ScrollArea::vertical().id_salt("st_lines").auto_shrink([false, false]).max_height(ui.available_height() - 36.0).show(
            ui,
            |ui| {
                for (i, l) in self.s.lines.iter().enumerate() {
                    let t: String = l.text.chars().take(80).collect();
                    let w = ui.available_width();
                    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(w, 40.0), Sense::click(), "Track");
                    let p = ui.painter();
                    crate::theme::look::row(p, r, crate::theme::look::State::row(i == cur, resp.hovered()));
                    let num = if l.takes.is_empty() { format!("{}", i + 1) } else { "✔".into() };
                    p.text(
                        r.left_center() + vec2(14.0, 0.0),
                        Align2::CENTER_CENTER,
                        num,
                        FontId::monospace(crate::theme::text::SMALL),
                        if l.takes.is_empty() { TEXT_MUTED } else { SUCCESS },
                    );
                    let clip = p.with_clip_rect(r.shrink2(vec2(6.0, 2.0)));
                    clip.text(
                        r.left_top() + vec2(30.0, 12.0),
                        Align2::LEFT_CENTER,
                        if l.who.is_empty() { "—".to_string() } else { l.who.clone() },
                        FontId::new(crate::theme::text::SMALL, crate::theme::semibold()),
                        DECORATION,
                    );
                    if l.takes.len() > 1 {
                        clip.text(
                            r.right_top() + vec2(-8.0, 12.0),
                            Align2::RIGHT_CENTER,
                            format!("{} takes", l.takes.len()),
                            FontId::proportional(crate::theme::text::SMALL),
                            TEXT_MUTED,
                        );
                    }
                    let mut job = egui::text::LayoutJob::simple_singleline(t, FontId::proportional(crate::theme::text::BODY), TEXT);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 40.0);
                    let g = ui.painter().layout_job(job);
                    clip.galley(r.left_top() + vec2(30.0, 28.0 - g.size().y / 2.0), g, TEXT);
                    if resp.clicked() {
                        pick = Some(i);
                    }
                    if i == cur && recording {
                        resp.scroll_to_me(Some(egui::Align::Center));
                    }
                    ui.add_space(2.0);
                }
            },
        );
        ui.horizontal_wrapped(|ui| {
            if theme::quiet_button(ui, "Edit script", "Change, add or remove lines (takes stay with their line)").clicked() {
                self.script_edit = Some(edit_text(&self.s));
            }
            if theme::quiet_button(ui, "Load…", "Load a .txt script").clicked() {
                crate::ui::files::pick("st_script", || crate::ui::files::Dialog::new().add_filter("Script", &["txt", "md", "csv", "tsv"]));
            }
            if theme::quiet_button(ui, "+ Line", "Add one line at the end").clicked() {
                self.s.lines.push(Line { id: self.s.next_id, text: "New line".into(), ..Default::default() });
                self.s.next_id += 1;
                self.s.cur = self.s.lines.len() - 1;
            }
        });
        if let Some(i) = pick {
            self.s.cur = i;
            if let Some(t) = self.s.lines[i].takes.last() {
                self.take = Some(*t);
            }
        }
    }

    fn prompter(&mut self, ui: &mut egui::Ui) {
        let (bg, fg) = if self.prefs.contrast { (crate::theme::BACKGROUND, crate::theme::TEXT) } else { (BACKGROUND, TEXT) };
        egui::Frame::new().fill(bg).corner_radius(8.0).inner_margin(egui::Margin::symmetric(18, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match self.s.lines.get(self.s.cur) {
                Some(l) => {
                    if !l.who.is_empty() {
                        ui.label(RichText::new(&l.who).color(DECORATION).size((self.prefs.text * 0.55).max(13.0)).strong());
                    }
                    ui.label(RichText::new(&l.text).color(fg).size(self.prefs.text));
                    if let Some(n) = self.s.lines.get(self.s.cur + 1) {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "Next:  {}{}",
                                if n.who.is_empty() { String::new() } else { format!("{}: ", n.who) },
                                n.text
                            ))
                            .color(TEXT_MUTED)
                            .size((self.prefs.text * 0.42).max(13.0)),
                        );
                    }
                }
                None => {
                    ui.label(RichText::new("Free recording").color(TEXT_SECONDARY).size((self.prefs.text * 0.7).max(16.0)));
                    ui.label(RichText::new("No line picked, so this is a free take.").color(TEXT_MUTED));
                }
            }
        });
    }

    fn transport(&mut self, ui: &mut egui::Ui) {
        let recording = self.recording();
        let has_lines = !self.s.lines.is_empty();
        let d = 64.0;
        let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), d));
        let c = row.center();
        let rec_r = Rect::from_center_size(c, vec2(d, d));
        let tip =
            if self.prefs.hold { "Hold R to record, release to stop" } else { "R - start / stop recording      Esc - throw the take away" };
        if ui.scope_builder(egui::UiBuilder::new().max_rect(rec_r), |ui| kit::record_button(ui, recording, d, tip)).inner.clicked() {
            if recording {
                self.finish(true);
            } else {
                let w = self.s.lines.get(self.s.cur).map_or(RecFor::Free, |l| RecFor::Line(l.id));
                self.arm(w);
            }
        }
        let bw = 150.0;
        let can = !recording && has_lines;
        let prev = Rect::from_min_size(pos2(c.x - d / 2.0 - 24.0 - bw, c.y - 16.0), vec2(bw, 32.0));
        let next = Rect::from_min_size(pos2(c.x + d / 2.0 + 24.0, c.y - 16.0), vec2(bw, 32.0));
        let nav = |ui: &mut egui::Ui, r: Rect, t: &str| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                crate::theme::enabled_group(ui, can, "Needs a script, and no recording running", |ui| {
                    ui.add_sized(r.size(), crate::theme::kit::Button::new(t).wrap_mode(egui::TextWrapMode::Extend))
                })
                .inner
                .on_disabled_hover_text("Needs a script, and no recording running")
            })
            .inner
        };
        if nav(ui, prev, "◀  Previous line").on_hover_text("Up / P").clicked() {
            self.s.cur = self.s.cur.saturating_sub(1);
            if let Some(t) = self.s.lines[self.s.cur].takes.last() {
                self.take = Some(*t);
            }
        }
        if nav(ui, next, "Next line  ▶").on_hover_text("Down / N").clicked() {
            self.s.cur = (self.s.cur + 1).min(self.s.lines.len() - 1);
            if let Some(t) = self.s.lines[self.s.cur].takes.last() {
                self.take = Some(*t);
            }
        }
        ui.allocate_rect(row, Sense::hover());
        let hint = match (&self.rec, self.count_until) {
            (_, Some(t)) => {
                (format!("Recording in {} …", t.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u32), DECORATION)
            }
            (Some(r), _) if r.recording() => (format!("● Recording  {:.1} s      R stops, Esc throws it away", r.take_secs()), DANGER),
            _ => (if self.prefs.hold { "Hold R to record" } else { "Press R or the red button to record" }.to_string(), TEXT_MUTED),
        };
        ui.vertical_centered(|ui| ui.label(RichText::new(hint.0).color(hint.1)));
    }

    fn input_strip(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new().fill(crate::theme::BAR).corner_radius(8.0).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| { ui.set_width(ui.available_width());
            let clipped = self.rec.as_ref().is_some_and(|r| r.sh.clipped.load(std::sync::atomic::Ordering::Relaxed));
            let pk = fx::a2db(self.meter.hold); let (w, c) = if self.rec.is_none() { ("Mic closed", TEXT_MUTED) } else { level_words(pk, clipped) };
            if meter_ui(ui, &self.meter, clipped, ui.available_width()).clicked() { if let Some(r) = &self.rec { r.sh.clipped.store(false, std::sync::atomic::Ordering::Relaxed); } }
            theme::bar(ui, "st_meter", theme::size::CONTROL, theme::Slots { left: Some(Box::new(|ui| { ui.label(RichText::new(w).color(c).strong()).on_hover_text(format!("Peak {:.0} dBFS", pk.max(-99.0))); })), centre: None, right: Some(Box::new(|ui| { ui.spacing_mut().slider_width = 100.0;
                    let learned = self.s.noise.len() == fx::BINS;
                    if ui.add_enabled(!self.recording(), crate::theme::kit::Button::new(RichText::new(if learned { "Room tone ✔" } else { "Learn room tone" }).color(if learned { SUCCESS } else { TEXT })).min_size(vec2(0.0, crate::theme::size::CONTROL))).on_disabled_hover_text("Stop recording first").on_hover_text(if learned { "Room tone learned: noise reduction removes exactly your room's noise. Click to record it again (5 s of silence)." } else { "Stay silent for 5 seconds: Kiln learns your room's noise so noise reduction can remove it" }).clicked() { self.arm(RecFor::RoomTone); }
                    if ui.add(crate::theme::slider(&mut self.prefs.gain_db, -24.0..=24.0).suffix(" dB").step_by(0.5)).on_hover_text("Digital input gain. Prefer setting the gain on your interface; use this to fine-tune.").changed() { if let Some(r) = &self.rec { r.set_gain_db(self.prefs.gain_db); } }
                    ui.label(RichText::new("Gain").color(TEXT_MUTED));
            })) });
            if let Some(e) = &self.rec_err { ui.colored_label(DANGER, "The microphone is not working. Pick another at the top, or close other programs using it.");
                crate::theme::details(ui, "mic", e); }
        });
    }

    fn take_area(&mut self, ui: &mut egui::Ui) {
        let li = self.s.cur;
        let takes: Vec<u32> = if let Some(l) = self.s.lines.get(li) { l.takes.clone() } else { self.s.free.clone() };
        let recording = self.recording();
        ui.horizontal(|ui| {
            let playing = self.playhead().is_some();
            if crate::theme::enabled_group(ui, !recording, "Stop the recording first", |ui| {
                kit::play_button(ui, playing, crate::theme::size::CONTROL, "Space - play the selection, the picked clip or the take")
            })
            .inner
            .clicked()
            {
                self.play_toggle();
            }
            ui.label(RichText::new("Takes").size(crate::theme::text::BODY).strong().color(TEXT));
            let mut star = None;
            for (k, t) in takes.iter().enumerate() {
                let (st, name) = bank().get(*t).map_or((false, String::new()), |s| (s.star, s.name.clone()));
                let r = ui
                    .add(
                        crate::theme::kit::Button::selectable(
                            self.take == Some(*t),
                            format!("{}Take {}  {:.1}s", if st { "★ " } else { "" }, k + 1, secs_of(*t)),
                        )
                        .min_size(vec2(0.0, crate::theme::size::CONTROL)),
                    )
                    .on_hover_text(format!("{name}\nclick: open   right-click: star / delete"));
                if r.clicked() {
                    self.take = Some(*t);
                }
                crate::ui::menu::right_click(&r, |ui| {
                    if crate::ui::menu::item(ui, "star", if st { "Unstar" } else { "Star as best take  S" }).clicked() {
                        star = Some(*t);
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "delete", "Delete take").clicked() {
                        self.confirm_del = Some(vec![*t]);
                        ui.close();
                    }
                });
            }
            if let Some(t) = star {
                if let Some(s) = bank().get_mut(t) {
                    s.star = !s.star;
                }
            }
            if takes.is_empty() {
                ui.label(
                    RichText::new(if self.s.lines.get(li).is_some() { "none for this line yet" } else { "none yet" }).color(TEXT_MUTED),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::theme::kit::switch(
                    ui,
                    &mut self.bypass,
                    "Bypass FX",
                    "B - listen to the raw recording instead of the processed clip (A/B)",
                );
            });
        });
        ui.add_space(4.0);
        if let Some(r) = self.rec.as_ref().filter(|r| r.recording()) {
            let tail = r.tail((r.rate as usize) * 8);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 170.0), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect_filled(rect, 6.0, crate::theme::BAR);
            let w = rect.width() as usize;
            let per = (r.rate as usize * 8 / w.max(1)).max(1);
            let off = (r.rate as usize * 8).saturating_sub(tail.len());
            let hh = rect.height() * 0.45;
            for i in 0..w {
                let a = (i * per).saturating_sub(off);
                let b = ((i + 1) * per).saturating_sub(off);
                if b <= a || a >= tail.len() {
                    continue;
                }
                let (lo, hi) = tail[a..b.min(tail.len())].iter().fold((0f32, 0f32), |(l, h), v| (l.min(*v), h.max(*v)));
                let x = rect.left() + i as f32;
                p.line_segment(
                    [pos2(x, rect.center().y - hi * hh), pos2(x, rect.center().y - lo * hh + 0.5)],
                    Stroke::new(1.0, if hi > 0.99 || lo < -0.99 { DANGER } else { DANGER.gamma_multiply(0.7) }),
                );
            }
            p.text(rect.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, "RECORDING", FontId::proportional(crate::theme::text::BODY), DANGER);
            ui.ctx().request_repaint();
            return;
        }
        let Some(take) = self.take else {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 170.0), Sense::hover());
            ui.painter().rect_filled(rect, 6.0, crate::theme::BAR);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Drag on the waveform to make a clip.",
                FontId::proportional(crate::theme::text::BODY),
                TEXT_MUTED,
            );
            return;
        };
        let Some(m) = self.mip(take) else {
            crate::theme::note(ui, crate::theme::Tone::Teal, "This take has no audio (missing source)");
            return;
        };
        let regions: Vec<wave::Region> = self
            .clips_of(take)
            .into_iter()
            .map(|(id, a, b, name, star)| wave::Region {
                id,
                a,
                b,
                name: format!("{}{name}", if star { "★ " } else { "" }),
                sel: self.sel.contains(&id),
                color: crate::sfx::ui::sound_color(id),
            })
            .collect();
        let ph = self.playhead();
        let h = (ui.available_height() - 80.0).clamp(150.0, 440.0);
        let out = wave::show(ui, &mut self.wave, &m, (take, m.pcm.data.len()), &regions, ph, h);
        if ph.is_some() {
            ui.ctx().request_repaint();
        }
        if let Some((id, ctrl)) = out.pick {
            if ctrl {
                if !self.sel.remove(&id) {
                    self.sel.insert(id);
                }
            } else {
                self.sel.clear();
                self.sel.insert(id);
            }
            self.focus = Some(id);
            self.chain_for = ChainFor::Clip;
        } else if out.changed_sel && self.wave.sel.is_none() {
            self.focus = None;
        }
        if let Some(id) = out.play_region {
            self.play_sound(id);
        }
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            let has_sel = self.wave.sel_sorted().is_some();
            if ui
                .add_enabled(has_sel, crate::theme::kit::Button::new(RichText::new("✂  Make clip from selection").strong()))
                .on_disabled_hover_text("Drag over the waveform to select a part first")
                .on_hover_text("Enter - drag across the waveform first")
                .clicked()
            {
                if let Some((a, b)) = self.wave.sel_sorted() {
                    self.make_clip(take, a, b);
                    self.wave.sel = None;
                }
            }
            if theme::quiet_button(ui, "Whole take as clip", "").clicked() {
                self.make_clip(take, 0.0, 0.0);
            }
            if theme::quiet_button(ui, "Split at pauses", "A - one clip per phrase (cut at the silences)").clicked() {
                self.auto_split(take);
            }
            crate::ui::menu::more(ui, "More take actions", |ui| {
                if crate::ui::menu::item_if(ui, has_sel, "select", "Learn noise from the selection")
                    .on_disabled_hover_text("Drag over the waveform to select a part first")
                    .on_hover_text("Select a stretch with only room noise (no voice) first")
                    .clicked()
                {
                    if let (Some((a, b)), Some(src)) = (self.wave.sel_sorted(), bank().source(take)) {
                        self.s.noise = fx::noise_profile(&slice(&src, a, b).data);
                        self.status = "Noise profile learned from the selection".into();
                    }
                    ui.close();
                }
                if crate::ui::menu::item(ui, "fit", "Zoom to fit").clicked() {
                    self.wave.fit(m.secs());
                    ui.close();
                }
                if crate::ui::menu::item(ui, "delete", "Delete this take").clicked() {
                    self.confirm_del = Some(vec![take]);
                    ui.close();
                }
            });
            let n = self.clips_of(take).len();
            let info = match self.wave.sel_sorted() {
                Some((a, b)) => format!("selection {a:.2} – {b:.2} s"),
                None if n > 0 => format!("{n} clip{} from this take", if n == 1 { "" } else { "s" }),
                None => "Drag across the waveform to pick a part".into(),
            };
            ui.label(RichText::new(info).small().color(TEXT_MUTED));
        });
    }

    fn chain_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Effects").size(crate::theme::text::HEADING).strong().color(TEXT));
        ui.add_space(4.0);
        if self.focus.is_some() {
            theme::segmented(
                ui,
                &mut self.chain_for,
                &[
                    (ChainFor::Session, "New clips", "The chain every new clip of this session gets"),
                    (ChainFor::Clip, "Picked clip", "Edit the chain of the picked clip"),
                ],
            );
        } else {
            ui.label(RichText::new("For new clips").small().color(TEXT_MUTED));
        }
        ui.add_space(4.0);
        if self.chain_for == ChainFor::Clip && self.focus.is_none() {
            self.chain_for = ChainFor::Session;
        }
        let mut chain = match (self.chain_for, self.focus) {
            (ChainFor::Clip, Some(id)) => bank().get(id).map(|s| s.edit.fx.clone()).unwrap_or_default(),
            _ => self.s.chain.clone(),
        };
        let before = chain.clone();
        ui.horizontal_wrapped(|ui| {
            crate::theme::kit::menu_button(ui, "Preset…", |ui| {
                for (n, d, c) in fx::presets() {
                    if crate::ui::menu::item(ui, "", &n).on_hover_text(d).clicked() {
                        chain = c;
                        ui.close();
                    }
                }
            });
            crate::theme::kit::menu_button(ui, "+ Effect", |ui| {
                for k in FxKind::ALL {
                    if crate::ui::menu::item(ui, "", &k.label()).on_hover_text(k.help()).clicked() {
                        chain.push(Fx::new(k));
                        ui.close();
                    }
                }
            });
            if crate::theme::small(ui, "Clear").clicked() {
                chain.clear();
            }
        });
        let has_room = self.s.noise.len() == fx::BINS;
        let mut act: Option<(usize, i32)> = None;
        let mut learn = None;
        egui::ScrollArea::vertical().id_salt("st_chain").max_height((ui.available_height() - 210.0).max(160.0)).show(ui, |ui| {
            for (i, f) in chain.iter_mut().enumerate() {
                egui::Frame::new().fill(if f.on { crate::theme::BAR } else { BACKGROUND }).corner_radius(4.0).inner_margin(6.0).show(
                    ui,
                    |ui| {
                        ui.set_width(ui.available_width());
                        let w = ui.available_width();
                        ui.horizontal(|ui| {
                            crate::forge_ui::toggle(ui, &mut f.on, "", "On / off");
                            kit::label_w(
                                ui,
                                (w - 150.0).max(40.0),
                                RichText::new(f.kind.label()).strong().color(if f.on { TEXT } else { TEXT_MUTED }),
                            )
                            .on_hover_text(f.kind.help());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::theme::icon_btn(ui, "close", "").on_hover_text("Remove").clicked() {
                                    act = Some((i, 0));
                                }
                                if crate::theme::icon_btn(ui, "down", "").on_hover_text("Move down").clicked() {
                                    act = Some((i, 1));
                                }
                                if crate::theme::icon_btn(ui, "up", "").on_hover_text("Move up").clicked() {
                                    act = Some((i, -1));
                                }
                            });
                        });
                        if f.on {
                            f.fix();
                            for (k, p) in f.kind.params().iter().enumerate() {
                                ui.horizontal(|ui| {
                                    kit::label_w(ui, 86.0, RichText::new(p.name).small().color(TEXT_SECONDARY));
                                    ui.spacing_mut().slider_width = ui.available_width();
                                    ui.add(crate::theme::slider(&mut f.p[k], p.min..=p.max).suffix(if p.unit.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" {}", p.unit)
                                    }));
                                });
                            }
                            if f.kind == FxKind::Denoise {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(if !f.profile.is_empty() {
                                            "profile: learned"
                                        } else if has_room {
                                            "profile: room tone"
                                        } else {
                                            "profile: auto-guess"
                                        })
                                        .small()
                                        .color(TEXT_MUTED),
                                    );
                                    if crate::theme::small(ui, "Learn from selection").clicked() {
                                        learn = Some(i);
                                    }
                                    if !f.profile.is_empty() && crate::theme::small(ui, crate::theme::danger("Forget")).clicked() {
                                        f.profile.clear();
                                    }
                                });
                            }
                        }
                    },
                );
            }
            if chain.is_empty() {
                crate::theme::empty_note(ui, "star", "No processing - clips stay raw", "");
            }
        });
        if let Some(i) = learn {
            if let (Some(t), Some((a, b))) = (self.take, self.wave.sel_sorted()) {
                if let Some(src) = bank().source(t) {
                    chain[i].profile = fx::noise_profile(&slice(&src, a, b).data);
                }
            } else {
                self.status = "Select a stretch of pure room noise in the take first".into();
            }
        }
        if let Some((i, d)) = act {
            if d == 0 {
                chain.remove(i);
            } else {
                let j = i as i32 + d;
                if j >= 0 && (j as usize) < chain.len() {
                    chain.swap(i, j as usize);
                }
            }
        }
        if chain != before {
            match (self.chain_for, self.focus) {
                (ChainFor::Clip, Some(id)) => {
                    if let Some(s) = bank().get_mut(id) {
                        s.edit.fx = chain.clone();
                    }
                }
                _ => self.s.chain = chain.clone(),
            }
        }
        ui.separator();
        let n = self.sel.len();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(n > 0, crate::theme::kit::Button::new(format!("Apply this chain to {n} selected")))
                .on_disabled_hover_text("Select clips first")
                .on_hover_text("Replaces the processing of every selected clip")
                .clicked()
            {
                let c = if self.chain_for == ChainFor::Session { self.new_chain() } else { chain.clone() };
                let mut b = bank();
                for id in &self.sel {
                    if let Some(s) = b.get_mut(*id) {
                        s.edit.fx = c.clone();
                    }
                }
                drop(b);
                self.status = format!("Processed {n} clips");
            }
            if crate::theme::btn(ui, "Apply to every clip of this session").clicked() {
                let root = self.folder_root();
                let c = if self.chain_for == ChainFor::Session { self.new_chain() } else { chain.clone() };
                let mut b = bank();
                let mut k = 0;
                for s in b.sounds.iter_mut() {
                    if has_tag(s, "clip") && s.folder.starts_with(&root) {
                        s.edit.fx = c.clone();
                        k += 1;
                    }
                }
                b.rev += 1;
                drop(b);
                self.status = format!("Processed {k} clips");
            }
        });
        if let Some(id) = self.focus {
            if let Some(st) = self.stats_of(id) {
                ui.separator();
                let name = bank().get(id).map(|s| s.name.clone()).unwrap_or_default();
                ui.label(RichText::new(format!("LEVELS - {name}")).strong());
                egui::Grid::new("st_stats").num_columns(2).show(ui, |ui| {
                    ui.label("Length");
                    ui.monospace(format!("{:.2} s", st.secs));
                    ui.end_row();
                    ui.label("Loudness");
                    ui.monospace(format!("{:.1} LUFS", st.lufs));
                    ui.end_row();
                    ui.label("Peak");
                    ui.label(RichText::new(format!("{:.1} dBFS", st.peak_db)).monospace().color(if st.peak_db > -0.5 {
                        DANGER
                    } else {
                        TEXT
                    }));
                    ui.end_row();
                    ui.label("Noise floor");
                    ui.label(RichText::new(format!("{:.0} dB", st.floor_db)).monospace().color(if st.floor_db > -50.0 {
                        WARNING
                    } else {
                        TEXT
                    }));
                    ui.end_row();
                    if st.clipped > 0 {
                        ui.label("Clipped");
                        ui.colored_label(DANGER, format!("{} samples", st.clipped));
                        ui.end_row();
                    }
                });
                if st.floor_db > -50.0 {
                    ui.label(RichText::new("Noisy: add / raise Noise reduction or record room tone").small().color(WARNING));
                }
            }
        }
    }

    fn fx_panel(&mut self, ui: &mut egui::Ui, id: &str) {
        let w = kit::side_w(ui, 0.3, 310.0, 400.0);
        let max = (ui.available_width() * 0.36).max(310.0);
        egui::Panel::right(egui::Id::unique(id)).default_size(w).size_range(290.0..=max).frame(crate::theme::card()).show(ui, |ui| {
            crate::theme::fixed_panel(ui, |ui| {
                egui::ScrollArea::vertical().id_salt((id, "scroll")).show(ui, |ui| self.chain_panel(ui));
            })
        });
    }
    fn record_view(&mut self, ui: &mut egui::Ui) {
        let w = kit::side_w(ui, 0.2, 230.0, 320.0);
        let max = (ui.available_width() * 0.3).max(230.0);
        egui::Panel::left("st_script")
            .default_size(w)
            .size_range(210.0..=max)
            .frame(crate::theme::card())
            .show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.script_panel(ui)));
        if self.show_fx {
            self.fx_panel(ui, "st_chain");
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(DOCK).inner_margin(egui::Margin::symmetric(16, 12))).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("st_center").auto_shrink([false, false]).show(ui, |ui| {
                self.prompter(ui);
                ui.add_space(14.0);
                self.transport(ui);
                ui.add_space(10.0);
                self.input_strip(ui);
                ui.add_space(12.0);
                self.take_area(ui);
            });
            if let Some(t) = self.count_until {
                let r = ui.max_rect();
                let left = t.saturating_duration_since(Instant::now()).as_secs_f32().ceil();
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("{left}"),
                    FontId::proportional(140.0),
                    DECORATION.gamma_multiply(0.8),
                );
                ui.ctx().request_repaint();
            }
        });
    }

    fn clips_view(&mut self, ui: &mut egui::Ui) {
        let ids = self.studio_sounds();
        let folders = bank().folders();
        let w = kit::side_w(ui, 0.16, 190.0, 260.0);
        egui::Panel::left("st_folders").default_size(w).size_range(160.0..=330.0).frame(crate::theme::card()).show(ui, |ui| {
            crate::theme::fixed_panel(ui, |ui| {
                ui.label(RichText::new("Folders").size(crate::theme::text::HEADING).strong().color(TEXT));
                ui.add_space(4.0);
                if crate::theme::kit::selectable_label(ui, self.folder.is_none(), "All clips").clicked() {
                    self.folder = None;
                }
                egui::ScrollArea::vertical().id_salt("st_fold").max_height(ui.available_height() - 40.0).show(ui, |ui| {
                    for f in &folders {
                        let depth = f.matches('/').count();
                        let leaf = f.rsplit('/').next().unwrap_or(f);
                        if crate::theme::kit::selectable_label(
                            ui,
                            self.folder.as_deref() == Some(f),
                            format!("{}{leaf}", "   ".repeat(depth)),
                        )
                        .on_hover_text(f)
                        .clicked()
                        {
                            self.folder = Some(f.clone());
                        }
                    }
                });
                ui.separator();
                crate::forge_ui::toggle(
                    ui,
                    &mut self.all_sounds,
                    "Show every bank sound",
                    "Not only clips: takes, room tone, sounds from other modules",
                );
            })
        });
        if self.show_fx {
            self.fx_panel(ui, "st_chain2");
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(DOCK).inner_margin(egui::Margin::symmetric(12, 10))).show(ui, |ui| {
            let sel: Vec<u32> = self.sel.iter().copied().collect(); let n = sel.len();
            ui.horizontal(|ui| { ui.add(crate::theme::kit::TextEdit::search(&mut self.filter, "Search name, tag or line text").desired_width(240.0));
                ui.label(RichText::new(format!("{} clips", ids.len())).color(TEXT_MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if n > 0 && theme::quiet_button(ui, "Select none", "").clicked() { self.sel.clear(); } if theme::quiet_button(ui, "Select all", "").clicked() { self.sel = ids.iter().copied().collect(); } });
            });
            ui.add_space(4.0);
            egui::Frame::new().fill(crate::theme::BAR).corner_radius(8.0).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| { ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    if n == 0 { ui.label(RichText::new("Click a clip to pick it; Ctrl or Shift click picks several. Export is at the top right.").color(TEXT_MUTED)); return; }
                    ui.label(RichText::new(format!("{n} selected")).strong().color(TEXT)); ui.add_space(6.0);
                    if crate::theme::btn(ui, "Send to Arrange").on_hover_text("Drop them as audio clips on an Arrange track at the playhead").clicked() { self.send(sel.clone(), "daw"); }
                    if crate::theme::btn(ui, "Make instruments").on_hover_text("One sample instrument per clip, for Compose and Arrange").clicked() { self.send(sel.clone(), "tracker"); }
                    if crate::theme::btn(ui, "Normalize to -16 LUFS").on_hover_text("Adds loudness normalisation to each selected clip").clicked() { let mut b = bank(); for id in &sel { if let Some(s) = b.get_mut(*id) { s.edit.fx.retain(|f| !matches!(f.kind, FxKind::NormLoud | FxKind::NormPeak)); s.edit.fx.push(Fx::new(FxKind::NormLoud)); } } }
                    crate::theme::kit::menu_button(ui, "Rename, move, tag ▾", |ui| { ui.set_min_width(300.0);
                        theme::section(ui, "Rename by pattern");
                        ui.horizontal(|ui| { ui.add(crate::theme::kit::TextEdit::singleline(&mut self.tpl).desired_width(170.0)).on_hover_text("{who} {line} {n} {take} {session} {text}");
                            if crate::theme::btn(ui, "Rename").on_hover_text("Tokens: {who} character, {line} line number, {n} running number, {take}, {session}, {text} first words").clicked() {
                                let tpl = self.tpl.clone(); for (k, id) in sel.iter().enumerate() { let li = self.line_of(*id); let (who, text) = li.and_then(|i| self.s.lines.get(i)).map_or((String::new(), String::new()), |l| (l.who.clone(), l.text.clone()));
                                    let nm = fill(&tpl, &who, li, k + 1, 1, &self.s.name, &text); if let Some(s) = bank().get_mut(*id) { s.name = nm; } } } });
                        theme::section(ui, "Move to folder");
                        ui.horizontal(|ui| { ui.add(crate::theme::kit::TextEdit::singleline(&mut self.folder_buf).hint_text("folder/sub").desired_width(170.0));
                            if crate::theme::btn(ui, "Move").clicked() { let f = self.folder_buf.trim().trim_matches('/').to_string(); let mut b = bank(); for id in &sel { if let Some(s) = b.get_mut(*id) { s.folder = f.clone(); } } } });
                        theme::section(ui, "Tag");
                        ui.horizontal(|ui| { ui.add(crate::theme::kit::TextEdit::singleline(&mut self.tag_buf).hint_text("tag").desired_width(120.0));
                            if crate::theme::btn(ui, "Add").clicked() { let t = self.tag_buf.trim().to_string(); if !t.is_empty() { let mut b = bank(); for id in &sel { if let Some(s) = b.get_mut(*id) { if !s.tags.contains(&t) { s.tags.push(t.clone()); } } } } }
                            if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove").color(crate::theme::DANGER)).clicked() { let t = self.tag_buf.trim().to_string(); let mut b = bank(); for id in &sel { if let Some(s) = b.get_mut(*id) { s.tags.retain(|x| *x != t); } } } });
                    });
                    if crate::theme::btn_any(ui, RichText::new("Delete").color(DANGER)).on_hover_text("Delete").clicked() { self.confirm_del = Some(sel.clone()); }
                });
            });
            ui.add_space(6.0);
            if self.renaming.is_none() && crate::theme::rename_key(ui.ctx()) { if let Some(id) = self.focus.filter(|f| ids.contains(f)) { self.renaming = bank().get(id).map(|s| (id, s.name.clone(), true)); } }
            let rows: Vec<(u32, String, bool, String, Vec<String>, String)> = { let b = bank(); ids.iter().filter_map(|id| b.get(*id).map(|s| (s.id, s.name.clone(), s.star, s.folder.clone(), s.tags.clone(), s.origin.clone()))).collect() };
            let mut click = None; let mut play = None; let mut star = None; let mut renamed = false;
            egui::ScrollArea::vertical().id_salt("st_rows").auto_shrink([false, false]).show_rows(ui, 28.0, rows.len(), |ui, range| {
                for (id, name, st, folder, tags, origin) in &rows[range] {
                    let on = self.sel.contains(id); let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 28.0), Sense::click(), "Take");
                    crate::theme::look::row(ui.painter(), r, crate::theme::look::State::row(on, resp.hovered()));
                    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(6.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    if crate::theme::icon_btn(&mut row, "play", "").on_hover_text("play").clicked() { play = Some(*id); }
                    if row.add(crate::theme::kit::Button::new(RichText::new(if *st { "★" } else { "☆" }).color(if *st { DECORATION } else { TEXT_MUTED })).frame(false)).on_hover_text("star / favourite").clicked() { star = Some(*id); }
                    match self.renaming.as_mut().filter(|r| r.0 == *id) {
                        Some((_, text, first)) => {
                            let field = row.add(crate::theme::kit::TextEdit::singleline(text).desired_width(250.0));
                            if *first { field.request_focus(); *first = false; }
                            else if field.lost_focus() { let keep = !row.input(|i| i.key_pressed(egui::Key::Escape)) && !text.trim().is_empty(); if keep { let name = text.trim().to_string(); if let Some(s) = bank().get_mut(*id) { s.name = name; } } renamed = true; }
                        }
                        None => { kit::label_w(&mut row, 260.0, RichText::new(name).color(TEXT)); }
                    }
                    row.label(RichText::new(format!("{:.2} s", secs_of(*id))).monospace().color(TEXT_SECONDARY));
                    row.label(RichText::new(folder).small().color(TEXT_MUTED)); for t in tags { row.label(RichText::new(format!("#{t}")).small().color(INFO)); }
                    if !origin.is_empty() { row.label(RichText::new(format!("from {origin}")).small().color(TEXT_MUTED)); }
                    if resp.clicked() { click = Some((*id, ui.input(|i| i.modifiers))); }
                    if resp.double_clicked() { play = Some(*id); }
                }
            });
            if renamed { self.renaming = None; }
            if rows.is_empty() { ui.label(RichText::new("No clips yet - record in Record, or tick 'Show every bank sound'.").color(TEXT_MUTED)); }
            if let Some(id) = play { self.play_sound(id); }
            if let Some(id) = star { if let Some(s) = bank().get_mut(id) { s.star = !s.star; } }
            if let Some((id, m)) = click { if m.shift { if let (Some(f), Some(b)) = (self.focus.and_then(|f| ids.iter().position(|x| *x == f)), ids.iter().position(|x| *x == id)) { for x in &ids[f.min(b)..=f.max(b)] { self.sel.insert(*x); } } }
                else if m.command || m.ctrl { if !self.sel.remove(&id) { self.sel.insert(id); } } else { self.sel.clear(); self.sel.insert(id); }
                self.focus = Some(id); self.chain_for = ChainFor::Clip; }
        });
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        if !self.export_open {
            return;
        }
        let session: Vec<u32> = {
            let root = self.folder_root();
            let b = bank();
            b.sounds
                .iter()
                .filter(|s| has_tag(s, "clip") && (s.folder == root || s.folder.starts_with(&format!("{root}/"))))
                .map(|s| s.id)
                .collect()
        };
        let every: Vec<u32> = bank().sounds.iter().filter(|s| has_tag(s, "clip")).map(|s| s.id).collect();
        if self.export_scope == 0 && self.sel.is_empty() {
            self.export_scope = 1;
        }
        let mut go = false;
        let mut close = false;
        let m = window::Modal::new(egui::Id::unique("st_export_modal")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new("Export clips").size(crate::theme::text::HEADING).strong().color(TEXT));
            ui.add_space(8.0);
            theme::section(ui, "Which clips");
            crate::theme::enabled_group(ui, !self.sel.is_empty(), "Pick a line first", |ui| {
                crate::theme::kit::radio_value(ui, &mut self.export_scope, 0, format!("The selected clips ({})", self.sel.len()))
            });
            crate::theme::kit::radio_value(ui, &mut self.export_scope, 1, format!("Every clip of this session ({})", session.len()));
            crate::theme::kit::radio_value(ui, &mut self.export_scope, 2, format!("Every clip of the project ({})", every.len()));
            theme::section(ui, "Format");
            ui.horizontal(|ui| {
                ui.label("WAV bit depth");
                for b in [16u32, 24, 32] {
                    crate::theme::kit::selectable_value(ui, &mut self.prefs.bits, b, format!("{b}{}", if b == 32 { " float" } else { "" }));
                }
            });
            crate::forge_ui::toggle(ui, &mut self.prefs.csv, "Also write lines.csv (file, character, line, text)", "");
            ui.label(
                RichText::new("Files are named after the clips (rename them in Clips). The effects of each clip are applied.")
                    .small()
                    .color(TEXT_MUTED),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let n = match self.export_scope {
                        0 => self.sel.len(),
                        1 => session.len(),
                        _ => every.len(),
                    };
                    if crate::theme::enabled_group(ui, n > 0, "There is nothing to export yet", |ui| {
                        theme::primary_button(
                            ui,
                            "export",
                            &format!("Export {n} WAV file{}…", if n == 1 { "" } else { "s" }),
                            "Pick a folder",
                        )
                    })
                    .inner
                    .clicked()
                    {
                        go = true;
                    }
                    if theme::quiet_button(ui, "Cancel", "").clicked() {
                        close = true;
                    }
                });
            });
        });
        if m.should_close() {
            close = true;
        }
        if go {
            self.export_ids = match self.export_scope {
                0 => self.sel.iter().copied().collect(),
                1 => session,
                _ => every,
            };
            crate::ui::files::export_folder("st_export", || crate::ui::files::Dialog::new().set_title("Export clips to this folder"));
            close = true;
        }
        if close {
            self.export_open = false;
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if !ctx.egui_wants_keyboard_input() && self.script_edit.is_none() && self.confirm_del.is_none() {
            let (undo, redo) = ctx.input_mut(|i| {
                let redo = i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z)
                    || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y);
                (i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z), redo)
            });
            if redo {
                self.travel(true);
                return;
            }
            if undo {
                self.travel(false);
                return;
            }
        }
        if ctx.egui_wants_keyboard_input()
            || self.view == View::Bank
            || self.script_edit.is_some()
            || self.export_open
            || self.confirm_del.is_some()
        {
            return;
        }
        let (r_press, r_rel) = ctx.input(|i| (i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::R, pressed: true, repeat: false, modifiers, .. } if !modifiers.command)), i.key_released(egui::Key::R)));
        let line = self.s.lines.get(self.s.cur).map_or(RecFor::Free, |l| RecFor::Line(l.id));
        if self.view == View::Record {
            if self.prefs.hold {
                if r_press && !self.recording() {
                    self.r_down = true;
                    self.arm(line);
                }
                if r_rel && self.r_down {
                    self.r_down = false;
                    self.finish(true);
                }
            } else if r_press {
                if self.recording() {
                    self.finish(true);
                } else {
                    self.arm(line);
                }
            }
            if self.recording() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.finish(false);
            }
            if self.recording() {
                return;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::N)) && !self.s.lines.is_empty() {
                self.s.cur = (self.s.cur + 1).min(self.s.lines.len() - 1);
                if let Some(t) = self.s.lines[self.s.cur].takes.last() {
                    self.take = Some(*t);
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::P)) && !self.s.lines.is_empty() {
                self.s.cur = self.s.cur.saturating_sub(1);
                if let Some(t) = self.s.lines[self.s.cur].takes.last() {
                    self.take = Some(*t);
                }
            }
            if let Some(t) = self.take {
                if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Some((a, b)) = self.wave.sel_sorted() {
                        self.make_clip(t, a, b);
                        self.wave.sel = None;
                    }
                }
                if ctx.input(|i| i.key_pressed(egui::Key::A) && !i.modifiers.command) {
                    self.auto_split(t);
                }
                if ctx.input(|i| i.key_pressed(egui::Key::S) && !i.modifiers.command) {
                    if let Some(s) = bank().get_mut(t) {
                        s.star = !s.star;
                    }
                }
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.play_toggle();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::B)) {
            self.bypass = !self.bypass;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !self.sel.is_empty() {
            self.confirm_del = Some(self.sel.iter().copied().collect());
        }
    }
    fn confirm(&mut self, ctx: &egui::Context) {
        let Some(ids) = self.confirm_del.clone() else { return };
        let mut close = None;
        window::Window::new("Delete sounds?").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(
            ctx,
            |ui| {
                ui.label(format!(
                    "Delete {} sound{} from the project? Clips cut from a deleted take keep working.",
                    ids.len(),
                    if ids.len() == 1 { "" } else { "s" }
                ));
                ui.horizontal(|ui| {
                    if crate::theme::btn_any(ui, RichText::new("Delete").color(DANGER)).clicked() {
                        close = Some(true);
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() {
                        close = Some(false);
                    }
                });
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = Some(false);
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    close = Some(true);
                }
            },
        );
        if let Some(ok) = close {
            self.confirm_del = None;
            if ok {
                self.delete(&ids);
            }
        }
    }
}

impl Tab for Studio {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.travel(redo);
        true
    }
    fn forge_files(&mut self, _stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        let chosen: Vec<u32> = {
            let root = self.folder_root();
            let b = bank();
            b.sounds
                .iter()
                .filter(|s| has_tag(s, "clip") && (s.folder == root || s.folder.starts_with(&format!("{root}/"))))
                .map(|s| s.id)
                .collect()
        };
        let mut used = std::collections::HashSet::new();
        let mut out = vec![];
        for id in chosen {
            let (name, pcm) = {
                let mut b = bank();
                (b.get(id).map(|s| s.name.clone()).unwrap_or_default(), b.rendered(id))
            };
            let Some(pcm) = pcm else { continue };
            let base = crate::sfx::slugify(&name);
            let mut file = format!("{base}.wav");
            let mut k = 2;
            while !used.insert(file.clone()) {
                file = format!("{base}_{k}.wav");
                k += 1;
            }
            out.push(crate::auto_export::ForgeFile::later("voice", file, move || bank::wav(&pcm)));
        }
        out
    }
    fn on_hide(&mut self, _ctx: &egui::Context) {
        if self.rec.as_ref().is_some_and(|r| r.recording()) {
            self.finish(true);
        }
        self.count_until = None;
        self.rec_for = None;
        self.rec = None;
        crate::sfx::play::stop();
        self.play_tag += 1;
        self.remember();
        self.hist.rebase = true;
    }
    fn id(&self) -> &'static str {
        "studio"
    }
    fn help(&self) -> &'static str {
        "R - record / stop (or hold R in push-to-talk mode)      Esc - throw away the running take\nSpace - play selection / picked clip / take      B - bypass FX (hear the raw take)\nDrag on the waveform - select, Enter - make a clip from it, A - auto-split the take at pauses\nUp / Down (P / N) - previous / next script line      S - star the current take      Delete - delete selected clips\nWheel - zoom the waveform, Shift+wheel - scroll\nDrop an audio file here to use it as a take, a .txt file to load it as the script\nCtrl+Z / Ctrl+Shift+Z - undo / redo takes, clips, the script and effects"
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.more_items(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        for (k, v) in mailbox::take("studio") {
            if k == "view" && v.contains("bank") {
                self.view = View::Bank;
                if let Some(id) = v.strip_prefix("bank:").and_then(|x| x.parse().ok()) {
                    self.bank_ed.sel = Some(id);
                }
            }
        }
        if let Some(p) = crate::ui::files::take("st_script") {
            match std::fs::read_to_string(&p) {
                Ok(t) => self.set_script(&t),
                Err(e) => self.status = format!("Could not read the script: {e}"),
            }
        }
        if let Some(d) = crate::ui::files::take("st_export") {
            self.export_to(d);
        }
        if self.rec.is_none() && self.rec_err.is_none() && self.view == View::Record && !self.prefs.mic_off {
            self.open_mic();
        }
        if let Some(r) = &self.rec {
            let (pk, rms) = r.level();
            self.meter.peak = pk.max(self.meter.peak * 0.85);
            self.meter.rms = rms;
            if pk >= self.meter.hold || self.meter.hold_at.elapsed() > Duration::from_millis(1500) {
                self.meter.hold = pk.max(self.meter.peak);
                self.meter.hold_at = Instant::now();
            }
            if let Some(e) = r.take_error() {
                self.status = format!("Input device problem: {e}");
            }
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if self.count_until.is_some_and(|t| Instant::now() >= t) {
            self.begin();
        }
        if self.rec_for == Some(RecFor::RoomTone) && self.rec_at.is_some_and(|t| t.elapsed() >= Duration::from_secs(5)) {
            self.finish(true);
        }
        self.keys(&ctx);
        if self.prefs.big {
            for (_, f) in ui.style_mut().text_styles.iter_mut() {
                f.size = (f.size * 1.15).round();
            }
            ui.style_mut().spacing.interact_size.y = 24.0;
            ui.style_mut().spacing.button_padding = vec2(8.0, 4.0);
        }
        self.top_bar(ui);
        match self.view {
            View::Record => self.record_view(ui),
            View::Clips => self.clips_view(ui),
            View::Bank => {
                egui::CentralPanel::default().frame(egui::Frame::NONE.fill(DOCK).inner_margin(6.0)).show(ui, |ui| self.bank_ed.ui(ui));
                flush_status(&mut self.bank_ed.status);
            }
        }
        self.export_window(&ctx);
        self.confirm(&ctx);
        self.save_prefs();
        if !ctx.text_edit_focused() && !ctx.input(|i| i.pointer.any_down()) {
            self.remember();
        }
        flush_status(&mut self.status);
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ["txt", "md", "tsv"].contains(&ext.as_str()) {
            if let Ok(t) = std::fs::read_to_string(p) {
                self.set_script(&t);
                return true;
            }
        }
        if !crate::sfx::ui::is_audio(p) {
            return false;
        }
        if self.view == View::Bank {
            self.bank_ed.import_paths(&[p.to_path_buf()]);
            return true;
        }
        let root = self.folder_root();
        let r = bank().add_path(p);
        match r {
            Ok(id) => {
                if let Some(s) = bank().get_mut(id) {
                    s.origin = "import".into();
                    s.folder = format!("{root}/Takes");
                    s.tags = vec!["take".into()];
                }
                if let Some(l) = self.s.lines.get_mut(self.s.cur) {
                    l.takes.push(id);
                } else {
                    self.s.free.push(id);
                }
                self.take = Some(id);
                self.status = "Imported as a take".into();
            }
            Err(e) => self.status = format!("Could not import: {e}"),
        }
        true
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        crate::modules::json_entry("session.json", &self.s, &Session::default())
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.s = e.get("session.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        self.take = None;
        self.sel.clear();
        self.focus = None;
        self.mips.clear();
        self.stats.clear();
        self.hist = History::default();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        if self.recording() {
            self.finish(false);
        }
        self.s = Session::default();
        self.take = None;
        self.sel.clear();
        self.focus = None;
        self.mips.clear();
        self.stats.clear();
        self.script_edit = None;
        self.hist = History::default();
        true
    }
    fn revision(&self) -> Option<u64> {
        let j = serde_json::to_vec(&self.s).unwrap_or_default();
        let mut h = 0xcbf29ce484222325u64;
        for b in j {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        Some(h)
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        {
            let old: Vec<u32> = bank().sounds.iter().filter(|s| s.folder.starts_with("Studio/")).map(|s| s.id).collect();
            for id in old {
                bank().remove(id);
            }
        }
        self.set_script("NARRATOR: Long ago, the forge went cold.\nMIRA: Who's there? Show yourself!\nGUARD: Halt. State your business at the gate.\nMIRA: I'm here to see the smith.");
        let rate = 48000.0f32;
        let voice = |seed: usize| -> Vec<f32> {
            (0..(rate as usize * 4))
                .map(|i| {
                    let t = i as f32 / rate;
                    let word = ((t * 3.1 + seed as f32).sin().abs()) * if (t % 1.3) < 1.0 { 1.0 } else { 0.03 };
                    (t * 180.0 * std::f32::consts::TAU).sin() * 0.45 * word + ((i * 7919 + seed) % 1000) as f32 / 1000.0 * 0.01
                })
                .collect()
        };
        let a = bank().add_take("NARRATOR_001_take1", &Pcm { data: voice(1), rate }, "studio", "Studio/Session 1/Takes");
        self.s.lines[0].takes.push(a);
        let b = bank().add_take("MIRA_002_take1", &Pcm { data: voice(2), rate }, "studio", "Studio/Session 1/Takes");
        self.s.lines[1].takes.push(b);
        self.s.cur = 1;
        self.take = Some(b);
        self.make_clip(b, 0.1, 1.05);
        self.make_clip(b, 1.35, 2.3);
        if crate::dev_env("KILN_STUDIO_VIEW").is_ok_and(|v| v == "clips") {
            self.view = View::Clips;
        } else if crate::dev_env("KILN_STUDIO_VIEW").is_ok_and(|v| v == "export") {
            self.export_open = true;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/audio/tabs/studio/tests.rs"]
mod tests;
