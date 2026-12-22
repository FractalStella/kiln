use crate::ui::window;
use crate::{
    modules::{Level, Tab, TabCtx, audio::tabs::studio::rec::Recorder, notify},
    sfx::{self, Pcm},
    theme,
};
use eframe::egui::{self, Rect, RichText, Stroke, pos2, vec2};
use std::{collections::HashMap, sync::Arc};

pub mod tracks;
use tracks::{Strip, Track};

pub const LONGEST: usize = 48_000 * 60 * 30;
const MOST_TRACKS: usize = 12;

pub mod ops {
    pub fn cut(a: &mut Vec<f32>, from: usize, to: usize) -> Vec<f32> {
        let (from, to) = range(a.len(), from, to);
        a.drain(from..to).collect()
    }
    pub fn range(len: usize, from: usize, to: usize) -> (usize, usize) {
        let (x, y) = (from.min(to).min(len), from.max(to).min(len));
        (x, y)
    }
    pub fn paste(a: &mut Vec<f32>, from: usize, to: usize, clip: &[f32]) -> (usize, usize) {
        let (from, to) = range(a.len(), from, to);
        a.splice(from..to, clip.iter().copied());
        (from, from + clip.len())
    }
    pub fn trim(a: &mut Vec<f32>, from: usize, to: usize) {
        let (from, to) = range(a.len(), from, to);
        a.truncate(to);
        a.drain(..from);
    }
    pub fn silence(a: &mut [f32]) {
        a.fill(0.0);
    }
    pub fn gain(a: &mut [f32], db: f32) {
        let k = 10f32.powf(db / 20.0);
        for v in a {
            *v = (*v * k).clamp(-1.0, 1.0);
        }
    }
    pub fn peak(a: &[f32]) -> f32 {
        a.iter().fold(0.0, |m, v| m.max(v.abs()))
    }
    pub fn normalise(a: &mut [f32], ceiling_db: f32) {
        let p = peak(a);
        if p > 1e-6 {
            let k = 10f32.powf(ceiling_db / 20.0) / p;
            for v in a {
                *v = (*v * k).clamp(-1.0, 1.0);
            }
        }
    }
    pub fn fade(a: &mut [f32], rising: bool) {
        let n = a.len().max(2) - 1;
        for (i, v) in a.iter_mut().enumerate() {
            let t = i as f32 / n as f32;
            *v *= if rising { t } else { 1.0 - t };
        }
    }
    pub fn speed(a: &[f32], factor: f32) -> Vec<f32> {
        let factor = factor.clamp(0.1, 10.0);
        let n = ((a.len() as f32 / factor).round() as usize).max(1);
        (0..n)
            .map(|i| {
                let at = i as f64 * factor as f64;
                let k = at as usize;
                let t = (at - k as f64) as f32;
                let x = a.get(k).copied().unwrap_or(0.0);
                let y = a.get(k + 1).copied().unwrap_or(x);
                x + (y - x) * t
            })
            .collect()
    }
    pub fn gate(a: &mut [f32], rate: u32, threshold_db: f32) {
        let floor = 10f32.powf(threshold_db / 20.0);
        let window = (rate as usize / 200).max(16);
        let release = 1.0 - 1.0 / (rate as f32 * 0.05);
        let mut open = 0.0f32;
        for chunk in a.chunks_mut(window) {
            let loud = peak(chunk) >= floor;
            for v in chunk {
                open = if loud { (open + 4.0 / window as f32).min(1.0) } else { open * release };
                *v *= open;
            }
        }
    }
    pub fn quiet_edges(a: &[f32], threshold_db: f32) -> (usize, usize) {
        let floor = 10f32.powf(threshold_db / 20.0);
        let from = a.iter().position(|v| v.abs() >= floor).unwrap_or(0);
        let to = a.iter().rposition(|v| v.abs() >= floor).map_or(a.len(), |i| i + 1);
        (from, to.max(from))
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fx {
    FadeIn,
    FadeOut,
    Amplify,
    Normalise,
    Reverse,
    Invert,
    Speed,
    Gate,
}

pub struct WaveEdit {
    audio: Arc<Vec<f32>>,
    strip: Strip,
    others: Vec<Track>,
    at: usize,
    rate: u32,
    name: String,
    undo: Vec<(Arc<Vec<f32>>, usize, usize, &'static str)>,
    redo: Vec<(Arc<Vec<f32>>, usize, usize, &'static str)>,
    from: usize,
    to: usize,
    per_px: f64,
    scroll: f64,
    fit: bool,
    width: f32,
    clip: Vec<f32>,
    playing: Option<(u64, usize, usize)>,
    paused: Option<usize>,
    looping: bool,
    tag: u64,
    rec: Option<Recorder>,
    ask: Option<(Fx, f32)>,
    todo: Vec<&'static str>,
    rev: u64,
    peaks: Option<(usize, Vec<(f32, f32)>)>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(WaveEdit::default())
}
impl Default for WaveEdit {
    fn default() -> Self {
        WaveEdit {
            audio: Arc::new(vec![]),
            strip: Strip::default(),
            others: vec![],
            at: 0,
            rate: 44_100,
            name: "audio".into(),
            undo: vec![],
            redo: vec![],
            from: 0,
            to: 0,
            per_px: 100.0,
            scroll: 0.0,
            fit: true,
            width: 800.0,
            clip: vec![],
            playing: None,
            paused: None,
            looping: false,
            tag: 77_000,
            rec: None,
            ask: None,
            todo: vec![],
            rev: 0,
            peaks: None,
        }
    }
}

const BLOCK: usize = 256;
fn clock(t: f64) -> String {
    format!("{:02}:{:06.3}", (t / 60.0) as u64, t % 60.0)
}

impl WaveEdit {
    fn selected(&self) -> bool {
        self.to > self.from
    }
    fn secs(&self, at: usize) -> f64 {
        at as f64 / self.rate.max(1) as f64
    }
    fn change(&mut self, what: &'static str, f: impl FnOnce(&mut Vec<f32>, &mut usize, &mut usize)) {
        self.stop();
        self.undo.push((self.audio.clone(), self.from, self.to, what));
        let mut bytes: usize = self.undo.iter().map(|u| u.0.len() * 4).sum();
        while self.undo.len() > 1 && (bytes > 600 << 20 || self.undo.len() > 60) {
            bytes -= self.undo.remove(0).0.len() * 4;
        }
        self.redo.clear();
        let mut data = (*self.audio).clone();
        f(&mut data, &mut self.from, &mut self.to);
        data.truncate(LONGEST);
        self.from = self.from.min(data.len());
        self.to = self.to.min(data.len()).max(self.from);
        self.audio = Arc::new(data);
        self.peaks = None;
        self.rev += 1;
    }
    fn history(&mut self, back: bool) {
        self.stop();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some((audio, a, b, what)) = from.pop() {
            to.push((std::mem::replace(&mut self.audio, audio), self.from, self.to, what));
            self.from = a;
            self.to = b;
            self.peaks = None;
            self.rev += 1;
        }
    }
    fn count(&self) -> usize {
        self.others.len() + 1
    }
    fn all_strips(&self) -> Vec<&Strip> {
        let mut found: Vec<&Strip> = self.others.iter().map(|t| &t.strip).collect();
        found.insert(self.at.min(found.len()), &self.strip);
        found
    }
    fn longest(&self) -> usize {
        self.others.iter().map(|t| t.audio.len()).max().unwrap_or(0).max(self.audio.len())
    }
    fn needs_mix(&self) -> bool {
        !self.others.is_empty() || self.strip != Strip { name: self.strip.name.clone(), ..Default::default() }
    }
    fn mixed(&self, from: usize, to: usize) -> (Vec<f32>, Vec<f32>) {
        let mut parts: Vec<(&Strip, &[f32])> = self.others.iter().map(|t| (&t.strip, t.audio.as_slice())).collect();
        parts.push((&self.strip, self.audio.as_slice()));
        tracks::mix(&parts, from, to)
    }
    fn wav_bytes(&self, from: usize, to: usize) -> Vec<u8> {
        if !self.needs_mix() {
            return sfx::bank::wav(&Pcm {
                data: self.audio[from.min(self.audio.len())..to.min(self.audio.len())].to_vec(),
                rate: self.rate as f32,
            });
        }
        let (left, right) = self.mixed(from, to);
        if tracks::is_stereo(self.all_strips()) {
            tracks::wav_two(&left, &right, self.rate)
        } else {
            sfx::bank::wav(&Pcm { data: left, rate: self.rate as f32 })
        }
    }
    fn switch_to(&mut self, index: usize) {
        if index == self.at || index >= self.count() {
            return;
        }
        self.stop();
        self.put_away();
        self.take_out(index);
    }
    fn put_away(&mut self) {
        let held = Track {
            strip: std::mem::take(&mut self.strip),
            audio: std::mem::take(&mut self.audio),
            undo: std::mem::take(&mut self.undo),
            redo: std::mem::take(&mut self.redo),
        };
        self.others.insert(self.at.min(self.others.len()), held);
    }
    fn take_out(&mut self, index: usize) {
        let next = self.others.remove(index);
        (self.strip, self.audio, self.undo, self.redo) = (next.strip, next.audio, next.undo, next.redo);
        self.at = index;
        self.from = self.from.min(self.audio.len());
        self.to = self.to.min(self.audio.len()).max(self.from);
        self.peaks = None;
    }
    fn add_track(&mut self, strip: Strip, audio: Vec<f32>) -> bool {
        if self.count() >= MOST_TRACKS {
            notify(Level::Warn, format!("{MOST_TRACKS} tracks is the most this editor holds"));
            return false;
        }
        self.stop();
        self.put_away();
        self.others.push(Track { strip, audio: Arc::new(audio), ..Default::default() });
        self.take_out(self.others.len() - 1);
        self.from = 0;
        self.to = 0;
        self.rev += 1;
        true
    }
    fn remove_track(&mut self) {
        if self.others.is_empty() {
            return;
        }
        self.stop();
        let next = self.at.min(self.others.len() - 1);
        let kept = self.others.remove(next);
        (self.strip, self.audio, self.undo, self.redo) = (kept.strip, kept.audio, kept.undo, kept.redo);
        self.at = next;
        self.from = 0;
        self.to = 0;
        self.peaks = None;
        self.rev += 1;
    }
    fn track_bar(&mut self, ui: &mut egui::Ui) {
        if self.audio.is_empty() && self.others.is_empty() {
            return;
        }
        let names: Vec<String> =
            self.all_strips().iter().map(|s| if s.mute { format!("{} (muted)", s.name) } else { s.name.clone() }).collect();
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for (i, name) in names.iter().enumerate() {
                if crate::theme::kit::selectable_label(ui, i == self.at, name).clicked() {
                    chosen = Some(i);
                }
            }
            if crate::theme::btn(ui, "+ Track").on_hover_text("An empty track. Open or paste sound into it").clicked() {
                let strip = Strip { name: format!("Track {}", self.count() + 1), ..Default::default() };
                self.add_track(strip, vec![]);
            }
        });
        if let Some(i) = chosen {
            self.switch_to(i);
        }
        let before = self.strip.clone();
        ui.horizontal_wrapped(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.strip.name).desired_width(110.0));
            ui.add(
                crate::theme::kit::DragValue::new(&mut self.strip.gain_db).range(-48.0..=12.0).speed(0.2).suffix(" dB").prefix("Volume "),
            );
            ui.add(crate::theme::kit::DragValue::new(&mut self.strip.pan).range(-1.0..=1.0).speed(0.02).prefix("Pan "))
                .on_hover_text("-1 is left, 1 is right");
            crate::theme::kit::checkbox(ui, &mut self.strip.mute, "Mute");
            if crate::theme::btn_if(ui, !self.others.is_empty(), crate::theme::danger("Remove track"))
                .on_disabled_hover_text("This is the only track")
                .clicked()
            {
                self.remove_track();
            }
        });
        if self.strip != before {
            self.stop();
            self.rev += 1;
        }
    }
    fn open_two(&mut self, name: &str, left: Vec<f32>, right: Vec<f32>, rate: f32) {
        let side = |name: &str, tag: &str, pan: f32| Strip { name: format!("{name} {tag}"), pan, ..Default::default() };
        self.load(name, Pcm { data: left, rate });
        self.strip = side(name, "L", -1.0);
        let mut right = right;
        right.truncate(LONGEST);
        if self.add_track(side(name, "R", 1.0), right) {
            self.switch_to(0);
        }
    }
    fn target(&self) -> (usize, usize) {
        if self.selected() { (self.from, self.to) } else { (0, self.audio.len()) }
    }
    fn effect(&mut self, fx: Fx, value: f32) {
        if self.audio.is_empty() {
            return;
        }
        let (a, b) = self.target();
        let rate = self.rate;
        match fx {
            Fx::FadeIn => self.change("fade in", |d, _, _| ops::fade(&mut d[a..b], true)),
            Fx::FadeOut => self.change("fade out", |d, _, _| ops::fade(&mut d[a..b], false)),
            Fx::Amplify => self.change("amplify", |d, _, _| ops::gain(&mut d[a..b], value)),
            Fx::Normalise => self.change("normalise", |d, _, _| ops::normalise(&mut d[a..b], value)),
            Fx::Reverse => self.change("reverse", |d, _, _| d[a..b].reverse()),
            Fx::Invert => self.change("invert", |d, _, _| {
                for v in &mut d[a..b] {
                    *v = -*v;
                }
            }),
            Fx::Speed => self.change("change speed", |d, from, to| {
                let made = ops::speed(&d[a..b], value);
                let was = *to > *from;
                let (x, y) = ops::paste(d, a, b, &made);
                if was {
                    *from = x;
                    *to = y;
                }
            }),
            Fx::Gate => self.change("noise gate", |d, _, _| ops::gate(&mut d[a..b], rate, value)),
        }
    }
    fn load(&mut self, name: &str, pcm: Pcm) {
        let mut data = pcm.data;
        if data.len() > LONGEST {
            data.truncate(LONGEST);
            notify(Level::Warn, "Only the first part of that very long file was opened");
        }
        if self.audio.is_empty() {
            self.name = name.to_string();
            self.rate = (pcm.rate.round() as u32).clamp(4000, 192_000);
            self.change("open", |d, a, b| {
                *d = data;
                *a = 0;
                *b = 0;
            });
            self.fit = true;
        } else {
            let k = pcm.rate / self.rate as f32;
            let data = if (k - 1.0).abs() > 0.001 { ops::speed(&data, k) } else { data };
            let at = if self.selected() { self.from } else { self.from.min(self.audio.len()) };
            let to = if self.selected() { self.to } else { at };
            self.change("add audio", |d, a, b| {
                let r = ops::paste(d, at, to, &data);
                *a = r.0;
                *b = r.1;
            });
        }
    }
    fn open_file(&mut self, p: &std::path::Path) -> bool {
        match std::fs::read(p).map_err(anyhow::Error::from).and_then(|b| crate::audio::decode::decode_channels(&b)) {
            Ok((mut sides, rate)) => {
                let name = p.file_stem().map_or_else(|| "audio".to_string(), |s| s.to_string_lossy().to_string());
                let empty = self.audio.is_empty() && self.others.is_empty();
                if empty && sides.len() >= 2 && sides[0] != sides[1] {
                    let right = sides.swap_remove(1);
                    self.open_two(&name, sides.swap_remove(0), right, rate);
                } else {
                    let count = sides.len().max(1) as f32;
                    let long = sides.first().map_or(0, Vec::len);
                    let data = (0..long).map(|i| sides.iter().map(|s| s.get(i).copied().unwrap_or(0.0)).sum::<f32>() / count).collect();
                    self.load(&name, Pcm { data, rate });
                }
                true
            }
            Err(e) => {
                notify(Level::Warn, format!("{}: {e}", p.display()));
                false
            }
        }
    }
    fn position(&self) -> Option<usize> {
        let (tag, from, to) = self.playing?;
        let t = sfx::play::position(tag, self.rate as f32)?;
        let at = from + (t as f64 * self.rate as f64) as usize;
        (at <= to).then_some(at)
    }
    fn play(&mut self, looping: bool) {
        let long = if self.needs_mix() { self.longest() } else { self.audio.len() };
        if long == 0 {
            return;
        }
        let from = self.paused.take().unwrap_or(self.from.min(long));
        let to = if self.selected() { self.to } else { long };
        let from = if from >= to { if self.selected() { self.from } else { 0 } } else { from };
        sfx::play::stop();
        self.tag += 1;
        self.looping = looping;
        self.playing = Some((self.tag, from, to));
        let rate = self.rate as f32;
        if self.needs_mix() {
            let (left, right) = self.mixed(from, to);
            sfx::play::pcm_on(Arc::new(Pcm { data: right, rate }), 1.0, 0.0, 0, [0.0, 1.0]);
            sfx::play::pcm_on(Arc::new(Pcm { data: left, rate }), 1.0, 0.0, self.tag, [1.0, 0.0]);
        } else {
            sfx::play::pcm(Arc::new(Pcm { data: self.audio[from..to].to_vec(), rate }), 1.0, 0.0, self.tag);
        }
    }
    fn stop(&mut self) {
        if self.playing.take().is_some() {
            sfx::play::stop();
        }
        self.looping = false;
        self.paused = None;
    }
    fn pause(&mut self) {
        if let Some(at) = self.position() {
            sfx::play::stop();
            self.playing = None;
            self.paused = Some(at);
        } else if self.paused.is_some() {
            self.play(false);
        }
    }
    fn record(&mut self) {
        match self.rec.take() {
            Some(r) => {
                let data = r.stop();
                if data.len() < 400 {
                    notify(Level::Warn, "Nothing was recorded. Check that your microphone is plugged in, picked and not muted");
                    return;
                }
                let rate = r.rate as f32;
                self.load("recording", Pcm { data, rate });
            }
            None => match Recorder::open(None, 0, 0.0, 0.0) {
                Ok(r) => {
                    self.stop();
                    r.start();
                    self.rec = Some(r);
                }
                Err(e) => notify(Level::Warn, format!("Could not open the microphone: {e}")),
            },
        }
    }
    fn zoom(&mut self, factor: f64, centre: Option<usize>) {
        let centre = centre.unwrap_or((self.scroll + self.width as f64 * self.per_px * 0.5) as usize) as f64;
        let at_px = (centre - self.scroll) / self.per_px;
        self.per_px = (self.per_px * factor).clamp(0.05, (self.audio.len() as f64 / 50.0).max(1.0));
        self.scroll = (centre - at_px * self.per_px).max(0.0);
    }
    fn run(&mut self, what: &str) {
        match what {
            "open" => crate::ui::files::pick("wave_open", || {
                crate::ui::files::Dialog::new().set_title("Open audio").add_filter("Sound", &["wav", "ogg", "mp3", "flac"])
            }),
            "export" => {
                if !self.audio.is_empty() {
                    let (a, b) = self.target();
                    let bytes = self.wav_bytes(a, if self.selected() { b } else { self.longest() });
                    let name = format!("{}.wav", self.name);
                    crate::ui::files::save_bytes(
                        move || crate::ui::files::Dialog::new().set_title("Export as WAV").add_filter("WAV", &["wav"]).set_file_name(name),
                        bytes,
                    );
                }
            }
            "bank" => {
                if !self.audio.is_empty() {
                    let (a, b) = self.target();
                    sfx::bank().add_pcm(&self.name, &Pcm { data: self.audio[a..b].to_vec(), rate: self.rate as f32 });
                    notify(Level::Success, "Added to the project's sound bank");
                }
            }
            "record" => self.record(),
            "play" => {
                if self.playing.is_some() {
                    self.stop()
                } else {
                    self.play(false)
                }
            }
            "loop" => {
                if self.playing.is_some() {
                    self.stop()
                } else {
                    self.play(true)
                }
            }
            "stop" => self.stop(),
            "pause" => self.pause(),
            "start" => {
                self.stop();
                self.from = 0;
                self.to = 0;
                self.scroll = 0.0;
            }
            "end" => {
                self.stop();
                self.from = self.audio.len();
                self.to = self.from;
            }
            "undo" => self.history(true),
            "redo" => self.history(false),
            "all" => {
                self.from = 0;
                self.to = self.audio.len();
            }
            "none" => self.to = self.from,
            "from_start" => self.from = 0,
            "to_end" => self.to = self.audio.len(),
            "copy" => {
                if self.selected() {
                    self.clip = self.audio[self.from..self.to].to_vec();
                }
            }
            "cut" => {
                if self.selected() {
                    self.clip = self.audio[self.from..self.to].to_vec();
                    self.change("cut", |d, a, b| {
                        ops::cut(d, *a, *b);
                        *b = *a;
                    });
                }
            }
            "delete" => {
                if self.selected() {
                    self.change("delete", |d, a, b| {
                        ops::cut(d, *a, *b);
                        *b = *a;
                    });
                }
            }
            "paste" => {
                if !self.clip.is_empty() {
                    let clip = self.clip.clone();
                    self.change("paste", |d, a, b| {
                        let r = ops::paste(d, *a, (*b).max(*a), &clip);
                        *a = r.0;
                        *b = r.1;
                    });
                }
            }
            "duplicate" => {
                if self.selected() {
                    let part = self.audio[self.from..self.to].to_vec();
                    let at = self.to;
                    self.change("duplicate", |d, a, b| {
                        let r = ops::paste(d, at, at, &part);
                        *a = r.0;
                        *b = r.1;
                    });
                }
            }
            "trim" => {
                if self.selected() {
                    self.change("trim", |d, a, b| {
                        ops::trim(d, *a, *b);
                        *b -= *a;
                        *a = 0;
                    });
                    self.fit = true;
                }
            }
            "silence" => {
                if self.selected() {
                    self.change("silence", |d, a, b| ops::silence(&mut d[*a..*b]));
                }
            }
            "trim_quiet" => {
                if !self.audio.is_empty() {
                    let (a, b) = ops::quiet_edges(&self.audio, -45.0);
                    self.change("trim silence", |d, x, y| {
                        ops::trim(d, a, b);
                        *x = 0;
                        *y = 0;
                    });
                    self.fit = true;
                }
            }
            "zoom_in" => self.zoom(0.5, None),
            "zoom_out" => self.zoom(2.0, None),
            "zoom_normal" => {
                self.per_px = self.rate as f64 / 100.0;
            }
            "zoom_sel" => {
                if self.selected() {
                    self.per_px = ((self.to - self.from) as f64 / self.width.max(10.0) as f64).max(0.05);
                    self.scroll = self.from as f64;
                }
            }
            "fit" => self.fit = true,
            _ => {}
        }
    }
    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || self.ask.is_some() {
            return;
        }
        use egui::{Key, Modifiers};
        let ctrl = Modifiers::COMMAND;
        let both = Modifiers::COMMAND | Modifiers::SHIFT;
        let alt = Modifiers::ALT;
        let table: [(Modifiers, Key, &str); 27] = [
            (both, Key::Z, "redo"),
            (ctrl, Key::Y, "redo"),
            (ctrl, Key::Z, "undo"),
            (ctrl, Key::A, "all"),
            (both, Key::A, "none"),
            (both, Key::E, "export"),
            (ctrl, Key::E, "zoom_sel"),
            (both, Key::F, "fit"),
            (ctrl, Key::F, "fit"),
            (ctrl, Key::D, "duplicate"),
            (ctrl, Key::T, "trim"),
            (ctrl, Key::L, "silence"),
            (ctrl, Key::Num1, "zoom_in"),
            (ctrl, Key::Num2, "zoom_normal"),
            (ctrl, Key::Num3, "zoom_out"),
            (ctrl, Key::Plus, "zoom_in"),
            (ctrl, Key::Minus, "zoom_out"),
            (ctrl, Key::O, "open"),
            (alt, Key::Delete, "delete"),
            (Modifiers::SHIFT, Key::Space, "loop"),
            (Modifiers::NONE, Key::Space, "play"),
            (Modifiers::NONE, Key::R, "record"),
            (Modifiers::NONE, Key::P, "pause"),
            (Modifiers::NONE, Key::Delete, "delete"),
            (Modifiers::NONE, Key::Backspace, "delete"),
            (Modifiers::NONE, Key::Home, "start"),
            (Modifiers::NONE, Key::End, "end"),
        ];
        let mut fired = vec![];
        ctx.input_mut(|i| {
            for (m, k, what) in table {
                if i.consume_key(m, k) {
                    fired.push(what);
                    break;
                }
            }
        });
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                egui::Event::Copy => fired.push("copy"),
                egui::Event::Cut => fired.push("cut"),
                egui::Event::Paste(_) => fired.push("paste"),
                _ => {}
            }
        }
        let (left, right, shift, home, end) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
                i.modifiers.shift,
                i.modifiers.shift && i.key_pressed(Key::Home),
                i.modifiers.shift && i.key_pressed(Key::End),
            )
        });
        if home {
            fired.push("from_start");
        }
        if end {
            fired.push("to_end");
        }
        if left || right {
            let step = (self.per_px.max(1.0)) as usize;
            let n = self.audio.len();
            if shift {
                if left {
                    self.from = self.from.saturating_sub(step);
                } else {
                    self.to = (self.to + step).min(n);
                }
            } else {
                let at = if left { self.from.saturating_sub(step) } else { (self.from + step).min(n) };
                self.from = at;
                self.to = at;
            }
        }
        for f in fired {
            self.run(f);
        }
    }
    fn blocks(&mut self) -> &[(f32, f32)] {
        if self.peaks.as_ref().is_none_or(|p| p.0 != self.audio.len()) {
            let made = self.audio.chunks(BLOCK).map(|c| c.iter().fold((0.0f32, 0.0f32), |a, v| (a.0.min(*v), a.1.max(*v)))).collect();
            self.peaks = Some((self.audio.len(), made));
        }
        self.peaks.as_ref().map_or(&[], |p| &p.1)
    }
    fn menus(&mut self, ui: &mut egui::Ui) {
        let mut act: Vec<&'static str> = vec![];
        let mut fx = None;
        let (can_undo, can_redo) = (self.undo.last().map(|u| u.3), self.redo.last().map(|u| u.3));
        let item = |ui: &mut egui::Ui, act: &mut Vec<&'static str>, what: &'static str, label: &str, keys: &str| {
            if ui.add(crate::theme::kit::Button::new(label).shortcut_text(keys)).clicked() {
                act.push(what);
                ui.close();
            }
        };
        egui::MenuBar::new().ui(ui, |ui| {
            crate::theme::kit::menu_button(ui, "Sound", |ui| {
                ui.set_min_width(250.0);
                item(ui, &mut act, "open", "Open or add audio…", "Ctrl+O");
                item(ui, &mut act, "export", "Export as WAV…", "Ctrl+Shift+E");
                item(ui, &mut act, "bank", "Send to the sound bank", "");
            });
            crate::theme::kit::menu_button(ui, "Edit", |ui| {
                ui.set_min_width(250.0);
                item(ui, &mut act, "undo", &can_undo.map_or("Undo".to_string(), |u| format!("Undo {u}")), "Ctrl+Z");
                item(ui, &mut act, "redo", &can_redo.map_or("Redo".to_string(), |u| format!("Redo {u}")), "Ctrl+Y");
                ui.separator();
                item(ui, &mut act, "cut", "Cut", "Ctrl+X");
                item(ui, &mut act, "copy", "Copy", "Ctrl+C");
                item(ui, &mut act, "paste", "Paste", "Ctrl+V");
                item(ui, &mut act, "duplicate", "Duplicate", "Ctrl+D");
                item(ui, &mut act, "delete", "Delete", "Del");
                ui.separator();
                item(ui, &mut act, "trim", "Trim to selection", "Ctrl+T");
                item(ui, &mut act, "silence", "Silence audio", "Ctrl+L");
            });
            crate::theme::kit::menu_button(ui, "Select", |ui| {
                ui.set_min_width(250.0);
                item(ui, &mut act, "all", "All", "Ctrl+A");
                item(ui, &mut act, "none", "None", "Ctrl+Shift+A");
                item(ui, &mut act, "from_start", "Start of track to cursor", "Shift+Home");
                item(ui, &mut act, "to_end", "Cursor to end of track", "Shift+End");
            });
            crate::theme::kit::menu_button(ui, "View", |ui| {
                ui.set_min_width(250.0);
                item(ui, &mut act, "zoom_in", "Zoom in", "Ctrl+1");
                item(ui, &mut act, "zoom_normal", "Zoom normal", "Ctrl+2");
                item(ui, &mut act, "zoom_out", "Zoom out", "Ctrl+3");
                item(ui, &mut act, "zoom_sel", "Zoom to selection", "Ctrl+E");
                item(ui, &mut act, "fit", "Fit to width", "Ctrl+Shift+F");
            });
            crate::theme::kit::menu_button(ui, "Transport", |ui| {
                ui.set_min_width(250.0);
                item(ui, &mut act, "play", "Play / stop", "Space");
                item(ui, &mut act, "loop", "Loop play", "Shift+Space");
                item(ui, &mut act, "pause", "Pause", "P");
                item(ui, &mut act, "record", "Record", "R");
                item(ui, &mut act, "start", "Skip to start", "Home");
                item(ui, &mut act, "end", "Skip to end", "End");
            });
            crate::theme::kit::menu_button(ui, "Effect", |ui| {
                ui.set_min_width(230.0);
                for (f, label, ask) in [
                    (Fx::Amplify, "Amplify…", Some(3.0)),
                    (Fx::Normalise, "Normalise…", Some(-1.0)),
                    (Fx::FadeIn, "Fade in", None),
                    (Fx::FadeOut, "Fade out", None),
                    (Fx::Reverse, "Reverse", None),
                    (Fx::Invert, "Invert", None),
                    (Fx::Speed, "Change speed…", Some(1.25)),
                    (Fx::Gate, "Noise gate…", Some(-40.0)),
                ] {
                    if crate::theme::btn_any(ui, label)
                        .on_hover_text("Works on the selection, or on everything when nothing is selected")
                        .clicked()
                    {
                        fx = Some((f, ask));
                        ui.close();
                    }
                }
                item(ui, &mut act, "trim_quiet", "Cut silence off both ends", "");
            });
        });
        if let Some((f, ask)) = fx {
            match ask {
                Some(v) => self.ask = Some((f, v)),
                None => self.effect(f, 0.0),
            }
        }
        self.todo.extend(act);
    }
    fn wave(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        crate::wallpaper::exclude(rect);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, theme::BACKGROUND);
        self.width = rect.width();
        let n = self.audio.len();
        if n == 0 {
            let card = Rect::from_center_size(rect.center(), vec2(360.0f32.min(rect.width() - 20.0), 140.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(card.width() - 24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Edit a sound").size(crate::theme::text::HEADING).strong());
                        if ui.add_sized([240.0, 28.0], crate::theme::kit::Button::new("Open audio…")).clicked() {
                            self.todo.push("open");
                        }
                        if ui.add_sized([240.0, 28.0], crate::theme::kit::Button::new("Record (R)")).clicked() {
                            self.todo.push("record");
                        }
                        ui.label(RichText::new("Or drop WAV, OGG, MP3 or FLAC here").small().color(theme::TEXT_MUTED));
                    });
                });
            });
            return;
        }
        if self.fit && rect.width() > 40.0 {
            self.per_px = (n as f64 / (rect.width() as f64 - 8.0)).max(0.05);
            self.scroll = 0.0;
            self.fit = false;
        }
        let ruler = 22.0;
        let body = Rect::from_min_max(pos2(rect.left(), rect.top() + ruler), rect.max);
        if resp.hovered() {
            let (zoom, sx, sy, at, shift) =
                ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta.x, i.smooth_scroll_delta.y, i.pointer.hover_pos(), i.modifiers.shift));
            let under = at.map(|q| (self.scroll + (q.x - rect.left()) as f64 * self.per_px).max(0.0) as usize);
            if zoom != 1.0 {
                self.zoom(1.0 / zoom as f64, under);
            }
            let pan = if shift { sy } else { sx };
            if pan != 0.0 {
                self.scroll -= pan as f64 * self.per_px;
            }
            if !shift && sx == 0.0 && sy != 0.0 && zoom == 1.0 {
                self.scroll -= sy as f64 * self.per_px;
            }
        }
        self.scroll = self.scroll.clamp(0.0, (n as f64 - self.per_px * rect.width() as f64 * 0.5).max(0.0));
        let (per, scroll) = (self.per_px, self.scroll);
        let x_of = |s: usize| rect.left() + ((s as f64 - scroll) / per) as f32;
        let at_x = |x: f32| (scroll + (x - rect.left()) as f64 * per).clamp(0.0, n as f64) as usize;
        if let Some(q) = resp.interact_pointer_pos() {
            if resp.drag_started() {
                let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(q);
                let s = at_x(origin.x);
                self.stop();
                if ui.input(|i| i.modifiers.shift) {
                    if s < self.from {
                        self.from = self.to.max(self.from);
                        self.to = s;
                    } else {
                        self.to = s;
                    }
                } else {
                    self.from = s;
                    self.to = s;
                }
            }
            if resp.dragged() {
                self.to = at_x(q.x);
                if q.x > rect.right() - 12.0 {
                    self.scroll += per * 14.0;
                }
                if q.x < rect.left() + 12.0 {
                    self.scroll -= per * 14.0;
                }
            }
            if resp.clicked() {
                let s = at_x(q.x);
                self.stop();
                if ui.input(|i| i.modifiers.shift) {
                    let (a, b) = (self.from.min(s), self.to.max(s));
                    self.from = a;
                    self.to = b;
                } else {
                    self.from = s;
                    self.to = s;
                }
            }
            if resp.double_clicked() {
                self.from = 0;
                self.to = n;
            }
        }
        if !resp.dragged() && self.from > self.to {
            std::mem::swap(&mut self.from, &mut self.to);
        }
        let (a, b) = (self.from.min(self.to), self.from.max(self.to));
        if b > a {
            p.rect_filled(
                Rect::from_min_max(pos2(x_of(a).max(rect.left()), body.top()), pos2(x_of(b).min(rect.right()), body.bottom())),
                0.0,
                crate::theme::a(crate::theme::ACCENT, 45),
            );
        }
        let mid = body.center().y;
        let half = body.height() * 0.46;
        p.line_segment([pos2(rect.left(), mid), pos2(rect.right(), mid)], Stroke::new(1.0, theme::SEPARATOR));
        let wide = rect.width() as usize;
        let coarse = per >= BLOCK as f64 * 2.0;
        if coarse {
            self.blocks();
        }
        if per < 1.0 {
            let (first, last) = (at_x(rect.left()), (at_x(rect.right()) + 2).min(n));
            let points: Vec<egui::Pos2> = (first..last).map(|i| pos2(x_of(i), mid - self.audio[i] * half)).collect();
            if per < 0.15 {
                for q in &points {
                    p.circle_filled(*q, 2.0, theme::ACCENT);
                }
            }
            p.add(egui::Shape::line(points, Stroke::new(1.2, theme::ACCENT)));
        } else {
            for x in 0..wide {
                let (i0, i1) = ((scroll + x as f64 * per) as usize, ((scroll + (x + 1) as f64 * per) as usize + 1).min(n));
                if i0 >= n {
                    break;
                }
                let (lo, hi) = match (&self.peaks, coarse) {
                    (Some((_, blocks)), true) => blocks[(i0 / BLOCK).min(blocks.len() - 1)..(i1 / BLOCK + 1).min(blocks.len())]
                        .iter()
                        .fold((0.0f32, 0.0f32), |m, v| (m.0.min(v.0), m.1.max(v.1))),
                    _ => self.audio[i0..i1].iter().fold((0.0f32, 0.0f32), |m, v| (m.0.min(*v), m.1.max(*v))),
                };
                let px = rect.left() + x as f32 + 0.5;
                p.line_segment(
                    [pos2(px, mid - hi * half), pos2(px, mid - lo * half + 1.0)],
                    Stroke::new(1.0, if hi >= 0.999 || lo <= -0.999 { theme::DANGER } else { theme::ACCENT }),
                );
            }
        }
        p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width(), ruler)), 0.0, theme::FIELD);
        let rate = self.rate.max(1) as f64;
        let step = [0.001, 0.005, 0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 300.0]
            .into_iter()
            .find(|s| s * rate / per >= 90.0)
            .unwrap_or(600.0);
        let mut t = (scroll / rate / step).floor() * step;
        while x_of((t * rate) as usize) < rect.right() {
            let x = rect.left() + ((t * rate - scroll) / per) as f32;
            if x >= rect.left() - 1.0 {
                p.line_segment([pos2(x, rect.top() + 13.0), pos2(x, rect.top() + ruler)], Stroke::new(1.0, theme::TEXT_MUTED));
                p.text(
                    pos2(x + 3.0, rect.top() + 3.0),
                    egui::Align2::LEFT_TOP,
                    if step < 1.0 { format!("{t:.3}") } else { clock(t) },
                    egui::FontId::proportional(crate::theme::text::SMALL),
                    theme::TEXT_MUTED,
                );
            }
            t += step;
        }
        let cursor = self.position().or(self.paused).unwrap_or(a);
        let cx = x_of(cursor);
        if cx >= rect.left() && cx <= rect.right() {
            p.line_segment([pos2(cx, rect.top()), pos2(cx, rect.bottom())], Stroke::new(1.5, theme::TEXT));
        }
        if self.playing.is_some() && cx > rect.right() - 20.0 {
            self.scroll += per * rect.width() as f64 * 0.8;
        }
    }
}

