use crate::gpu::Gpu;
use crate::modules::*;
use crate::ui::window;
use eframe::egui::{Align2, Color32, FontId, Rect, Sense, pos2, vec2};
#[allow(unused_imports)]
use eframe::egui_wgpu;
#[allow(unused_imports)]
use std::{any::Any, collections::HashMap, path::Path, sync::Mutex};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

mod arrange;
pub(crate) mod compile;
mod dsp;
mod engine;
pub(crate) mod export;
mod model;
mod roll;
mod sf2;
pub(crate) mod sfx;
mod sfxtab;
mod tracker;
mod webfmt;
use compile::*;
use dsp::*;
use engine::*;
use export::*;
use model::*;
use sfx::SfxParams;

pub fn new(_gpu: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(MusicTab { flavor: Flavor::Tracker, core: core() })
}
pub fn new_sfx() -> Box<dyn Tab> {
    Box::new(MusicTab { flavor: Flavor::Sfx, core: core() })
}
pub fn new_daw(_gpu: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(MusicTab { flavor: Flavor::Daw, core: core() })
}

thread_local! { static CORE: std::cell::RefCell<Option<std::rc::Rc<std::cell::RefCell<Music>>>> = const { std::cell::RefCell::new(None) }; }
fn core() -> std::rc::Rc<std::cell::RefCell<Music>> {
    CORE.with(|c| c.borrow_mut().get_or_insert_with(|| std::rc::Rc::new(std::cell::RefCell::new(Music::new()))).clone())
}
pub struct MusicTab {
    flavor: Flavor,
    core: std::rc::Rc<std::cell::RefCell<Music>>,
}
impl Tab for MusicTab {
    fn undo_step(&mut self, redo: bool) -> bool {
        let mut m = self.core.borrow_mut();
        m.set_flavor(self.flavor);
        if redo {
            m.do_redo()
        } else {
            m.do_undo()
        }
        true
    }
    fn forge_files(&mut self, stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        let mut m = self.core.borrow_mut();
        if self.flavor == Flavor::Sfx { m.sfx_forge_files() } else { m.forge_files(stem, cx) }
    }
    fn id(&self) -> &'static str {
        match self.flavor {
            Flavor::Tracker => "music",
            Flavor::Daw => "daw",
            Flavor::Sfx => "soundfx",
        }
    }
    fn help(&self) -> &'static str {
        if self.flavor == Flavor::Sfx {
            "Pick a kind on the left (Coin, Laser, Explosion…): every click rolls a new one. Mutate makes a close variation, Back returns to the one before. A sound an instrument uses is copied first, not rolled over\nShape it with the sliders; tick a lock to keep a slider while rolling\nSpace or a click on the wave plays it\nKeep a copy builds a set; Export writes WAV files. Send to sound bank makes it usable in Rig, Model and Audio. Use as instrument plays it as notes"
        } else if self.flavor == Flavor::Tracker {
            self.core.borrow().help()
        } else {
            "Space - play / stop from the cursor      click the ruler - move the cursor, drag the ruler - loop region\nARRANGE: drag sounds from the left list onto audio tracks; drag clips to move (also to another audio track), drag their edges to trim\nS - split the selected clip at the cursor      Ctrl+D - duplicate the clip / the selected bars of an instrument track      Delete - delete\nDouble-click an instrument track - open it in the piano roll      wheel - scroll tracks, Shift+wheel - scroll time, Ctrl+wheel - zoom\n● rec on an audio track - record from the Studio's microphone while the song plays\nCtrl+Z / Ctrl+Shift+Z - undo / redo (shared with the Tracker)"
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "music_track_name");
        }
        let mut m = self.core.borrow_mut();
        m.set_flavor(self.flavor);
        m.ui(ui, cx);
    }
    fn open_path_active(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        let mut m = self.core.borrow_mut();
        m.set_flavor(self.flavor);
        if self.flavor == Flavor::Daw && m.view == View::Arrange && crate::sfx::ui::is_audio(p) {
            match crate::sfx::bank().add_path(p) {
                Ok(id) => {
                    crate::sfx::bank().file_as(id, "import", "Imported");
                    m.place_clips(&[id]);
                }
                Err(e) => m.status = format!("Could not import: {e}"),
            }
            return true;
        }
        m.open_path(p, cx)
    }
    fn open_path(&mut self, p: &std::path::Path, cx: &mut TabCtx) -> bool {
        if self.flavor == Flavor::Tracker { self.core.borrow_mut().open_path(p, cx) } else { false }
    }
    fn save_entries(&self, cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.flavor == Flavor::Tracker { self.core.borrow().save_entries(cx) } else { vec![] }
    }
    fn load_entries(&mut self, e: &std::collections::HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        if self.flavor == Flavor::Tracker {
            self.core.borrow_mut().load_entries(e, cx);
        } else if self.flavor == Flavor::Sfx
            && let Some(b) = e.get("soundfx.json")
        {
            self.core.borrow_mut().load_old_sfx(b, true);
        }
    }
    fn reset(&mut self, cx: &mut TabCtx) -> bool {
        if self.flavor == Flavor::Tracker { self.core.borrow_mut().reset(cx) } else { true }
    }
    fn on_hide(&mut self, _ctx: &egui::Context) {
        if self.flavor == Flavor::Sfx {
            crate::sfx::play::stop();
        }
        let mut m = self.core.borrow_mut();
        let si = m.song_id.as_ref().and_then(|id| m.d.songs.iter().position(|s| &s.id == id));
        if let (Some(si), Some(ti)) = (si, m.arr.rec.as_ref().map(|r| r.1)) {
            m.toggle_track_rec(si, ti);
        }
        if m.playing() {
            m.stop();
        }
    }
    fn revision(&self) -> Option<u64> {
        if self.flavor == Flavor::Tracker { self.core.borrow().revision() } else { Some(0) }
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        if self.flavor == Flavor::Tracker { self.core.borrow().assets() } else { vec![] }
    }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        if self.flavor == Flavor::Tracker {
            self.core.borrow_mut().test_scenario(cx);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Song,
    Arrange,
    Mixer,
    Inst,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flavor {
    Tracker,
    Daw,
    Sfx,
}
struct ExpOpts {
    sr: u32,
    tail: f32,
    norm: bool,
    loop_trim: bool,
    mark_loop: bool,
}
struct Job {
    rx: mpsc::Receiver<anyhow::Result<String>>,
    label: String,
}
enum Confirm {
    Song(String),
    Inst(String),
    Asset(String),
}
#[derive(Default)]
struct Flags {
    changed: bool,
    commit: bool,
}

pub struct Music {
    eng: Option<Engine>,
    eng_rx: Option<mpsc::Receiver<Engine>>,
    lib: Library,
    d: MusicData,
    view: View,
    song_id: Option<String>,
    inst_id: Option<String>,
    loop_on: bool,
    metro: bool,
    octave: i32,
    trk: tracker::TrackerUi,
    roll: roll::RollUi,
    trk_id: egui::Id,
    roll_id: egui::Id,
    undo: Vec<String>,
    redo: Vec<String>,
    last_snap: String,
    play_rows: Vec<(f64, usize, usize)>,
    play_bpm: f32,
    sfx_id: Option<String>,
    sx: sfxtab::SfxUi,
    flavor: Flavor,
    views: [(View, Option<String>); 3],
    arr: arrange::ArrUi,
    relink_ii: Option<usize>,
    wav_si: Option<usize>,
    all_zip: Option<bool>,
    preset_filter: String,
    sample_wave: Option<(String, Vec<(f32, f32)>)>,
    exp: ExpOpts,
    status: String,
    job: Option<Job>,
    progress: Arc<AtomicU32>,
    confirm: Option<Confirm>,
    rt_cache: std::collections::HashMap<String, (Instrument, Option<SfxEntry>, Arc<InstRt>)>,
    was_playing: bool,
    audio: AudioPrefs,
    devices: Vec<(String, String)>,
    snap: std::sync::Mutex<(u64, Option<Arc<AssetSnap>>)>,
    export_open: bool,
    audio_open: bool,
    lib_tab: u8,
}
type AssetSnap = (MusicData, std::collections::HashMap<String, Arc<Vec<u8>>>);
fn audio_prefs_path() -> Option<std::path::PathBuf> {
    let test = std::env::var("KILN_AUDIO").is_ok_and(|v| v == "off")
        || crate::dev_env("KILN_INPUT").is_ok()
        || crate::dev_env("KILN_SCENARIO").is_ok();
    crate::shell::data_dir(test).map(|d| d.join("music_audio.json"))
}

use crate::modules::audio::tabs::studio::kit;
use crate::theme::{ACCENT, DANGER, DECORATION, DOCK, INFO, SUCCESS};
fn panel_bg() -> Color32 {
    DOCK
}

impl Music {
    fn new() -> Self {
        let mut m = Music {
            eng: None,
            eng_rx: None,
            lib: Library::default(),
            d: MusicData::default(),
            view: View::Song,
            song_id: None,
            inst_id: None,
            loop_on: true,
            metro: false,
            octave: 4,
            trk: tracker::TrackerUi::default(),
            roll: roll::RollUi::default(),
            trk_id: egui::Id::unique("music_tracker"),
            roll_id: egui::Id::unique("music_roll"),
            undo: vec![],
            redo: vec![],
            last_snap: String::new(),
            play_rows: vec![],
            play_bpm: 120.0,
            flavor: Flavor::Tracker,
            views: [(View::Song, None), (View::Arrange, None), (View::Song, None)],
            arr: Default::default(),
            relink_ii: None,
            wav_si: None,
            all_zip: None,
            sfx_id: None,
            sx: Default::default(),
            preset_filter: String::new(),
            sample_wave: None,
            exp: ExpOpts { sr: 44100, tail: 2.0, norm: true, loop_trim: false, mark_loop: true },
            status: String::new(),
            job: None,
            progress: Arc::new(AtomicU32::new(0)),
            confirm: None,
            rt_cache: Default::default(),
            was_playing: false,
            audio: audio_prefs_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(),
            devices: vec![],
            snap: Default::default(),
            export_open: false,
            audio_open: false,
            lib_tab: 0,
        };
        keyboard_owner(m.trk_id);
        keyboard_owner(m.roll_id);
        m.seed_new();
        m.last_snap = m.snapshot();
        m
    }
    fn seed_new(&mut self) {
        self.d.instruments = starter_instruments();
        self.d.sfx = starter_sfx();
        self.ensure_data();
    }
    fn mode(&self) -> Mode {
        if self.flavor == Flavor::Daw { Mode::Roll } else { Mode::Tracker }
    }
    fn set_flavor(&mut self, f: Flavor) {
        if f == self.flavor {
            return;
        }
        let (o, n) = (self.flavor as usize, f as usize);
        self.views[o] = (self.view, self.song_id.clone());
        self.flavor = f;
        let (v, sid) = self.views[n].clone();
        self.view = v;
        self.song_id = sid;
        self.roll.sel.clear();
        self.ensure_data();
    }
    fn ensure_data(&mut self) {
        if self.d.instruments.is_empty() {
            self.d.instruments = starter_instruments();
        }
        let mode = self.mode();
        if !self.song_id.as_ref().is_some_and(|id| self.d.songs.iter().any(|s| &s.id == id && s.mode == mode)) {
            self.song_id = self.d.songs.iter().find(|s| s.mode == mode).map(|s| s.id.clone());
        }
        if !self.inst_id.as_ref().is_some_and(|id| self.d.instruments.iter().any(|s| &s.id == id)) {
            self.inst_id = self.d.instruments.first().map(|s| s.id.clone());
        }
    }
    fn eng(&mut self) -> &mut Engine {
        if self.eng.is_none() {
            if let Some(rx) = self.eng_rx.take() {
                self.eng = rx.recv().ok();
            }
        }
        let a = self.audio.clone();
        self.eng.get_or_insert_with(|| Engine::with_prefs(&a))
    }
    fn pump_engine(&mut self) {
        if self.eng.is_none() {
            match &self.eng_rx {
                None => self.eng_rx = Some(Engine::spawn(&self.audio)),
                Some(rx) => match rx.try_recv() {
                    Ok(e) => {
                        self.eng = Some(e);
                        self.eng_rx = None;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.eng_rx = None;
                        self.eng = Some(Engine::with_prefs(&AudioPrefs::default()));
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                },
            }
        }
        let fault = self.eng.as_ref().and_then(|e| e.take_fault());
        if let Some(f) = fault {
            if let Some(e) = self.eng.as_mut() {
                e.send(Cmd::Stop);
            }
            self.eng = None;
            self.rt_cache.clear();
            self.was_playing = false;
            notify(Level::Error, format!("Audio device error: {f}. Playback stopped; audio restarts automatically."));
        }
        if let Some(e) = self.eng.as_mut() {
            e.collect_garbage();
        }
    }
    fn song_idx(&self) -> Option<usize> {
        let id = self.song_id.as_ref()?;
        self.d.songs.iter().position(|s| &s.id == id)
    }
    fn inst_idx(&self) -> Option<usize> {
        let id = self.inst_id.as_ref()?;
        self.d.instruments.iter().position(|s| &s.id == id)
    }
    fn snapshot(&self) -> String {
        serde_json::to_string(&self.d).unwrap_or_default()
    }
    fn commit(&mut self) {
        let s = self.snapshot();
        if s != self.last_snap {
            let prev = std::mem::replace(&mut self.last_snap, s);
            self.undo.push(prev);
            self.redo.clear();
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
    }
    fn restore(&mut self, s: &str) {
        if let Ok(d) = serde_json::from_str::<MusicData>(s) {
            self.d = d;
            self.ensure_data();
            if let Some(i) = self.song_idx() {
                if let Some(t) = &self.d.songs[i].tr {
                    self.trk.clamp(t);
                }
            }
        }
    }
    fn do_undo(&mut self) {
        if let Some(p) = self.undo.pop() {
            let cur = std::mem::replace(&mut self.last_snap, p.clone());
            self.redo.push(cur);
            self.restore(&p);
        }
    }
    fn do_redo(&mut self) {
        if let Some(n) = self.redo.pop() {
            let cur = std::mem::replace(&mut self.last_snap, n.clone());
            self.undo.push(cur);
            self.restore(&n);
        }
    }

    fn rt_for(&mut self, idx: usize) -> Option<Arc<InstRt>> {
        let inst = self.d.instruments.get(idx)?.clone();
        let sr = self.eng().sample_rate;
        let sfx = inst.p.sfx.as_ref().and_then(|id| self.d.sfx.iter().find(|s| &s.id == id)).cloned();
        if let Some((i, s, rt)) = self.rt_cache.get(&inst.id) {
            if *i == inst && *s == sfx {
                return Some(rt.clone());
            }
        }
        let rt = self.lib.runtime(&inst, &self.d.sfx, sr);
        self.rt_cache.insert(inst.id.clone(), (inst, sfx, rt.clone()));
        Some(rt)
    }
    fn audition(&mut self, inst_idx: usize, midi: i32, dur: f32, vel: f32) {
        let Some(rt) = self.rt_for(inst_idx) else { return };
        let ev = NoteEv::new(0.0, dur, midi, vel.clamp(0.02, 1.0), 1.0, &[], rt, 0);
        self.eng().send(Cmd::Audition(ev));
    }
    fn play(&mut self, from_secs: Option<f64>, from_row: Option<(usize, usize)>) {
        let Some(si) = self.song_idx() else {
            self.status = "Create or select a song first".into();
            return;
        };
        let song = self.d.songs[si].clone();
        let sr = self.eng().sample_rate;
        let rt = self.lib.runtimes(&self.d.instruments, &self.d.sfx, sr);
        let comp = compile_song(&song, &self.d.instruments, &rt);
        let mut from = from_secs.unwrap_or(0.0);
        if let Some((o, r)) = from_row {
            if let Some(p) = comp.rows.iter().find(|p| p.op == o && p.row == r) {
                from = p.t;
            }
        } else if from_secs.is_none() && song.mode == Mode::Roll {
            from = self.roll.start as f64 * 60.0 / song.bpm as f64;
        }
        self.play_rows = comp.rows.iter().map(|r| (r.t, r.op, r.row)).collect();
        self.play_bpm = song.bpm;
        let lp = if self.loop_on { Some(comp.loop_.unwrap_or((0.0, comp.length))) } else { None };
        let (metro, shared) = {
            let e = self.eng();
            (e.shared.metro.load(Ordering::Relaxed), e.shared.clone())
        };
        let _ = metro;
        shared.set_mix(&song);
        let p = SongPlayer::new(
            sr as f32,
            comp.per_track(),
            comp.length,
            lp,
            comp.beat_len,
            shared,
            &PlayOpts { from, looping: self.loop_on, parallel: false, voices_per_track: 48, block: 2048, tail: 2.0 },
        );
        let metro = self.metro;
        let e = self.eng();
        e.set_metronome(metro);
        if !e.send(Cmd::Play(p)) {
            self.status = "Audio queue full".into();
        }
    }
    fn stop(&mut self) {
        if self.eng.is_some() {
            self.eng().send(Cmd::Stop);
        }
    }
    fn playing(&self) -> bool {
        self.eng.as_ref().is_some_and(|e| e.playing())
    }
    fn toggle_play(&mut self) {
        if self.playing() {
            self.stop();
        } else {
            self.play(None, None);
        }
    }
    fn position(&self) -> f64 {
        self.eng.as_ref().map_or(0.0, |e| e.shared.position())
    }

    fn new_song(&mut self, mode: Mode) {
        let s = if mode == Mode::Tracker {
            new_tracker_song("New tracker song", 8)
        } else {
            new_roll_song("New song", &self.d.instruments.first().map(|i| i.id.clone()).unwrap_or_default())
        };
        self.song_id = Some(s.id.clone());
        self.d.songs.push(s);
        self.view = if mode == Mode::Roll { View::Arrange } else { View::Song };
        self.trk = tracker::TrackerUi::default();
        self.roll.track = 0;
        self.roll.sel.clear();
        self.commit();
    }
    fn load_demos(&mut self) {
        let (a, b) = (demo_tracker(&self.d.instruments), demo_roll(&self.d.instruments));
        self.song_id = Some(if self.flavor == Flavor::Tracker { a.id.clone() } else { b.id.clone() });
        self.d.songs.push(a);
        self.d.songs.push(b);
        self.view = View::Song;
        self.trk = tracker::TrackerUi::default();
        self.commit();
        self.status = "Added two demo songs - press Space to play".into();
    }
    fn convert(&mut self, mode: Mode) {
        let Some(si) = self.song_idx() else { return };
        self.stop();
        let s = self.d.songs[si].clone();
        let mut c = s.clone();
        c.id = uid("g");
        if mode == Mode::Roll {
            c.mode = Mode::Roll;
            c.roll = Some(tracker_to_roll(&s, &self.d.instruments));
            c.tr = None;
            c.name = format!("{} (roll)", s.name);
        } else {
            c.mode = Mode::Tracker;
            c.tr = Some(roll_to_tracker(&s, &self.d.instruments, 4));
            c.roll = None;
            c.name = format!("{} (tracker)", s.name);
        }
        let other = if mode == Mode::Roll { Flavor::Daw } else { Flavor::Tracker };
        self.views[other as usize] = (View::Song, Some(c.id.clone()));
        self.d.songs.push(c);
        self.commit();
        request_tab(if mode == Mode::Roll { "daw" } else { "music" });
        self.status = format!("Copied to the {} - original kept", if mode == Mode::Roll { "Arrange" } else { "Compose" });
    }
    fn delete_inst(&mut self, id: &str) {
        if self.d.instruments.len() <= 1 {
            self.status = "Keep at least one instrument".into();
            return;
        }
        let Some(idx) = self.d.instruments.iter().position(|i| i.id == id) else { return };
        self.d.instruments.remove(idx);
        let first = self.d.instruments[0].id.clone();
        for s in self.d.songs.iter_mut() {
            if let Some(t) = &mut s.tr {
                for p in t.patterns.iter_mut() {
                    for ch in p.ch.iter_mut() {
                        for c in ch.iter_mut() {
                            if let Some(i) = c.i {
                                if i == idx {
                                    c.i = Some(0);
                                } else if i > idx {
                                    c.i = Some(i - 1);
                                }
                            }
                        }
                    }
                }
            }
            if let Some(r) = &mut s.roll {
                for t in r.tracks.iter_mut() {
                    if t.inst == id {
                        t.inst = first.clone();
                    }
                }
            }
        }
        self.ensure_data();
        self.inst_id = Some(first);
        self.commit();
    }
    fn add_inst(&mut self, i: Instrument) {
        self.inst_id = Some(i.id.clone());
        self.d.instruments.push(i);
        self.view = View::Inst;
        self.commit();
    }
    fn import_sf2_bytes(&mut self, name: &str, bytes: Vec<u8>) {
        match sf2::Sf2::parse(&bytes) {
            Ok(sf) => {
                let h = self.lib.add_bytes(bytes.clone());
                if !self.d.assets.iter().any(|a| a.hash == h) {
                    self.d.assets.push(Asset { hash: h.clone(), name: name.into(), size: bytes.len(), kind: "sf2".into() });
                }
                let stem = name.trim_end_matches(".sf2").trim_end_matches(".SF2");
                let mut i = default_inst(InstType::Sf2, Some(stem));
                i.p.hash = Some(h);
                i.p.file = name.into();
                i.p.preset = 0;
                i.p.pname = sf.presets.first().map(|p| p.name.clone()).unwrap_or_default();
                i.p.gm_program = sf.presets.first().map_or(0, |p| p.preset as u8);
                self.status = format!("SoundFont loaded: {} presets, {} samples", sf.presets.len(), sf.n_samples);
                self.add_inst(i);
            }
            Err(e) => self.status = format!("SF2 import failed: {e}"),
        }
    }
    fn import_sample_bytes(&mut self, name: &str, bytes: Vec<u8>) {
        match crate::audio::decode::decode_audio(&bytes) {
            Ok((pcm, rate)) => {
                let h = self.lib.add_bytes(bytes.clone());
                if !self.d.assets.iter().any(|a| a.hash == h) {
                    self.d.assets.push(Asset { hash: h.clone(), name: name.into(), size: bytes.len(), kind: "sample".into() });
                }
                let stem = name.rsplit_once('.').map_or(name, |x| x.0);
                let mut i = default_inst(InstType::Sample, Some(stem));
                i.p.hash = Some(h);
                i.p.file = name.into();
                i.p.loop_end = pcm.len() as f32 / rate;
                self.status = format!("Sample loaded ({:.2} s)", pcm.len() as f32 / rate);
                self.add_inst(i);
            }
            Err(e) => self.status = format!("Sample import failed: {e}"),
        }
    }
    fn import_song_file(&mut self, bytes: &[u8]) {
        let v: serde_json::Value = match serde_json::from_slice(bytes) {
            Ok(v) => v,
            Err(e) => {
                self.status = format!("Import failed: {e}");
                return;
            }
        };
        if v.get("kilnMusic").is_some() {
            match webfmt::parse_song_file(&v) {
                Ok((mut s, finsts, sfx)) => {
                    for x in sfx {
                        if !self.d.sfx.iter().any(|y| y.id == x.id) {
                            self.d.sfx.push(x);
                        }
                    }
                    let mut map = vec![];
                    for i in finsts {
                        let pos = match self.d.instruments.iter().position(|x| x.id == i.id) {
                            Some(p) => p,
                            None => {
                                self.d.instruments.push(i);
                                self.d.instruments.len() - 1
                            }
                        };
                        map.push(pos);
                    }
                    if let Some(t) = &mut s.tr {
                        for p in t.patterns.iter_mut() {
                            for ch in p.ch.iter_mut() {
                                for c in ch.iter_mut() {
                                    if let Some(i) = c.i {
                                        c.i = Some(map.get(i).copied().unwrap_or(0));
                                    }
                                }
                            }
                        }
                    }
                    s.id = uid("g");
                    self.song_id = Some(s.id.clone());
                    self.d.songs.push(s);
                    self.commit();
                    self.status = "Song imported".into();
                }
                Err(e) => self.status = format!("Import failed: {e}"),
            }
        } else if v.get("kilnInstrument").is_some() {
            match webfmt::parse_instrument_file(&v) {
                Ok((mut i, sfx)) => {
                    if let Some(x) = sfx {
                        if !self.d.sfx.iter().any(|y| y.id == x.id) {
                            self.d.sfx.push(x);
                        }
                    }
                    if self.d.instruments.iter().any(|x| x.id == i.id) {
                        i.id = uid("i");
                    }
                    self.status = format!("Instrument \"{}\" imported", i.name);
                    self.add_inst(i);
                }
                Err(e) => self.status = format!("Import failed: {e}"),
            }
        } else if v.get("kilnSfx").is_some() {
            match webfmt::parse_sfx_file(&v) {
                Ok(x) => {
                    self.sfx_id = Some(x.id.clone());
                    self.status = format!("Sound \"{}\" imported", x.name);
                    self.d.sfx.push(x);
                    self.commit();
                    request_tab("soundfx");
                }
                Err(e) => self.status = format!("Import failed: {e}"),
            }
        } else if v.get("music").is_some() || v.get("songs").is_some() {
            match webfmt::parse_project_music(&v) {
                Ok((d, assets)) => {
                    self.stop();
                    self.d = d;
                    for (h, b) in assets {
                        self.lib.bytes.insert(h.clone(), Arc::new(b));
                        self.lib.forget(&h);
                    }
                    self.rt_cache.clear();
                    self.song_id = None;
                    self.inst_id = None;
                    self.ensure_data();
                    self.trk = tracker::TrackerUi::default();
                    self.roll = roll::RollUi::default();
                    self.sfx_id = None;
                    self.commit();
                    self.status = format!(
                        "Web project music opened: {} songs, {} instruments, {} sounds",
                        self.d.songs.len(),
                        self.d.instruments.len(),
                        self.d.sfx.len()
                    );
                }
                Err(e) => self.status = format!("Import failed: {e}"),
            }
        } else {
            self.status = "Import failed: not a KILN music file".into();
        }
    }
    fn song_file_bytes(&self, s: &Song) -> Vec<u8> {
        let used: std::collections::HashSet<usize> = match (&s.tr, &s.roll) {
            (Some(t), _) if s.mode == Mode::Tracker => t.patterns.iter().flat_map(|p| p.ch.iter().flatten()).filter_map(|c| c.i).collect(),
            (_, Some(r)) => r.tracks.iter().filter_map(|t| self.d.instruments.iter().position(|i| i.id == t.inst)).collect(),
            _ => Default::default(),
        };
        let insts: Vec<&Instrument> = if s.mode == Mode::Tracker {
            self.d.instruments.iter().collect()
        } else {
            self.d.instruments.iter().enumerate().filter(|(i, _)| used.contains(i)).map(|x| x.1).collect()
        };
        let sfx: Vec<&SfxEntry> = self.d.sfx.iter().filter(|x| insts.iter().any(|i| i.p.sfx.as_deref() == Some(&x.id))).collect();
        serde_json::to_vec_pretty(&webfmt::song_file(s, &insts, &sfx)).unwrap_or_default()
    }

    fn spawn_job(&mut self, label: &str, f: impl FnOnce(&AtomicU32) -> anyhow::Result<String> + Send + 'static) {
        if self.job.is_some() {
            self.status = "An export is already running".into();
            return;
        }
        let (tx, rx) = mpsc::channel();
        let prog = self.progress.clone();
        prog.store(0, Ordering::Relaxed);
        std::thread::spawn(move || {
            let _ = tx.send(f(&prog));
        });
        self.job = Some(Job { rx, label: label.into() });
        self.status = format!("{label}…");
    }
    fn poll_job(&mut self) {
        let Some(j) = &self.job else { return };
        match j.rx.try_recv() {
            Ok(r) => {
                self.status = match r {
                    Ok(s) => s,
                    Err(e) => format!("{} failed: {e}", j.label),
                };
                self.job = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.status = format!("{} failed: the export worker stopped unexpectedly", j.label);
                self.job = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    fn render_inputs(&mut self) -> (Vec<Instrument>, Vec<Arc<InstRt>>, Vec<SfxEntry>) {
        let sr = self.exp.sr;
        let rt = self.lib.runtimes(&self.d.instruments, &self.d.sfx, sr);
        (self.d.instruments.clone(), rt, self.d.sfx.clone())
    }
    fn poll_dialogs(&mut self) {
        use crate::ui::files;
        if let Some(p) = files::take("mus_relink") {
            if let Some(ii) = self.relink_ii.take() {
                if ii < self.d.instruments.len() {
                    let is_sf = self.d.instruments[ii].ty == InstType::Sf2;
                    if let Ok(b) = std::fs::read(&p) {
                        let h = self.lib.add_bytes(b.clone());
                        if let Some(old) = self.d.instruments[ii].p.hash.clone() {
                            self.lib.forget(&old);
                        }
                        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                        if !self.d.assets.iter().any(|a| a.hash == h) {
                            self.d.assets.push(Asset {
                                hash: h.clone(),
                                name: name.clone(),
                                size: b.len(),
                                kind: if is_sf { "sf2" } else { "sample" }.into(),
                            });
                        }
                        self.d.instruments[ii].p.hash = Some(h);
                        self.d.instruments[ii].p.file = name;
                        self.commit();
                    }
                }
            }
        }
        if let Some(p) = files::take("mus_sf2") {
            self.open_sf2_path(&p);
        }
        if let Some(p) = files::take("mus_sample") {
            self.open_sample_path(&p);
        }
        if let Some(p) = files::take("mus_song_import") {
            if let Ok(b) = std::fs::read(&p) {
                self.import_song_file(&b);
            }
        }
        if let Some(path) = files::take("mus_wav") {
            if let Some(si) = self.wav_si.take() {
                self.export_wav_to(si, path);
            }
        }
        if let Some(t) = files::take("mus_all") {
            if let Some(zip) = self.all_zip.take() {
                self.export_all_to(zip, t);
            }
        }
    }
    fn export_wav(&mut self, si: usize) {
        let n = format!("{}.wav", slug(&self.d.songs[si].name));
        self.wav_si = Some(si);
        crate::ui::files::ask_save("mus_wav", move || crate::ui::files::Dialog::new().set_file_name(&n).add_filter("WAV", &["wav"]));
    }
    fn export_wav_to(&mut self, si: usize, path: std::path::PathBuf) {
        let Some(song) = self.d.songs.get(si).cloned() else { return };
        let (insts, rt, _) = self.render_inputs();
        let o = RenderOpts { sr: self.exp.sr, tail: self.exp.tail as f64, normalize: self.exp.norm, loop_trim: self.exp.loop_trim };
        let mark = self.exp.mark_loop;
        self.spawn_job("Rendering WAV", move |pr| {
            let t = Instant::now();
            let r = write_song_wav(&song, &insts, &rt, &o, mark, &path, Some(pr))?;
            Ok(format!("Wrote {} - {:.1} s of audio rendered in {:.2} s{}", path.display(), r.0, t.elapsed().as_secs_f64(), r.1))
        });
    }
    fn export_all(&mut self, zip: bool) {
        self.all_zip = Some(zip);
        if zip {
            crate::ui::files::ask_save("mus_all", || {
                crate::ui::files::Dialog::new().set_file_name("kiln_audio.zip").add_filter("zip", &["zip"])
            });
        } else {
            crate::ui::files::export_folder("mus_all", || crate::ui::files::Dialog::new().set_title("Pick the Godot project folder"));
        }
    }
    fn export_all_to(&mut self, zip: bool, target: std::path::PathBuf) {
        let (insts, rt, sfxl) = self.render_inputs();
        let songs = self.d.songs.clone();
        let o = RenderOpts { sr: self.exp.sr, tail: self.exp.tail as f64, normalize: self.exp.norm, loop_trim: self.exp.loop_trim };
        let mark = self.exp.mark_loop;
        self.spawn_job("Exporting everything", move |pr| {
            let t = Instant::now();
            let n = export_everything(&songs, &insts, &rt, &sfxl, &o, mark, &target, zip, pr)?;
            Ok(format!("Wrote {n} files to {} in {:.2} s", target.display(), t.elapsed().as_secs_f64()))
        });
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let daw = self.flavor == Flavor::Daw;
        let mut view = self.view;
        let mut act: Option<&'static str> = None;
        let views: &[(View, &str, &str)] = if daw {
            &[
                (View::Arrange, "Tracks", "Tracks with clips on a timeline: instrument tracks and audio tracks"),
                (View::Song, "Piano roll", "The notes of the selected instrument track"),
                (View::Mixer, "Mixer", "Volume, pan, reverb and delay per track, and the master effects"),
                (View::Inst, "Instruments", "Edit the selected instrument: synth, SoundFont, sample, drums"),
            ]
        } else {
            &[
                (View::Song, "Patterns", "The pattern grid: rows x channels, typed from the keyboard"),
                (View::Mixer, "Mixer", "Volume, pan, reverb and delay per channel, and the master effects"),
                (View::Inst, "Instruments", "Edit the selected instrument: synth, SoundFont, sample, drums"),
            ]
        };
        let si = self.song_idx();
        let song_name = si.map_or("No song".to_string(), |i| self.d.songs[i].name.clone());
        let playing = self.playing();
        let pos = self.position();
        let recording = self.arr.rec.is_some();
        let (lcd_main, lcd_sub) = {
            let t = format!("{}:{:04.1}", (pos / 60.0) as u32, pos % 60.0);
            match si.map(|i| &self.d.songs[i]) {
                Some(s) if s.mode == Mode::Roll => {
                    let r = s.roll.as_ref();
                    let bpb = r.map_or(4.0, |r| r.ts[0] as f64 * 4.0 / r.ts[1].max(1) as f64);
                    let beats = pos * s.bpm as f64 / 60.0;
                    (t, format!("BAR {}  BEAT {}", (beats / bpb) as u32 + 1, (beats % bpb) as u32 + 1))
                }
                Some(_) => {
                    let k = self.play_rows.partition_point(|r| r.0 <= pos);
                    let (o, r) =
                        if playing && k > 0 { (self.play_rows[k - 1].1, self.play_rows[k - 1].2) } else { (self.trk.ord, self.trk.row) };
                    (t, format!("ORDER {o:02X}  ROW {r:02X}"))
                }
                None => (t, String::new()),
            }
        };
        let mut bpm = si.map(|i| self.d.songs[i].bpm);
        let (mut loop_on, mut metro) = (self.loop_on, self.metro);
        let peaks = self.eng.as_ref().map(|e| e.shared.peaks());
        let note: String = self.eng.as_ref().map_or_else(
            || if self.eng_rx.is_some() { "Starting audio…".to_string() } else { "Audio starts with the first play".to_string() },
            |e| e.note.clone(),
        );
        let ok = self.eng.as_ref().is_some_and(|e| e.device.is_some());
        let starting = self.eng_rx.is_some();
        let (can_undo, can_redo) = (!self.undo.is_empty(), !self.redo.is_empty());
        let can_rec = daw && view == View::Arrange && si.is_some();
        let mut bpm_commit = false;
        let mut act_r: Option<&'static str> = None;
        kit::bar3(
            ui,
            if daw { "daw_top" } else { "mus_top" },
            |ui| {
                let r = ui
                    .add(crate::theme::kit::Button::new(egui::RichText::new(format!("{song_name}  ▾")).strong()).min_size(vec2(0.0, 28.0)))
                    .on_hover_text("Songs: pick, rename, new, duplicate, delete");
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.song_menu_items(ui));
                ui.add_space(4.0);
                crate::theme::segmented(ui, &mut view, views);
            },
            |ui| {
                if kit::icon_button(ui, "Back to the start", kit::draw_rewind).clicked() {
                    act = Some("rewind");
                }
                if kit::play_button(ui, playing, 32.0, "Space - play / stop").clicked() {
                    act = Some("play");
                }
                if can_rec
                    && kit::record_button(
                        ui,
                        recording,
                        32.0,
                        "Record from the microphone onto the selected audio track (a new audio track if it is an instrument track)",
                    )
                    .clicked()
                {
                    act = Some("rec");
                }
                if crate::theme::tool_button(ui, "loop", loop_on, "Loop", "", "Repeat the loop region (or the whole song)").clicked() {
                    loop_on = !loop_on;
                }
                if kit::icon_toggle(ui, metro, "Metronome", kit::draw_metronome).clicked() {
                    metro = !metro;
                }
                kit::lcd(ui, &lcd_main, &lcd_sub, 124.0);
                if let Some(b) = bpm.as_mut() {
                    let r = ui
                        .add(crate::theme::drag_value(b).range(30..=300).speed(0.5).max_decimals(0).suffix(" bpm"))
                        .on_hover_text("Tempo (beats per minute)");
                    bpm_commit = r.drag_stopped() || r.lost_focus();
                }
                if let Some((l, r)) = peaks {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        kit::mini_meter(ui, l, 46.0);
                        kit::mini_meter(ui, r, 46.0);
                    });
                }
            },
            |ui| {
                if crate::theme::primary_button(ui, "export", "Export", "WAV, MIDI or everything at once for your game").clicked() {
                    act_r = Some("export");
                }
                crate::theme::more_menu(ui, "More: undo, import, audio device", |ui| {
                    if ui
                        .add_enabled(can_undo, crate::theme::kit::Button::new("Undo").shortcut_text("Ctrl+Z"))
                        .on_disabled_hover_text("Nothing to undo yet")
                        .clicked()
                    {
                        act_r = Some("undo");
                        ui.close();
                    }
                    if ui
                        .add_enabled(can_redo, crate::theme::kit::Button::new("Redo").shortcut_text("Ctrl+Shift+Z"))
                        .on_disabled_hover_text("Nothing to redo")
                        .clicked()
                    {
                        act_r = Some("redo");
                        ui.close();
                    }
                    ui.separator();
                    if crate::theme::btn_any(ui, "Import a song, instrument or sound file…")
                        .on_hover_text("Kiln song / instrument / sound FX JSON, or a whole web project")
                        .clicked()
                    {
                        act_r = Some("import");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Add a SoundFont (.sf2)…").clicked() {
                        act_r = Some("sf2");
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Add a sample (.wav)…").clicked() {
                        act_r = Some("sample");
                        ui.close();
                    }
                    ui.separator();
                    if crate::theme::btn(ui, "Audio output device…").clicked() {
                        act_r = Some("audio");
                        ui.close();
                    }
                });
                let (rc, r) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                ui.painter().circle_filled(
                    rc.center(),
                    4.5,
                    if ok {
                        SUCCESS
                    } else if starting {
                        crate::theme::WARNING
                    } else {
                        crate::theme::TEXT_MUTED
                    },
                );
                r.on_hover_text(note);
            },
        );
        if view != self.view {
            self.view = view;
        }
        if loop_on != self.loop_on {
            self.loop_on = loop_on;
            if playing {
                let p = self.position();
                self.play(Some(p), None);
            }
        }
        if metro != self.metro {
            self.metro = metro;
            self.eng().set_metronome(metro);
        }
        if let (Some(i), Some(b)) = (si, bpm) {
            if (b.round() - self.d.songs[i].bpm).abs() > 0.01 {
                let old = self.d.songs[i].bpm;
                self.d.songs[i].bpm = b.round();
                if playing {
                    let p = self.position() * old as f64 / b.round().max(1.0) as f64;
                    self.play(Some(p), None);
                }
            }
            if bpm_commit {
                self.commit();
            }
        }
        let act = act.or(act_r);
        match act {
            Some("play") => self.toggle_play(),
            Some("rewind") => {
                self.roll.start = 0.0;
                self.trk.ord = 0;
                self.trk.row = 0;
                self.trk.scroll_to = true;
                if playing {
                    self.play(Some(0.0), None);
                }
            }
            Some("rec") => {
                if let Some(i) = si {
                    let t = self.arr.track;
                    self.toggle_track_rec(i, t);
                }
            }
            Some("export") => self.export_open = true,
            Some("undo") => self.do_undo(),
            Some("redo") => self.do_redo(),
            Some("import") => {
                crate::ui::files::pick("mus_song_import", || crate::ui::files::Dialog::new().add_filter("KILN song", &["json"]))
            }
            Some("sf2") => self.pick_sf2(),
            Some("sample") => self.pick_sample(),
            Some("audio") => self.audio_open = true,
            _ => {}
        }
    }

    fn song_menu_items(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(280.0);
        let mode = self.mode();
        let mut pick = None;
        let has = self.song_idx().is_some();
        crate::theme::section(ui, "Songs");
        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
            for s in self.d.songs.iter().filter(|s| s.mode == mode) {
                if ui
                    .add(crate::theme::kit::Button::selectable(self.song_id.as_deref() == Some(&s.id), &s.name).min_size(vec2(260.0, 24.0)))
                    .clicked()
                {
                    pick = Some(s.id.clone());
                }
            }
            if !self.d.songs.iter().any(|s| s.mode == mode) {
                ui.weak("No songs yet");
            }
        });
        if let Some(id) = pick {
            self.pick_song(id);
            ui.close();
            return;
        }
        if let Some(si) = self.song_idx() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Name");
                let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut self.d.songs[si].name).desired_width(200.0));
                if r.lost_focus() && r.changed() {
                    self.commit();
                }
            });
        }
        ui.separator();
        if crate::theme::btn(ui, "+ New song").clicked() {
            let m = self.mode();
            self.new_song(m);
            ui.close();
        }
        if ui.add_enabled(has, crate::theme::kit::Button::new("Duplicate")).on_disabled_hover_text("Make or pick a song first").clicked() {
            if let Some(si) = self.song_idx() {
                let mut c = self.d.songs[si].clone();
                c.id = uid("g");
                c.name += " copy";
                self.song_id = Some(c.id.clone());
                self.d.songs.push(c);
                self.commit();
            }
            ui.close();
        }
        if crate::theme::btn(ui, "Load the demo songs").clicked() {
            self.load_demos();
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(
                has,
                crate::theme::kit::Button::new(if self.flavor == Flavor::Tracker { "Copy to Arrange" } else { "Copy to Compose" }),
            )
            .on_disabled_hover_text("Make or pick a song first")
            .on_hover_text("A converted copy of this song, opened in the other view")
            .clicked()
        {
            self.convert(if self.flavor == Flavor::Tracker { Mode::Roll } else { Mode::Tracker });
            ui.close();
        }
        if ui
            .add_enabled(has, crate::theme::kit::Button::new("Bounce to the sound bank"))
            .on_disabled_hover_text("Make or pick a song first")
            .on_hover_text("Render this song into the project sound bank (usable in Record, Arrange, Rig 2D, Animate)")
            .clicked()
        {
            self.bounce();
            ui.close();
        }
        ui.separator();
        if crate::theme::btn_if(ui, has, "Delete song…").on_disabled_hover_text("Make or pick a song first").clicked() {
            if let Some(id) = &self.song_id {
                self.confirm = Some(Confirm::Song(id.clone()));
            }
            ui.close();
        }
    }
    fn pick_song(&mut self, id: String) {
        self.stop();
        self.song_id = Some(id);
        self.roll.track = 0;
        self.roll.sel.clear();
        {
            let (o, st) = (self.trk.octave, self.trk.step);
            self.trk = tracker::TrackerUi::default();
            self.trk.octave = o;
            self.trk.step = st;
        }
        if !matches!(self.view, View::Song | View::Arrange | View::Mixer) {
            self.view = if self.flavor == Flavor::Daw { View::Arrange } else { View::Song };
        }
    }

    fn library_panel(&mut self, ui: &mut egui::Ui) {
        if self.flavor == Flavor::Daw && self.view == View::Arrange {
            let mut t = self.lib_tab;
            crate::theme::segmented(
                ui,
                &mut t,
                &[
                    (0u8, "Sounds", "The project sound bank: drag a sound onto an audio track"),
                    (1u8, "Instruments", "Instruments for the instrument tracks"),
                ],
            );
            self.lib_tab = t;
            ui.add_space(6.0);
            if self.lib_tab == 0 {
                let si = self.song_idx().unwrap_or(0);
                self.sound_browser(ui, si);
                return;
            }
        }
        self.instruments_list(ui);
    }
    fn instruments_list(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Instruments").size(crate::theme::text::HEADING).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut add = None;
                let mut sf = false;
                let mut sm = false;
                crate::theme::kit::menu_button(ui, "+ Add", |ui| {
                    for ty in InstType::ALL {
                        if matches!(ty, InstType::Sf2 | InstType::Sample | InstType::Sfx) {
                            continue;
                        }
                        if crate::theme::btn_any(ui, ty.label()).clicked() {
                            add = Some(ty);
                            ui.close();
                        }
                    }
                    ui.separator();
                    crate::theme::kit::menu_button(ui, "From the sound bank", |ui| {
                        let names = crate::sfx::bank().names();
                        egui::ScrollArea::vertical().max_height(300.0).min_scrolled_height(240.0).show(ui, |ui| {
                            for (id, n) in names {
                                if crate::theme::btn_any(ui, n).clicked() {
                                    self.bank_insts(&[id]);
                                    ui.close();
                                }
                            }
                        });
                    });
                    if crate::theme::btn(ui, "SoundFont (.sf2)…").clicked() {
                        sf = true;
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Sample (.wav)…").clicked() {
                        sm = true;
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Generated SFX (pitched)").clicked() {
                        add = Some(InstType::Sfx);
                        ui.close();
                    }
                });
                if let Some(ty) = add {
                    let mut i = default_inst(ty, None);
                    if ty == InstType::Sfx {
                        i.p.sfx = self.d.sfx.first().map(|s| s.id.clone());
                    }
                    self.add_inst(i);
                }
                if sf {
                    self.pick_sf2();
                }
                if sm {
                    self.pick_sample();
                }
            });
        });
        let mut pick = None;
        let mut dbl = false;
        let mut act = None;
        egui::ScrollArea::vertical().id_salt("insts").max_height((ui.available_height() - 150.0).max(120.0)).show(ui, |ui| {
            for (k, i) in self.d.instruments.iter().enumerate() {
                let r = ui.add(
                    crate::theme::kit::Button::selectable(
                        self.inst_id.as_deref() == Some(&i.id),
                        format!("{:02X}  {}  {}", k + 1, i.ty.tag(), i.name),
                    )
                    .min_size(vec2(ui.available_width(), 24.0)),
                );
                if r.clicked() {
                    pick = Some((i.id.clone(), k));
                }
                if r.double_clicked() {
                    dbl = true;
                }
                r.context_menu(|ui| {
                    if crate::theme::btn(ui, "Edit").clicked() {
                        pick = Some((i.id.clone(), k));
                        dbl = true;
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Duplicate").clicked() {
                        pick = Some((i.id.clone(), k));
                        act = Some("copy");
                        ui.close();
                    }
                    if crate::theme::btn_any(ui, egui::RichText::new("Delete…").color(DANGER)).clicked() {
                        pick = Some((i.id.clone(), k));
                        act = Some("del");
                        ui.close();
                    }
                });
            }
        });
        if let Some((id, k)) = pick {
            self.inst_id = Some(id);
            self.trk.cur_inst = k;
            if act.is_none() && !dbl {
                let o = self.octave;
                self.audition(k, 60 + 12 * (o - 4), 0.35, 0.85);
            }
        }
        if dbl {
            self.view = View::Inst;
        }
        ui.horizontal(|ui| {
            if crate::theme::quiet_button(ui, "Duplicate", "Copy the selected instrument").clicked() {
                act = Some("copy");
            }
            if crate::theme::quiet_button(ui, "Delete", "Delete the selected instrument").clicked() {
                act = Some("del");
            }
        });
        match act {
            Some("copy") => {
                if let Some(ii) = self.inst_idx() {
                    let mut c = self.d.instruments[ii].clone();
                    c.id = uid("i");
                    c.name += " copy";
                    self.inst_id = Some(c.id.clone());
                    self.d.instruments.push(c);
                    self.commit();
                }
            }
            Some("del") => {
                if let Some(id) = &self.inst_id {
                    self.confirm = Some(Confirm::Inst(id.clone()));
                }
            }
            _ => {}
        }
        ui.add_space(6.0);
        crate::theme::section(ui, "Sound files");
        let mut rm = None;
        egui::ScrollArea::vertical().id_salt("assets").max_height(90.0).show(ui, |ui| {
            for a in &self.d.assets {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(a.kind.clone()).small().weak());
                    ui.add(egui::Label::new(&a.name).truncate()).on_hover_text(&a.name);
                    ui.weak(if a.size > 1 << 20 {
                        format!("{:.1} MB", a.size as f32 / 1048576.0)
                    } else {
                        format!("{} KB", a.size / 1024)
                    });
                    if crate::theme::icon_btn(ui, "close", "").on_hover_text("remove").clicked() {
                        rm = Some(a.hash.clone());
                    }
                });
            }
        });
        if let Some(h) = rm {
            self.confirm = Some(Confirm::Asset(h));
        }
    }
    fn pick_sf2(&mut self) {
        crate::ui::files::pick("mus_sf2", || crate::ui::files::Dialog::new().add_filter("SoundFont", &["sf2"]));
    }
    fn pick_sample(&mut self) {
        crate::ui::files::pick("mus_sample", || crate::ui::files::Dialog::new().add_filter("Audio sample", &["wav", "ogg", "mp3", "flac"]));
    }
    fn open_sf2_path(&mut self, p: &std::path::Path) {
        match std::fs::read(p) {
            Ok(b) => self.import_sf2_bytes(&p.file_name().unwrap_or_default().to_string_lossy(), b),
            Err(e) => self.status = format!("Could not read {}: {e}", p.display()),
        }
    }
    fn open_sample_path(&mut self, p: &std::path::Path) {
        match std::fs::read(p) {
            Ok(b) => self.import_sample_bytes(&p.file_name().unwrap_or_default().to_string_lossy(), b),
            Err(e) => self.status = format!("Could not read {}: {e}", p.display()),
        }
    }

    fn right_panel(&mut self, ui: &mut egui::Ui) {
        let Some(si) = self.song_idx() else { return };
        let mut commit = false;
        let mut roll_changed = false;
        let insts: Vec<(String, String)> = self.d.instruments.iter().map(|i| (i.id.clone(), i.name.clone())).collect();
        let song = &mut self.d.songs[si];
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Song").strong());
        if song.mode == Mode::Roll {
            let r = song.roll.as_mut().unwrap();
            ui.horizontal_wrapped(|ui| {
                ui.label("time sig");
                let a = ui.add(crate::theme::drag_value(&mut r.ts[0]).range(1..=16));
                let mut den = r.ts[1];
                crate::theme::kit::ComboBox::from_id_salt("tsd").width(50.0).selected_text(format!("/{den}")).show_ui(ui, |ui| {
                    for d in [2, 4, 8] {
                        crate::theme::kit::selectable_value(ui, &mut den, d, format!("/{d}"));
                    }
                });
                if den != r.ts[1] {
                    r.ts[1] = den;
                    commit = true;
                }
                if a.drag_stopped() || a.lost_focus() {
                    commit = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("bars");
                let a = ui.add(crate::theme::drag_value(&mut r.bars).range(1..=256));
                if a.drag_stopped() || a.lost_focus() {
                    commit = true;
                }
            });
            if crate::forge_ui::toggle(ui, &mut r.loop_.on, "Loop region", "") {
                commit = true;
                roll_changed = true;
            }
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Shift+drag on the ruler sets the loop region. Click the ruler to set where Play starts.",
            );
        } else {
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Tracker song: BPM and rows/beat control speed. The whole order list loops (or a Bxx jump loop).",
            );
        }
        ui.separator();
        ui.label(egui::RichText::new("Mixer").strong());
        let sel_track = self.roll.track;
        let mut new_sel = None;
        let mut del_track = None;
        let mut add_track = false;
        egui::ScrollArea::vertical().id_salt("mixer").max_height(ui.available_height() - 150.0).show(ui, |ui| {
            if let Some(t) = song.tr.as_mut() {
                for (i, c) in t.chan.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(format!("CH {}", i + 1));
                            mute_solo(ui, c, &mut commit);
                        });
                        mix_sliders(ui, c, &mut commit);
                    });
                }
            }
            if let Some(r) = song.roll.as_mut() {
                let n = r.tracks.len();
                for (i, t) in r.tracks.iter_mut().enumerate() {
                    let g = ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            let (rc, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                            ui.painter().rect_filled(rc, 2.0, roll::TRACK_COLORS[i % 8]);
                            let te = ui.add(crate::theme::kit::TextEdit::singleline(&mut t.name).desired_width(80.0));
                            if te.lost_focus() && te.changed() {
                                commit = true;
                            }
                            mute_solo(ui, &mut t.mix, &mut commit);
                            if n > 1 && crate::theme::icon_btn(ui, "close", "").on_hover_text("delete track").clicked() {
                                del_track = Some(i);
                            }
                        });
                        let cur = insts.iter().find(|x| x.0 == t.inst).map_or("?".to_string(), |x| x.1.clone());
                        crate::theme::kit::ComboBox::from_id_salt(("tinst", i)).width(180.0).selected_text(cur).show_ui(ui, |ui| {
                            for (id, nm) in &insts {
                                if crate::theme::kit::selectable_label(ui, &t.inst == id, nm).clicked() {
                                    t.inst = id.clone();
                                    commit = true;
                                }
                            }
                        });
                        mix_sliders(ui, &mut t.mix, &mut commit);
                    });
                    if crate::theme::kit::name(ui, g.response.interact(Sense::click()), "Track").clicked() && sel_track != i {
                        new_sel = Some(i);
                    }
                    if i == sel_track {
                        ui.painter().rect_stroke(
                            g.response.rect,
                            3.0,
                            egui::Stroke::new(crate::theme::size::SELECTED_EDGE, crate::theme::SELECTED_EDGE),
                            egui::StrokeKind::Outside,
                        );
                    }
                }
                if crate::theme::btn(ui, "+ Track").clicked() {
                    add_track = true;
                }
            }
        });
        if let Some(i) = new_sel {
            self.roll.track = i;
            self.roll.sel.clear();
        }
        let song = &mut self.d.songs[si];
        if add_track {
            if let Some(r) = song.roll.as_mut() {
                let n = r.tracks.len();
                r.tracks.push(RollTrack {
                    id: uid("t"),
                    name: format!("Track {}", n + 1),
                    inst: insts[n.min(insts.len() - 1)].0.clone(),
                    mix: Mix { send: 0.1, ..Default::default() },
                    notes: vec![],
                    audio: false,
                    clips: vec![],
                });
                self.roll.track = n;
                commit = true;
            }
        }
        if let Some(i) = del_track {
            if let Some(r) = song.roll.as_mut() {
                if r.tracks.len() > 1 {
                    r.tracks.remove(i);
                    self.roll.track = 0;
                    self.roll.sel.clear();
                    commit = true;
                }
            }
        }
        let song = &mut self.d.songs[si];
        ui.separator();
        egui::CollapsingHeader::new("Master + effects").default_open(true).show(ui, |ui| {
            let m = &mut song.master;
            let mut f = Flags::default();
            slider_row(ui, "volume", &mut m.vol, 0.0..=1.0, &mut f);
            if crate::forge_ui::toggle(ui, &mut m.reverb.on, "Reverb", "") {
                f.commit = true;
            }
            slider_row(ui, "amount", &mut m.reverb.mix, 0.0..=1.0, &mut f);
            if crate::forge_ui::toggle(ui, &mut m.delay.on, "Delay", "") {
                f.commit = true;
            }
            slider_row(ui, "time", &mut m.delay.time, 0.05..=1.0, &mut f);
            slider_row(ui, "feedback", &mut m.delay.fb, 0.0..=0.9, &mut f);
            slider_row(ui, "amount ", &mut m.delay.mix, 0.0..=1.0, &mut f);
            commit |= f.commit;
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Per-track sends are in the mixer. Effects update live while playing.",
            );
        });
        if commit {
            self.commit();
        }
        if roll_changed && self.playing() {
            let p = self.position();
            self.play(Some(p), None);
        }
    }

    fn song_view(&mut self, ui: &mut egui::Ui) {
        let Some(si) = self.song_idx() else {
            let r = ui.max_rect();
            match crate::theme::empty_state(ui, r, "No song yet", "", &["New song", "Load the demo songs"]) {
                Some(0) => {
                    let m = self.mode();
                    self.new_song(m);
                }
                Some(_) => self.load_demos(),
                None => {}
            }
            return;
        };
        let mode = self.d.songs[si].mode;
        let playing = self.playing();
        let pos = self.position();
        let bpm = self.d.songs[si].bpm;
        if mode == Mode::Tracker {
            let play = if playing {
                let k = self.play_rows.partition_point(|r| r.0 <= pos);
                if k > 0 { Some((self.play_rows[k - 1].1, self.play_rows[k - 1].2)) } else { None }
            } else {
                None
            };
            let mut out = tracker::Out::default();
            let names: Vec<String> = self.d.instruments.iter().map(|i| i.name.clone()).collect();
            let n_insts = names.len();
            let tid = self.trk_id;
            egui::Panel::left("trk_order").default_size(190.0).size_range(142.5..=285.0).show(ui, |ui| {
                crate::theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        tracker::order_panel(ui, &mut self.trk, &mut self.d.songs[si], &mut out);
                    });
                })
            });
            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(panel_bg())).show(ui, |ui| {
                tracker::show(ui, tid, &mut self.trk, &mut self.d.songs[si], n_insts, &names, play, &mut out);
            });
            if let Some((i, n)) = out.audition {
                self.audition(i, n, 0.4, 0.85);
            }
            if out.commit {
                self.commit();
            }
            if out.toggle_play {
                self.toggle_play();
            }
            if let Some(rw) = out.play_row {
                self.play(None, Some(rw));
            }
        } else {
            let play_beat = if playing { Some((pos / (60.0 / bpm as f64)) as f32) } else { None };
            let mut out = roll::Out::default();
            let rid = self.roll_id;
            roll::toolbar(ui, &mut self.roll, &self.d.songs[si]);
            roll::show(ui, rid, &mut self.roll, &mut self.d.songs[si], play_beat, &mut out);
            if let Some((t, p, dur, v)) = out.audition {
                let inst = self.d.songs[si]
                    .roll
                    .as_ref()
                    .and_then(|r| r.tracks.get(t))
                    .and_then(|t| self.d.instruments.iter().position(|i| i.id == t.inst))
                    .unwrap_or(0);
                self.audition(inst, p, dur, v);
            }
            if out.commit {
                self.commit();
            }
            if out.toggle_play {
                self.toggle_play();
            }
            if out.loop_changed && playing {
                self.play(Some(pos), None);
            }
            if let (true, Some(pb)) = (playing, play_beat) {
                let _ = pb;
            }
        }
    }

    fn inst_view(&mut self, ui: &mut egui::Ui) {
        let Some(ii) = self.inst_idx() else { return };
        let mut f = Flags::default();
        let mut aud: Option<i32> = None;
        let oct = self.octave;
        let sfx_names: Vec<(String, String)> = self.d.sfx.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
        let mut open_sfx = None;
        let mut relink = false;
        let sf = self.d.instruments[ii].p.hash.clone().filter(|_| self.d.instruments[ii].ty == InstType::Sf2).map(|h| self.lib.sf2(&h));
        let mut filter = std::mem::take(&mut self.preset_filter);
        let wave = if self.d.instruments[ii].ty == InstType::Sample {
            self.d.instruments[ii].p.hash.clone().map(|h| (h.clone(), self.lib.sample(&h)))
        } else {
            None
        };
        let mut dur = 0.0f32;
        let mut wave_cols: Option<Vec<(f32, f32)>> = None;
        if let Some((h, Ok((pcm, rate)))) = &wave {
            dur = pcm.len() as f32 / *rate;
            if self.sample_wave.as_ref().map(|w| &w.0) != Some(h) {
                let step = (pcm.len() / 320).max(1);
                self.sample_wave = Some((
                    h.clone(),
                    (0..320)
                        .map(|x| {
                            let (mut mn, mut mx) = (1f32, -1f32);
                            for k in 0..step {
                                let v = pcm.get(x * step + k).copied().unwrap_or(0.0);
                                mn = mn.min(v);
                                mx = mx.max(v);
                            }
                            (mn, mx)
                        })
                        .collect(),
                ));
            }
            wave_cols = self.sample_wave.as_ref().map(|w| w.1.clone());
        }
        let inst = &mut self.d.instruments[ii];
        let ty = inst.ty;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                ui.label(egui::RichText::new(format!("Instrument - {}", ty.label())).strong());
                ui.horizontal(|ui| { ui.label("name"); let r = crate::theme::kit::text_edit_singleline(ui, &mut inst.name); if r.lost_focus() && r.changed() { f.commit = true; } });
                slider_row(ui, "volume", &mut inst.p.gain, 0.0..=1.5, &mut f);
                if ui.horizontal(|ui| ui.add(crate::theme::kit::Button::new("▶  Play C-4").min_size(vec2(0.0, crate::theme::size::CONTROL)))).inner.clicked() { aud = Some(60 + 12 * (oct - 4)); }
                if ty.is_osc() {
                    ui.separator(); ui.label(egui::RichText::new("Envelope").strong()); let p = &mut inst.p;
                    let (rc, _) = ui.allocate_exact_size(vec2(ui.available_width().min(320.0), 90.0), Sense::hover()); let pa = ui.painter_at(rc); pa.rect_filled(rc, 2.0, panel_bg());
                    let tot = p.a + p.d + 0.35 + p.r; let sx = (rc.width() - 10.0) / tot.max(0.01); let (x0, yb, yt) = (rc.min.x + 5.0, rc.max.y - 8.0, rc.min.y + 8.0); let ys = yt + (1.0 - p.s) * (yb - yt);
                    pa.add(egui::Shape::line(vec![pos2(x0, yb), pos2(x0 + p.a * sx, yt), pos2(x0 + (p.a + p.d) * sx, ys), pos2(x0 + (p.a + p.d + 0.35) * sx, ys), pos2(x0 + tot * sx, yb)], egui::Stroke::new(2.0, DECORATION)));
                    slider_row(ui, "attack", &mut p.a, 0.0..=1.5, &mut f); slider_row(ui, "decay", &mut p.d, 0.0..=1.5, &mut f); slider_row(ui, "sustain", &mut p.s, 0.0..=1.0, &mut f); slider_row(ui, "release", &mut p.r, 0.0..=2.0, &mut f);
                }
                let ui = &mut cols[1]; let p = &mut inst.p;
                match ty {
                    InstType::Pulse | InstType::Tri | InstType::Saw | InstType::Sine | InstType::Noise | InstType::Fm => {
                        ui.label(egui::RichText::new("Tone").strong());
                        if ty == InstType::Pulse { slider_row(ui, "duty", &mut p.duty, 0.05..=0.95, &mut f); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "50% = classic square, 25% / 12.5% = thin NES leads."); }
                        if ty == InstType::Fm { slider_row(ui, "ratio", &mut p.ratio, 0.25..=12.0, &mut f); slider_row(ui, "index", &mut p.index, 0.0..=12.0, &mut f); slider_row(ui, "idx decay", &mut p.idecay, 0.0..=1.0, &mut f); }
                        if ty != InstType::Noise { slider_row(ui, "vibrato", &mut p.vib.depth, 0.0..=100.0, &mut f); slider_row(ui, "vib rate", &mut p.vib.rate, 0.5..=14.0, &mut f); slider_row(ui, "vib delay", &mut p.vib.delay, 0.0..=1.0, &mut f); slider_row(ui, "pitch drop", &mut p.pe.cents, -2400.0..=2400.0, &mut f); slider_row(ui, "drop time", &mut p.pe.time, 0.005..=0.6, &mut f); }
                        else { crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Noise pitch changes the playback speed of the noise buffer: low notes = rumble, high notes = hiss."); }
                    }
                    InstType::Drums => { ui.label(egui::RichText::new("Drum map (GM layout)").strong()); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Each note triggers a synthesized drum. Use these notes in the tracker / piano roll.");
                        ui.horizontal_wrapped(|ui| { for (m, n) in [(36, "Kick"), (38, "Snare"), (37, "Rim"), (39, "Clap"), (42, "Closed hat"), (46, "Open hat"), (41, "Low tom"), (45, "Mid tom"), (48, "High tom"), (49, "Crash"), (51, "Ride"), (56, "Cowbell")] { if crate::theme::small(ui, format!("{n} ({})", note_name(m))).clicked() { aud = Some(m); } } }); }
                    InstType::Sf2 => {
                        ui.label(egui::RichText::new("SoundFont presets").strong());
                        match &sf { Some(Ok(sf)) => {
                            ui.label(egui::RichText::new(format!("{} - {} presets, {} samples{}", p.file, sf.presets.len(), sf.n_samples, sf.info.get("INAM").map_or(String::new(), |n| format!(" - {n}")))).small().weak());
                            crate::theme::kit::text_edit_singleline(ui, &mut filter); let q = filter.to_lowercase(); let idx: Vec<usize> = (0..sf.presets.len()).filter(|k| q.is_empty() || sf.presets[*k].name.to_lowercase().contains(&q)).collect();
                            egui::ScrollArea::vertical().id_salt("presets").max_height(340.0).show_rows(ui, 20.0, idx.len(), |ui, rng| { for k in rng { let pi = idx[k]; let pr = &sf.presets[pi]; if crate::theme::kit::selectable_label(ui, p.preset == pi, format!("{:03}:{:03}  {}", pr.bank, pr.preset, pr.name)).clicked() { p.preset = pi; p.pname = pr.name.clone(); p.gm_program = pr.preset as u8; f.commit = true; f.changed = true; aud = Some(60); } } });
                        } Some(Err(e)) => { ui.colored_label(DANGER, format!("! {e}")); } None => { ui.label("No file"); } }
                        if crate::theme::small(ui, "Re-link file…").clicked() { relink = true; }
                    }
                    InstType::Sample => {
                        ui.label(egui::RichText::new("Sample").strong()); ui.label(egui::RichText::new(&p.file).small().weak());
                        if let Some(Err(e)) = wave.as_ref().map(|w| &w.1) { ui.colored_label(DANGER, format!("! {e}")); }
                        let (rc, wresp) = ui.allocate_exact_size(vec2(ui.available_width().min(340.0), 90.0), Sense::click_and_drag()); let pa = ui.painter_at(rc); pa.rect_filled(rc, 2.0, panel_bg());
                        if let Some(cols) = &wave_cols { for (x, (mn, mx)) in cols.iter().enumerate() { let px = rc.min.x + x as f32 / cols.len() as f32 * rc.width(); pa.rect_filled(Rect::from_min_max(pos2(px, rc.center().y - mx * 42.0), pos2(px + (rc.width() / cols.len() as f32).max(1.0), rc.center().y - mn * 42.0 + 1.0)), 0.0, INFO); }
                            if p.looping && dur > 0.0 { pa.rect_filled(Rect::from_min_max(pos2(rc.min.x + p.loop_start / dur * rc.width(), rc.min.y), pos2(rc.min.x + p.loop_end / dur * rc.width(), rc.max.y)), 0.0, SUCCESS.gamma_multiply(0.25)); } }
                        if p.looping && dur > 0.0 {
                            let (sx, ex) = (rc.min.x + p.loop_start / dur * rc.width(), rc.min.x + p.loop_end.max(p.loop_start) / dur * rc.width()); let hid = ui.scope_id().with("loop_handle");
                            for x in [sx, ex] { pa.line_segment([pos2(x, rc.min.y), pos2(x, rc.max.y)], egui::Stroke::new(2.0, SUCCESS)); }
                            if wresp.drag_started() { if let Some(pt) = wresp.interact_pointer_pos() { ui.data_mut(|d| d.insert_temp(hid, (pt.x - sx).abs() <= (pt.x - ex).abs())); } }
                            if wresp.dragged() { if let (Some(pt), Some(is_start)) = (wresp.interact_pointer_pos(), ui.data(|d| d.get_temp::<bool>(hid))) { let t = ((pt.x - rc.min.x) / rc.width()).clamp(0.0, 1.0) * dur; if is_start { p.loop_start = t.min((p.loop_end - 0.001).max(0.0)); } else { p.loop_end = t.max(p.loop_start + 0.001).min(dur); } } }
                            if wresp.drag_stopped() { f.commit = true; }
                            if wresp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal); }
                            ui.horizontal(|ui| {
                                if crate::theme::small(ui, "Whole sample").on_hover_text("loop start 0, end = sample length").clicked() { p.loop_start = 0.0; p.loop_end = dur; f.commit = true; }
                                if crate::theme::small(ui, "Snap to zero crossings").on_hover_text("move both markers to the nearest rising zero crossing (click-free loops)").clicked() { if let Some((_, Ok((pcm, rate)))) = &wave { p.loop_start = snap_zero(pcm, *rate, p.loop_start); p.loop_end = snap_zero(pcm, *rate, p.loop_end).max(p.loop_start + 0.001); f.commit = true; } }
                            });
                            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Drag the green markers on the waveform to set the loop.");
                        }
                        ui.horizontal(|ui| { ui.label("root note"); crate::theme::kit::ComboBox::from_id_salt("root").selected_text(note_name(p.root)).show_ui(ui, |ui| { for m in 36..=108 { if crate::theme::kit::selectable_value(ui, &mut p.root, m, note_name(m)).changed() { f.commit = true; } } }); });
                        if crate::forge_ui::toggle(ui, &mut p.looping, "Loop sustain", "") { f.commit = true; }
                        slider_row(ui, "loop start", &mut p.loop_start, 0.0..=dur.max(0.01), &mut f); slider_row(ui, "loop end", &mut p.loop_end, 0.0..=dur.max(0.01), &mut f); slider_row(ui, "attack", &mut p.a, 0.0..=1.0, &mut f); slider_row(ui, "release", &mut p.r, 0.0..=2.0, &mut f);
                        if crate::theme::small(ui, "Re-link file…").clicked() { relink = true; }
                    }
                    InstType::Sfx => {
                        ui.label(egui::RichText::new("Generated sound").strong());
                        ui.horizontal(|ui| { ui.label("sound"); let cur = sfx_names.iter().find(|s| Some(&s.0) == p.sfx.as_ref()).map_or("(none)".to_string(), |s| s.1.clone()); crate::theme::kit::ComboBox::from_id_salt("sfxsel").selected_text(cur).show_ui(ui, |ui| { for (id, n) in &sfx_names { if crate::theme::kit::selectable_label(ui, p.sfx.as_ref() == Some(id), n).clicked() { p.sfx = Some(id.clone()); f.commit = true; } } }); });
                        ui.horizontal(|ui| { ui.label("root note"); crate::theme::kit::ComboBox::from_id_salt("root2").selected_text(note_name(p.root)).show_ui(ui, |ui| { for m in 36..=108 { if crate::theme::kit::selectable_value(ui, &mut p.root, m, note_name(m)).changed() { f.commit = true; } } }); });
                        crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "The Sound FX generator output is pitched across the keyboard like a sample. Edit the sound in Sound FX and every song updates.");
                        if crate::theme::small(ui, "Open in Sound FX").clicked() { open_sfx = p.sfx.clone(); }
                    }
                }
            });
            ui.separator();
            let mut o = self.octave; ui.horizontal(|ui| { ui.label("octave"); ui.add(crate::theme::drag_value(&mut o).range(0..=8)); crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "click keys or play with the computer keyboard (Z S X D C V ... / Q 2 W 3 E ...)"); }); self.octave = o;
            if let Some(m) = piano(ui, 36, 84) { aud = Some(m); }
        });
        self.preset_filter = filter;
        if relink {
            if let Some(inst) = self.d.instruments.get(ii) {
                let is_sf = inst.ty == InstType::Sf2;
                self.relink_ii = Some(ii);
                crate::ui::files::pick("mus_relink", move || {
                    crate::ui::files::Dialog::new()
                        .add_filter(if is_sf { "SoundFont" } else { "WAV" }, &[if is_sf { "sf2" } else { "wav" }])
                });
            }
        }
        if let Some(id) = open_sfx {
            self.sfx_id = Some(id);
            request_tab("soundfx");
        }
        if f.commit {
            self.commit();
        }
        if let Some(m) = aud {
            self.audition(ii, m, if ty == InstType::Drums { 0.3 } else { 0.6 }, 0.9);
        }
        if !self.typing(ui.ctx()) {
            let keys: Vec<egui::Key> = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| {
                        if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = e {
                            if modifiers.command || modifiers.alt { None } else { Some(*key) }
                        } else {
                            None
                        }
                    })
                    .collect()
            });
            for k in keys {
                if let Some(n) = tracker::note_key(k) {
                    let o = self.octave;
                    self.audition(ii, (o + 1) * 12 + n, 0.5, 0.9);
                }
            }
        }
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        if !self.export_open && self.job.is_none() {
            return;
        }
        if !self.export_open {
            if let Some(j) = &self.job {
                let p = self.progress.load(Ordering::Relaxed) as f32 / 1000.0;
                let label = j.label.clone();
                egui::Area::new(egui::Id::unique("mus_job")).anchor(egui::Align2::RIGHT_BOTTOM, vec2(-16.0, -16.0)).show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_width(260.0);
                        ui.add(crate::theme::look::progress(p).text(format!("{label}  {:.0}%", p * 100.0)));
                    });
                });
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            return;
        }
        let si = self.song_idx();
        let mut inst_file = false;
        let mut sfx_file = false;
        let mut wav = false;
        let mut mid = false;
        let mut file = false;
        let mut all = None;
        let mut close = false;
        let m = window::Modal::new(egui::Id::unique("mus_export_modal")).room(crate::theme::ROW_H).show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(egui::RichText::new("Export").size(crate::theme::text::HEADING).strong());
            ui.add_space(6.0);
            crate::theme::section(ui, "This song");
            ui.label(egui::RichText::new(si.map_or("No song selected".to_string(), |i| self.d.songs[i].name.clone())).strong());
            ui.horizontal(|ui| {
                ui.label("Sample rate");
                crate::theme::kit::ComboBox::from_id_salt("expsr").selected_text(format!("{} Hz", self.exp.sr)).show_ui(ui, |ui| {
                    for (v, l) in [(44100, "44.1 kHz"), (48000, "48 kHz"), (22050, "22 kHz (lo-fi)")] {
                        crate::theme::kit::selectable_value(ui, &mut self.exp.sr, v, l);
                    }
                });
                ui.add_space(12.0);
                ui.label("Tail");
                ui.add(crate::theme::drag_value(&mut self.exp.tail).range(0.0..=10.0).speed(0.1).suffix(" s"))
                    .on_hover_text("Seconds rendered after the last note (reverb and delay ring out)");
            });
            crate::forge_ui::toggle(ui, &mut self.exp.norm, "Normalize", "");
            crate::forge_ui::toggle(
                ui,
                &mut self.exp.loop_trim,
                "Seamless loop: render only the loop region, tails wrapped",
                "Needs a loop region (Arrange) or a Bxx loop (Compose)",
            );
            crate::forge_ui::toggle(ui, &mut self.exp.mark_loop, "Write loop points into the WAV (Godot reads them)", "");
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                crate::theme::enabled_group(ui, si.is_some() && self.job.is_none(), "Pick a song, and wait for any running export", |ui| {
                    if crate::theme::primary_button(ui, "export", "Export WAV…", "The song as a WAV file").clicked() {
                        wav = true;
                    }
                    if ui
                        .add(crate::theme::kit::Button::new("MIDI…").min_size(vec2(0.0, 28.0)))
                        .on_hover_text("Notes for any other music program")
                        .clicked()
                    {
                        mid = true;
                    }
                    if ui
                        .add(crate::theme::kit::Button::new("Song file…").min_size(vec2(0.0, 28.0)))
                        .on_hover_text("A .kmus.json song file (re-importable, works with the web version)")
                        .clicked()
                    {
                        file = true;
                    }
                });
            });
            ui.add_space(8.0);
            crate::theme::section(ui, "Everything for your game");
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Writes audio/music/<song>.wav (+ .mid) and audio/sfx/<sound>.wav. Pick your game project folder, or save a zip.",
            );
            ui.horizontal(|ui| {
                crate::theme::enabled_group(ui, self.job.is_none(), "Wait for the running export", |ui| {
                    if ui
                        .add(
                            crate::theme::kit::Button::new(egui::RichText::new("Export all to a folder…").strong())
                                .min_size(vec2(0.0, 28.0)),
                        )
                        .clicked()
                    {
                        all = Some(false);
                    }
                    if ui.add(crate::theme::kit::Button::new("Save as zip…").min_size(vec2(0.0, 28.0))).clicked() {
                        all = Some(true);
                    }
                });
            });
            ui.add_space(8.0);
            crate::theme::section(ui, "Single files");
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "Selected instrument (.kinst.json)…").clicked() {
                    inst_file = true;
                }
                if crate::theme::btn(ui, "Selected sound FX (.ksfx.json)…").clicked() {
                    sfx_file = true;
                }
            });
            ui.add_space(6.0);
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Loop points carry into Godot. SoundFonts and samples are baked into the WAV.",
            );
            ui.add_space(8.0);
            window::footer_block(ui, |ui| {
                if let Some(j) = &self.job {
                    let p = self.progress.load(Ordering::Relaxed) as f32 / 1000.0;
                    ui.add(crate::theme::look::progress(p).text(format!("{}  {:.0}%", j.label, p * 100.0)));
                    ui.ctx().request_repaint_after(Duration::from_millis(50));
                }
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::theme::quiet_button(ui, "Close", "").clicked() {
                            close = true;
                        }
                    });
                });
            });
        });
        if m.should_close() || close {
            self.export_open = false;
        }
        if let Some(i) = si {
            if wav {
                self.export_wav(i);
                self.export_open = false;
            }
            if mid {
                let s = &self.d.songs[i];
                let (n, b) = (format!("{}.mid", slug(&s.name)), encode_midi(s, &self.d.instruments));
                crate::ui::files::save_bytes(move || crate::ui::files::Dialog::new().set_file_name(&n).add_filter("MIDI", &["mid"]), b);
            }
            if file {
                let s = self.d.songs[i].clone();
                let (n, b) = (format!("{}.kmus.json", slug(&s.name)), self.song_file_bytes(&s));
                crate::ui::files::save_bytes(move || crate::ui::files::Dialog::new().set_file_name(&n), b);
            }
        }
        if let Some(zip) = all {
            self.export_all(zip);
            self.export_open = false;
        }
        if inst_file {
            if let Some(ii) = self.inst_idx() {
                let i = self.d.instruments[ii].clone();
                let sfx = i.p.sfx.as_ref().and_then(|id| self.d.sfx.iter().find(|x| &x.id == id));
                let v = webfmt::instrument_file(&i, sfx);
                let (n, b) = (format!("{}.kinst.json", slug(&i.name)), serde_json::to_vec_pretty(&v).unwrap_or_default());
                crate::ui::files::save_bytes(move || crate::ui::files::Dialog::new().set_file_name(&n), b);
            }
        }
        if sfx_file {
            if let Some(x) = self.sfx_id.as_ref().and_then(|id| self.d.sfx.iter().find(|x| &x.id == id)).cloned() {
                let (n, b) = (format!("{}.ksfx.json", slug(&x.name)), serde_json::to_vec_pretty(&webfmt::sfx_file(&x)).unwrap_or_default());
                crate::ui::files::save_bytes(move || crate::ui::files::Dialog::new().set_file_name(&n), b);
            } else {
                self.status = "Select a sound in Sound FX first".into();
            }
        }
    }
    fn audio_window(&mut self, ctx: &egui::Context) {
        if !self.audio_open {
            return;
        }
        let mut apply_audio = false;
        let mut close = false;
        let m = window::Modal::new(egui::Id::unique("mus_audio_modal")).show(ctx, |ui| { ui.set_width(420.0);
            ui.label(egui::RichText::new("Audio output").size(crate::theme::text::HEADING).strong()); ui.add_space(6.0);
            if self.devices.is_empty() { self.devices = engine::list_devices(); }
            let cur = self.audio.device.as_ref().and_then(|d| self.devices.iter().find(|x| &x.0 == d)).map_or("System default".to_string(), |x| x.1.clone());
            ui.horizontal(|ui| { ui.label("Device"); crate::theme::kit::ComboBox::from_id_salt("audev").selected_text(cur).width(260.0).show_ui(ui, |ui| { crate::theme::kit::selectable_value(ui, &mut self.audio.device, None, "System default"); for (id, n) in self.devices.clone() { crate::theme::kit::selectable_value(ui, &mut self.audio.device, Some(id), n); } }); if crate::theme::small(ui, "Rescan").clicked() { self.devices = engine::list_devices(); } });
            ui.horizontal(|ui| { ui.label("Buffer"); crate::theme::kit::ComboBox::from_id_salt("aubuf").selected_text(if self.audio.buffer == 0 { "driver default".to_string() } else { format!("{} frames", self.audio.buffer) }).show_ui(ui, |ui| { for b in [0u32, 64, 128, 256, 512, 1024, 2048] { crate::theme::kit::selectable_value(ui, &mut self.audio.buffer, b, if b == 0 { "driver default".to_string() } else { format!("{b} frames") }); } });
                if self.audio.buffer > 0 { ui.weak(format!("~{:.1} ms latency", self.audio.buffer as f32 / self.eng.as_ref().map_or(44100, |e| e.sample_rate) as f32 * 1000.0)); } });
            ui.label(egui::RichText::new(self.eng.as_ref().map_or("not started", |e| e.note.as_str())).small().weak());
            crate::forge_ui::callout(ui, crate::forge_ui::Tone::Teal, "Smaller buffers = lower latency but more risk of crackles. If the device or size is unavailable, Kiln falls back to the system default.");
            ui.add_space(8.0); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if crate::theme::primary_button(ui, "", "Apply", "").clicked() { apply_audio = true; close = true; } if crate::theme::quiet_button(ui, "Cancel", "").clicked() { close = true; } });
        });
        if m.should_close() || close {
            self.audio_open = false;
        }
        if apply_audio {
            self.stop();
            self.eng = None;
            self.rt_cache.clear();
            if let Some(p) = audio_prefs_path() {
                if let Err(e) = crate::util::files::save_file(&p, &serde_json::to_vec_pretty(&self.audio).unwrap_or_default()) {
                    notify(Level::Warn, format!("Could not remember the audio settings: {e}"));
                }
            }
            self.eng_rx = None;
            let n = self.eng().note.clone();
            self.status = n;
        }
    }

    fn typing(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|m| m.focused()).is_some_and(|f| f != self.trk_id && f != self.roll_id)
    }
    fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.confirm else { return };
        let msg = match c {
            Confirm::Song(id) => format!("Delete song \"{}\"?", self.d.songs.iter().find(|s| &s.id == id).map_or("", |s| &s.name)),
            Confirm::Inst(id) => {
                format!("Delete instrument \"{}\"?", self.d.instruments.iter().find(|s| &s.id == id).map_or("", |s| &s.name))
            }
            Confirm::Asset(_) => "Remove this file? Instruments using it will go silent.".into(),
        };
        let mut ans = None;
        let m = window::Modal::new(egui::Id::unique("music_confirm")).show(ctx, |ui| {
            ui.set_max_width(360.0);
            ui.label(msg);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if crate::theme::btn_any(ui, egui::RichText::new("Delete").color(DANGER)).clicked() {
                    ans = Some(true);
                }
                if crate::theme::btn(ui, "Cancel").clicked() {
                    ans = Some(false);
                }
            });
        });
        if ans.is_none() && m.should_close() {
            ans = Some(false);
        }
        if let Some(yes) = ans {
            let c = self.confirm.take().unwrap();
            if yes {
                match c {
                    Confirm::Song(id) => {
                        self.stop();
                        self.d.songs.retain(|s| s.id != id);
                        self.ensure_data();
                        self.commit();
                    }
                    Confirm::Inst(id) => self.delete_inst(&id),
                    Confirm::Asset(h) => {
                        self.d.assets.retain(|a| a.hash != h);
                        self.lib.bytes.remove(&h);
                        self.lib.forget(&h);
                        self.commit();
                    }
                }
            }
        }
    }
}