impl Tab for WaveEdit {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.history(!redo);
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.longest() == 0 {
            return vec![];
        }
        if !self.needs_mix() {
            let (audio, rate) = (self.audio.clone(), self.rate as f32);
            return vec![crate::auto_export::ForgeFile::later("sfx", format!("{stem}.wav"), move || {
                sfx::bank::wav(&Pcm { data: audio.to_vec(), rate })
            })];
        }
        let bytes = self.wav_bytes(0, self.longest());
        vec![crate::auto_export::ForgeFile::later("sfx", format!("{stem}.wav"), move || bytes)]
    }
    fn id(&self) -> &'static str {
        "wavedit"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(p) = crate::ui::files::take("wave_open") {
            self.open_file(&p);
        }
        if self.playing.is_some() {
            if self.position().is_none() {
                let again = self.looping;
                self.playing = None;
                if again {
                    self.play(true);
                }
            }
            ctx.request_repaint();
        }
        if self.rec.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        self.keys(&ctx);
        egui::Panel::top("wave_menu").frame(egui::Frame::new().fill(theme::FIELD).inner_margin(egui::Margin::symmetric(10, 2))).show(
            ui,
            |ui| {
                self.menus(ui);
                self.track_bar(ui);
            },
        );
        egui::Panel::top("wave_transport").frame(theme::bar_card()).show(ui, |ui| {
            let mut act = vec![];
            let recording = self.rec.is_some();
            let playing = self.playing.is_some();
            let secs = self.rec.as_ref().map(|r| r.take_secs());
            let name = &mut self.name;
            ui.horizontal_wrapped(|ui| {
                let mut button = |ui: &mut egui::Ui, what: &'static str, label: &str, tip: &str, on: bool| {
                    if ui
                        .add_sized(
                            [54.0, 30.0],
                            crate::theme::kit::Button::new(label)
                                .wrap_mode(egui::TextWrapMode::Extend)
                                .selected(on)
                                .min_size(vec2(54.0, 30.0)),
                        )
                        .on_hover_text(tip)
                        .clicked()
                    {
                        act.push(what);
                    }
                };
                button(ui, "pause", "Pause", "P", false);
                button(ui, "play", "▶ Play", "Space", playing);
                button(ui, "stop", "■ Stop", "Space", false);
                button(ui, "start", "⏮ Start", "Home", false);
                button(ui, "end", "End ⏭", "End", false);
                button(ui, "record", "● Record", "R", recording);
                button(ui, "loop", "Loop", "Shift+Space", playing && self.looping);
                ui.separator();
                button(ui, "zoom_in", "Zoom +", "Ctrl+1", false);
                button(ui, "zoom_out", "Zoom −", "Ctrl+3", false);
                button(ui, "fit", "Fit", "Ctrl+Shift+F", false);
                if let Some(s) = secs {
                    ui.label(RichText::new(format!("● recording {s:.1} s")).color(theme::DANGER));
                }
                ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(150.0).hint_text("name"));
            });
            self.todo.extend(act);
        });
        egui::Panel::bottom("wave_selection").frame(theme::bar_card()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let rate = self.rate as f64;
                let n = self.audio.len();
                let (a, b) = (self.from.min(self.to), self.from.max(self.to));
                let (mut start, mut end) = (a as f64 / rate, b as f64 / rate);
                ui.label("Selection start");
                let s = ui
                    .add(
                        crate::theme::kit::DragValue::new(&mut start)
                            .range(0.0..=n as f64 / rate)
                            .speed(0.01)
                            .fixed_decimals(3)
                            .suffix(" s"),
                    )
                    .changed();
                ui.label("end");
                let e = ui
                    .add(
                        crate::theme::kit::DragValue::new(&mut end).range(0.0..=n as f64 / rate).speed(0.01).fixed_decimals(3).suffix(" s"),
                    )
                    .changed();
                if s || e {
                    self.from = (start * rate) as usize;
                    self.to = ((end * rate) as usize).max(self.from).min(n);
                }
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "length {}   ·   total {}   ·   {} Hz mono",
                        clock(self.secs(b - a)),
                        clock(self.secs(n)),
                        self.rate
                    ))
                    .monospace()
                    .color(theme::TEXT_MUTED),
                );
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| self.wave(ui));
        if let Some((fx, mut value)) = self.ask {
            let (title, label, range, suffix): (&str, &str, std::ops::RangeInclusive<f32>, &str) = match fx {
                Fx::Amplify => ("Amplify", "Change in loudness", -40.0..=30.0, " dB"),
                Fx::Normalise => ("Normalise", "Loudest peak", -24.0..=0.0, " dB"),
                Fx::Speed => ("Change speed", "Times as fast (pitch changes too)", 0.25..=4.0, "×"),
                _ => ("Noise gate", "Silence anything quieter than", -80.0..=-10.0, " dB"),
            };
            let (mut go, mut close) = (false, false);
            let window = window::Modal::new(egui::Id::unique("wave_effect")).show(&ctx, |ui| {
                ui.set_width(340.0);
                ui.heading(title);
                ui.label(label);
                ui.add(theme::slider(&mut value, range).suffix(suffix));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "Apply").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        go = true;
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() {
                        close = true;
                    }
                });
            });
            self.ask = Some((fx, value));
            if go {
                self.ask = None;
                self.effect(fx, value);
            } else if close || window.should_close() {
                self.ask = None;
            }
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
    }
    fn on_hide(&mut self, _ctx: &egui::Context) {
        if self.rec.is_some() {
            self.record();
        }
        self.stop();
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["wav", "ogg", "mp3", "flac"].iter().any(|x| e.eq_ignore_ascii_case(x)))
            && self.open_file(p)
    }
    fn help(&self) -> &'static str {
        "A waveform editor with the same keys as Audacity\nSpace play or stop, Shift+Space loop, R record, P pause, Home and End skip\nDrag to select, Shift+click to extend, double-click selects all\nCtrl+X C V D cut copy paste duplicate, Del delete, Ctrl+T trim, Ctrl+L silence, Ctrl+Z undo\nCtrl+1 2 3 zoom, Ctrl+E zoom to selection, Ctrl+Shift+F fit, Ctrl+wheel zooms at the pointer\nEffects work on the selection, or on everything"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.audio.is_empty() && self.others.is_empty() {
            return vec![];
        }
        let strips = self.all_strips();
        let info = serde_json::json!({ "name": self.name, "tracks": strips, "at": self.at });
        let mut out = vec![("wave.json".to_string(), serde_json::to_vec(&info).unwrap_or_default())];
        let mut sounds: Vec<&Arc<Vec<f32>>> = self.others.iter().map(|t| &t.audio).collect();
        sounds.insert(self.at.min(sounds.len()), &self.audio);
        for (i, audio) in sounds.into_iter().enumerate() {
            let file = if i == 0 { "wave.wav".to_string() } else { format!("wave_{i}.wav") };
            out.push((file, sfx::bank::wav_f32(&Pcm { data: (**audio).clone(), rate: self.rate as f32 })));
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = WaveEdit { rev, ..Default::default() };
        if let Some(pcm) = e.get("wave.wav").and_then(|b| sfx::bank::decode(b).ok()) {
            self.rate = pcm.rate.round() as u32;
            self.audio = Arc::new(pcm.data);
            let info = e.get("wave.json").and_then(|b| crate::project::parse::<serde_json::Value>(b)).unwrap_or_default();
            self.name = info["name"].as_str().unwrap_or("audio").to_string();
            let mut strips: Vec<Strip> = serde_json::from_value(info["tracks"].clone()).unwrap_or_default();
            if let Some(first) = strips.first() {
                self.strip = first.clone();
            }
            for (i, strip) in strips.drain(..).enumerate().skip(1).take(MOST_TRACKS - 1) {
                let name = format!("wave_{i}.wav");
                let audio = e.get(&name).and_then(|b| sfx::bank::decode(b).ok()).map(|p| p.data).unwrap_or_default();
                self.others.push(Track { strip, audio: Arc::new(audio), ..Default::default() });
            }
            self.switch_to(info["at"].as_u64().unwrap_or(0) as usize);
        }
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        self.stop();
        let rev = self.rev + 1;
        *self = WaveEdit { rev, ..Default::default() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let rate = 22_050.0f32;
        let data: Vec<f32> = (0..(rate * 3.0) as usize)
            .map(|i| {
                let t = i as f32 / rate;
                (t * 440.0 * std::f32::consts::TAU).sin() * (0.5 + 0.4 * (t * 5.0).sin()) * (1.0 - t / 3.2)
            })
            .collect();
        self.load("example", Pcm { data, rate });
        self.from = 22_050;
        self.to = 33_000;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/audio/tabs/wavedit/tests.rs"]
mod tests;