fn snap_zero(pcm: &[f32], rate: f32, t: f32) -> f32 {
    let c = ((t * rate) as usize).min(pcm.len().saturating_sub(2));
    for d in 0..2000usize {
        for i in [c.wrapping_sub(d), c + d] {
            if i + 1 < pcm.len() && pcm[i] <= 0.0 && pcm[i + 1] > 0.0 {
                return i as f32 / rate;
            }
        }
    }
    t
}
fn slider_row(ui: &mut egui::Ui, label: &str, v: &mut f32, r: std::ops::RangeInclusive<f32>, f: &mut Flags) {
    ui.horizontal(|ui| {
        ui.add_sized([62.0, 18.0], egui::Label::new(egui::RichText::new(label).small()));
        let resp = ui.add(crate::theme::slider(v, r).show_value(true));
        if resp.changed() {
            f.changed = true;
        }
        if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
            f.commit = true;
        }
    });
}
fn mute_solo(ui: &mut egui::Ui, m: &mut Mix, commit: &mut bool) {
    if ui
        .add_sized(
            [24.0, 20.0],
            crate::theme::kit::Button::new("M").wrap_mode(egui::TextWrapMode::Extend).selected(m.mute).min_size(egui::vec2(24.0, 20.0)),
        )
        .on_hover_text("mute")
        .clicked()
    {
        m.mute = !m.mute;
        *commit = true;
    }
    if ui
        .add_sized(
            [24.0, 20.0],
            crate::theme::kit::Button::new("S").wrap_mode(egui::TextWrapMode::Extend).selected(m.solo).min_size(egui::vec2(24.0, 20.0)),
        )
        .on_hover_text("solo")
        .clicked()
    {
        m.solo = !m.solo;
        *commit = true;
    }
}
fn mix_sliders(ui: &mut egui::Ui, m: &mut Mix, commit: &mut bool) {
    let mut f = Flags::default();
    slider_row(ui, "vol", &mut m.vol, 0.0..=1.0, &mut f);
    slider_row(ui, "pan", &mut m.pan, -1.0..=1.0, &mut f);
    slider_row(ui, "reverb", &mut m.send, 0.0..=1.0, &mut f);
    slider_row(ui, "delay", &mut m.dsend, 0.0..=1.0, &mut f);
    *commit |= f.commit;
}
fn piano(ui: &mut egui::Ui, from: i32, to: i32) -> Option<i32> {
    let wk = (from..=to).filter(|m| !matches!(m % 12, 1 | 3 | 6 | 8 | 10)).count() as f32;
    let kw = 22.0;
    let (rc, resp) = ui.allocate_exact_size(vec2(wk * kw, 80.0), Sense::click_and_drag());
    let p = ui.painter_at(rc);
    let mut x = 0.0;
    let mut keys: Vec<(i32, Rect, bool)> = vec![];
    for m in from..=to {
        let blk = matches!(m % 12, 1 | 3 | 6 | 8 | 10);
        if blk {
            keys.push((m, Rect::from_min_size(pos2(rc.min.x + x - 8.0, rc.min.y), vec2(16.0, 50.0)), true));
        } else {
            keys.push((m, Rect::from_min_size(pos2(rc.min.x + x, rc.min.y), vec2(kw - 1.0, 80.0)), false));
            x += kw;
        }
    }
    let mut hit = None;
    let pp = resp.interact_pointer_pos();
    let down = ui.input(|i| i.pointer.primary_pressed()) && resp.hovered();
    if down {
        if let Some(pt) = pp.or(ui.input(|i| i.pointer.hover_pos())) {
            hit = keys.iter().filter(|k| k.2).chain(keys.iter().filter(|k| !k.2)).find(|k| k.1.contains(pt)).map(|k| k.0);
        }
    }
    for (m, r, blk) in keys.iter().filter(|k| !k.2).chain(keys.iter().filter(|k| k.2)) {
        p.rect_filled(*r, 1.0, if *blk { crate::theme::DOCK } else { crate::theme::TEXT });
        if !blk && m % 12 == 0 {
            p.text(
                pos2(r.min.x + 3.0, r.max.y - 9.0),
                Align2::LEFT_CENTER,
                note_name(*m),
                FontId::monospace(crate::theme::text::SMALL),
                crate::theme::BACKGROUND,
            );
        }
    }
    hit
}

impl Tab for Music {
    fn forge_files(&mut self, _stem: &str, cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.save_entries(cx).is_empty() {
            return vec![];
        }
        let songs: Vec<Song> = self.d.songs.clone();
        if songs.is_empty() {
            return vec![];
        }
        let (insts, rt, _) = self.render_inputs();
        let options = (self.exp.sr, self.exp.tail as f64, self.exp.norm, self.exp.loop_trim);
        let mut used = std::collections::HashSet::new();
        songs
            .into_iter()
            .map(|song| {
                let mut name = format!("{}.wav", slug(&song.name));
                let mut k = 2;
                while !used.insert(name.clone()) {
                    name = format!("{}_{k}.wav", slug(&song.name));
                    k += 1;
                }
                let (insts, rt) = (insts.clone(), rt.clone());
                crate::auto_export::ForgeFile::later("music", name, move || {
                    let o = RenderOpts { sr: options.0, tail: options.1, normalize: options.2, loop_trim: options.3 };
                    let r = render_song(&song, &insts, &rt, &o, None);
                    encode_wav(&r.channels, r.sr, r.loop_, 16)
                })
            })
            .collect()
    }
    fn help(&self) -> &'static str {
        "Space - play / stop      Z S X D C V G B H N J M , - piano keys (lower row), Q 2 W 3 E R 5 T 6 Y 7 U I - upper row\n+/- octave via the octave box      Ctrl+Z / Ctrl+Y - undo / redo\nTracker: arrows move, Enter / Delete edit cells, hex digits type instrument / volume / effect\nPiano roll: drag to draw / move notes, right-drag to erase, scroll to zoom, Shift+scroll to pan\nSample instruments: drag the green loop markers on the waveform\nDrop .sf2 / .wav / .ogg / .mp3 / .flac to add instruments, .kmus.json to import songs (web files work)"
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        let bank_sounds: Vec<(u32, String, f32, String)> = {
            let mut b = crate::sfx::bank();
            let ids: Vec<(u32, String, String)> = b.sounds.iter().map(|s| (s.id, s.name.clone(), s.origin.clone())).collect();
            ids.into_iter()
                .map(|(id, n, o)| {
                    let d = b.rendered(id).map_or(0.0, |p| p.secs());
                    (id, n, d, o)
                })
                .collect()
        };
        let mut bank_out: Vec<crate::project::assets::Provided> = bank_sounds
            .into_iter()
            .map(|(id, n, d, o)| crate::project::assets::Provided {
                source: if o.is_empty() { "sound bank".into() } else { o },
                kind: crate::project::assets::Kind::Audio,
                name: n.clone(),
                detail: format!("sound, {d:.2} s (WAV)"),
                files: Arc::new(move || {
                    crate::sfx::bank()
                        .rendered(id)
                        .map(|p| vec![(format!("{}.wav", crate::sfx::slugify(&n)), crate::sfx::bank::wav(&p))])
                        .unwrap_or_default()
                }),
            })
            .collect();
        if self.d.songs.is_empty() && self.d.sfx.is_empty() {
            return bank_out;
        }
        let key = {
            let (mut h1, mut h2) = (0xcbf29ce484222325u64, 0u64);
            for b in self.last_snap.bytes() {
                h1 = (h1 ^ b as u64).wrapping_mul(0x100000001b3);
                h2 = h2.wrapping_add(b as u64);
            }
            h1 ^ h2.rotate_left(17) ^ self.lib.bytes.len() as u64
        };
        let snap = {
            let mut g = self.snap.lock().unwrap_or_else(|e| e.into_inner());
            if g.0 != key || g.1.is_none() {
                *g = (key, Some(Arc::new((self.d.clone(), self.lib.bytes.clone()))));
            }
            g.1.clone().unwrap()
        };
        let mut out = vec![];
        for (i, s) in self.d.songs.iter().enumerate() {
            let sn = snap.clone();
            out.push(crate::project::assets::Provided {
                source: if s.mode == Mode::Tracker { "tracker".into() } else { "daw".into() },
                kind: crate::project::assets::Kind::Audio,
                name: s.name.clone(),
                detail: format!("{} song, {:.0} bpm (WAV + MIDI)", if s.mode == Mode::Tracker { "tracker" } else { "piano roll" }, s.bpm),
                files: Arc::new(move || {
                    let (d, bytes) = &*sn;
                    let Some(song) = d.songs.get(i) else { return vec![] };
                    let mut lib = Library::default();
                    lib.bytes = bytes.clone();
                    let rt = lib.runtimes(&d.instruments, &d.sfx, 44100);
                    let r = render_song(song, &d.instruments, &rt, &RenderOpts::default(), None);
                    let n = slug(&song.name);
                    let lp = song_loop(&r, song, &d.instruments, &rt);
                    vec![
                        (format!("{n}.wav"), encode_wav(&r.channels, r.sr, lp, 16)),
                        (format!("{n}.mid"), encode_midi(song, &d.instruments)),
                    ]
                }),
            });
        }
        let fresh = model::starter_sfx();
        for (i, x) in self.d.sfx.iter().enumerate() {
            crate::project::assets::mark_starter("sound fx", &x.name, fresh.iter().any(|f| f.name == x.name && f.params == x.params));
            let sn = snap.clone();
            out.push(crate::project::assets::Provided {
                source: "sound fx".into(),
                kind: crate::project::assets::Kind::Audio,
                name: x.name.clone(),
                detail: "sound effect (WAV)".into(),
                files: Arc::new(move || {
                    let Some(e) = sn.0.sfx.get(i) else { return vec![] };
                    vec![(format!("{}.wav", slug(&e.name)), sfx_wav(&e.params))]
                }),
            });
        }
        out.append(&mut bank_out);
        out
    }
    fn id(&self) -> &'static str {
        "music"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        self.ensure_data();
        self.pump_engine();
        self.poll_job();
        let playing = self.playing();
        if playing || self.job.is_some() || self.eng_rx.is_some() {
            ctx.request_repaint();
        }
        self.was_playing = playing;
        if let (Some(si), Some(e)) = (self.song_idx(), self.eng.as_ref()) {
            e.shared.set_mix(&self.d.songs[si]);
        }
        for (k, v) in crate::modules::mailbox::take("music") {
            let ids: Vec<u32> = serde_json::from_str(&v).unwrap_or_default();
            match k.as_str() {
                "daw_clips" => {
                    self.set_flavor(Flavor::Daw);
                    self.place_clips(&ids);
                }
                "bank_insts" => self.bank_insts(&ids),
                _ => {}
            }
        }
        self.poll_dialogs();
        let typing = self.typing(&ctx);
        if !typing {
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
                if ctx.input(|i| i.modifiers.shift) { self.do_redo() } else { self.do_undo() }
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Y)) {
                self.do_redo();
            }
            let focused = ctx.memory(|m| m.focused());
            let canvas_focus = focused == Some(self.trk_id) || focused == Some(self.roll_id);
            if self.flavor != Flavor::Sfx && !canvas_focus && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
                self.toggle_play();
            }
        }
        if self.flavor == Flavor::Sfx {
            self.sfx_screen(ui);
            flush_status(&mut self.status);
            return;
        }
        self.top_bar(ui);
        let daw = self.flavor == Flavor::Daw;
        if matches!(self.view, View::Song | View::Arrange | View::Inst) {
            let w = kit::side_w(ui, 0.17, 200.0, 280.0);
            let max = (ui.available_width() * 0.3).max(200.0);
            egui::Panel::left(if daw { "dleft" } else { "mleft" })
                .default_size(w)
                .size_range(180.0..=max)
                .frame(crate::theme::card())
                .show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.library_panel(ui)));
        }
        if daw && self.view == View::Song && self.song_idx().is_some() {
            let w = kit::side_w(ui, 0.22, 240.0, 320.0);
            egui::Panel::right("mright").default_size(w).size_range(220.0..=390.0).frame(crate::theme::card()).show(ui, |ui| {
                crate::theme::fixed_panel(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("rightscroll").show(ui, |ui| self.right_panel(ui));
                })
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(panel_bg()).inner_margin(6.0)).show(ui, |ui| match self.view {
            View::Song => self.song_view(ui),
            View::Arrange => self.arrange_view(ui),
            View::Mixer => self.mixer_view(ui),
            View::Inst => self.inst_view(ui),
        });
        self.export_window(&ctx);
        self.audio_window(&ctx);
        self.confirm_window(&ctx);
        flush_status(&mut self.status);
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        if name.ends_with(".sf2") {
            self.open_sf2_path(p);
            true
        } else if [".wav", ".ogg", ".mp3", ".flac"].iter().any(|e| name.ends_with(e)) {
            self.open_sample_path(p);
            true
        } else if name.ends_with(".json") {
            match std::fs::read(p) {
                Ok(b)
                    if serde_json::from_slice::<serde_json::Value>(&b)
                        .is_ok_and(|v| ["kilnMusic", "kilnInstrument", "kilnSfx", "music"].iter().any(|k| v.get(*k).is_some())) =>
                {
                    self.import_song_file(&b);
                    true
                }
                _ => false,
            }
        } else {
            false
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let mut out = vec![("project.json".to_string(), serde_json::to_vec(&self.d).unwrap_or_default())];
        for a in &self.d.assets {
            if let Some(b) = self.lib.bytes.get(&a.hash) {
                out.push((format!("asset/{}", a.hash), b.to_vec()));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &std::collections::HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let Some(j) = e.get("project.json") else { return };
        self.stop();
        match serde_json::from_slice::<MusicData>(j) {
            Ok(d) => {
                self.d = d;
                self.lib = Library::default();
                for (k, v) in e {
                    if let Some(h) = k.strip_prefix("asset/") {
                        self.lib.bytes.insert(h.to_string(), Arc::new(v.clone()));
                    }
                }
                self.after_replace();
            }
            Err(er) => notify(Level::Error, format!("Could not load the music data of this project: {er}")),
        }
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        self.stop();
        self.d = MusicData::default();
        self.lib = Library::default();
        self.seed_new();
        self.after_replace();
        self.view = if self.flavor == Flavor::Daw { View::Arrange } else { View::Song };
        self.views = [(View::Song, None), (View::Arrange, None), (View::Song, None)];
        true
    }
    fn revision(&self) -> Option<u64> {
        let mut h = 0xcbf29ce484222325u64;
        for b in self.last_snap.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        Some(h ^ (self.lib.bytes.len() as u64).rotate_left(40))
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.scenario();
    }
}

impl Music {
    fn after_replace(&mut self) {
        self.rt_cache.clear();
        self.sample_wave = None;
        self.song_id = None;
        self.inst_id = None;
        self.ensure_data();
        self.undo.clear();
        self.redo.clear();
        self.last_snap = self.snapshot();
        self.trk = tracker::TrackerUi::default();
        self.roll = roll::RollUi::default();
        self.sfx_id = None;
        self.sx = Default::default();
        self.confirm = None;
        if let Ok(mut g) = self.snap.lock() {
            *g = (0, None);
        }
    }
    fn scenario(&mut self) {
        self.load_demos();
        let view = crate::dev_env("KILN_MUSIC_VIEW").unwrap_or_else(|_| "song".into());
        let t0 = Instant::now();
        let sr = 44100;
        let rt = self.lib.runtimes(&self.d.instruments, &self.d.sfx, sr);
        let mut report = vec![];
        for s in self.d.songs.clone() {
            let t = Instant::now();
            let r = render_song(&s, &self.d.instruments, &rt, &RenderOpts { normalize: false, ..Default::default() }, None);
            let pk = r.channels.iter().flat_map(|c| c.iter()).fold(0f32, |m, x| m.max(x.abs()));
            let fin = r.channels.iter().all(|c| c.iter().all(|x| x.is_finite()));
            report.push(format!(
                "{}: {:.1}s in {:.2}s ({:.0}x realtime, {} cores) peak {pk:.2} finite={fin}",
                s.name,
                r.seconds,
                t.elapsed().as_secs_f64(),
                r.seconds / t.elapsed().as_secs_f64(),
                rayon::current_num_threads()
            ));
        }
        if let Ok(dir) = crate::dev_env("KILN_EXPORT_DIR") {
            let (songs, insts, sfxl) = (self.d.songs.clone(), self.d.instruments.clone(), self.d.sfx.clone());
            let t = Instant::now();
            match export_everything(
                &songs,
                &insts,
                &rt,
                &sfxl,
                &RenderOpts::default(),
                true,
                std::path::Path::new(&dir),
                false,
                &AtomicU32::new(0),
            ) {
                Ok(n) => report.push(format!("export all: {n} files to {dir} in {:.2}s", t.elapsed().as_secs_f64())),
                Err(e) => report.push(format!("export failed: {e}")),
            }
            if let Some(si) = self.d.songs.iter().position(|s| s.mode == Mode::Roll) {
                let m = encode_midi(&self.d.songs[si], &insts);
                let _ = std::fs::write(format!("{dir}/scenario.mid"), &m);
                report.push(format!("midi {} bytes", m.len()));
            }
        }
        println!("music scenario ({:.2}s): {}", t0.elapsed().as_secs_f64(), report.join(" | "));
        self.status = report.join(" | ");
        match view.as_str() {
            "roll" => {
                if let Some(i) = self.d.songs.iter().position(|s| s.mode == Mode::Roll) {
                    self.song_id = Some(self.d.songs[i].id.clone());
                    self.views[Flavor::Daw as usize] = (View::Song, self.song_id.clone());
                    self.roll.track = 2;
                    self.roll.sel = (0..6).collect();
                }
                self.play(None, None);
            }
            "mixer" => {
                self.view = View::Mixer;
                self.views[Flavor::Daw as usize] = (View::Mixer, self.d.songs.iter().find(|s| s.mode == Mode::Roll).map(|s| s.id.clone()));
            }
            "inst" => {
                self.view = View::Inst;
                self.inst_id = Some("i_bell".into());
            }
            "sfx" => {
                self.sfx_id = self.d.sfx.get(1).map(|s| s.id.clone());
                request_tab("soundfx");
            }
            "export" => self.export_open = true,
            _ => {
                self.trk.row = 18;
                self.trk.ch = 0;
                self.trk.sub = 0;
                self.play(None, None);
            }
        }
        self.commit();
    }
}

fn write_song_wav(
    song: &Song,
    insts: &[Instrument],
    rt: &[Arc<InstRt>],
    o: &RenderOpts,
    mark: bool,
    path: &std::path::Path,
    pr: Option<&AtomicU32>,
) -> anyhow::Result<(f64, String)> {
    let r = render_song(song, insts, rt, o, pr);
    let loop_ = if mark { song_loop(&r, song, insts, rt) } else { r.loop_ };
    std::fs::write(path, encode_wav(&r.channels, r.sr, if mark { loop_ } else { None }, 16))?;
    Ok((
        r.seconds,
        loop_
            .filter(|_| mark)
            .map_or(String::new(), |(a, b)| format!(" - loop {:.2}-{:.2} s", a as f64 / r.sr as f64, b as f64 / r.sr as f64)),
    ))
}
fn song_loop(r: &Rendered, song: &Song, insts: &[Instrument], rt: &[Arc<InstRt>]) -> Option<(u32, u32)> {
    r.loop_.or_else(|| {
        compile_song(song, insts, rt)
            .loop_
            .filter(|(a, b)| b > a)
            .map(|(a, b)| ((a * r.sr as f64).round() as u32, ((b * r.sr as f64).round() as u32).saturating_sub(1)))
    })
}
fn export_everything(
    songs: &[Song],
    insts: &[Instrument],
    rt: &[Arc<InstRt>],
    sfxl: &[SfxEntry],
    o: &RenderOpts,
    mark: bool,
    target: &std::path::Path,
    zip: bool,
    pr: &AtomicU32,
) -> anyhow::Result<usize> {
    use rayon::prelude::*;
    use std::io::Write;
    let done = AtomicU32::new(0);
    let total = (songs.len() + sfxl.len()).max(1) as u32;
    let mut files: Vec<(String, Vec<u8>)> = songs
        .par_iter()
        .map(|s| -> anyhow::Result<Vec<(String, Vec<u8>)>> {
            let r = render_song(s, insts, rt, o, None);
            let loop_ = song_loop(&r, s, insts, rt);
            let n = slug(&s.name);
            let v = vec![
                (format!("audio/music/{n}.wav"), encode_wav(&r.channels, r.sr, if mark { loop_ } else { None }, 16)),
                (format!("audio/music/{n}.mid"), encode_midi(s, insts)),
            ];
            pr.store(done.fetch_add(1, Ordering::Relaxed) * 1000 / total, Ordering::Relaxed);
            Ok(v)
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect();
    files.extend(
        sfxl.par_iter()
            .map(|x| {
                let v = (format!("audio/sfx/{}.wav", slug(&x.name)), sfx_wav(&x.params));
                pr.store(done.fetch_add(1, Ordering::Relaxed) * 1000 / total, Ordering::Relaxed);
                v
            })
            .collect::<Vec<_>>(),
    );
    files.push((
        "audio/README.txt".into(),
        b"Exported from KILN.\nmusic/*.wav carry loop points (smpl chunk) when the song has a loop region.\n".to_vec(),
    ));
    let n = files.len();
    if zip {
        let f = std::fs::File::create(target)?;
        let mut z = zip::ZipWriter::new(f);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, b) in &files {
            z.start_file(name, opt)?;
            z.write_all(b)?;
        }
        z.finish()?;
    } else {
        for (name, b) in &files {
            let p = target.join(name);
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&p, b)?;
        }
    }
    pr.store(1000, Ordering::Relaxed);
    Ok(n)
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/audio/tabs/music/asset_tests.rs"]
mod asset_tests;
