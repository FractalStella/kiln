use super::*;
use crate::sfx::bank::Pcm;
use std::io::Read;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const WIDE: u32 = 640;
const SOUND_RATE: u32 = 48000;

enum Msg {
    Sound(Vec<f32>),
    Frame(Vec<u8>),
    Failed(String),
}

pub(super) struct Playback {
    rx: mpsc::Receiver<Msg>,
    stop: Arc<AtomicBool>,
    from: f32,
    end: f32,
    rev: u64,
    fps: f32,
    w: usize,
    h: usize,
    sound: Option<Vec<f32>>,
    started: Option<Instant>,
    shown: i64,
    pub(super) at: f32,
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        crate::sfx::play::stop();
    }
}

impl Cut {
    pub(super) fn toggle_play(&mut self, ctx: &egui::Context) {
        if self.playing.take().is_some() {
            return;
        }
        let end = self.doc.end();
        if end <= 0.0 {
            notify(Level::Info, "Put a clip on the timeline first".to_string());
            return;
        }
        if self.head >= end - 0.05 {
            self.head = 0.0;
        }
        let fps = self.doc.fps.max(1);
        let (w, h) = (WIDE, ((WIDE as f32 * self.doc.h as f32 / self.doc.w.max(1) as f32 / 2.0).round() as u32 * 2).max(2));
        let dir = render::mask_dir("play");
        let (video, sound, masks) = match self.doc.play_plan(self.head, w, h, &dir) {
            Ok(p) => p,
            Err(e) => {
                notify(Level::Warn, format!("{e:#}"));
                return;
            }
        };
        let (tx, rx) = mpsc::sync_channel(fps as usize);
        let stop = Arc::new(AtomicBool::new(false));
        let (halt, doc, ctx2) = (stop.clone(), self.doc.clone(), ctx.clone());
        std::thread::spawn(move || {
            let fail = |e: String| {
                let _ = tx.send(Msg::Failed(e));
                ctx2.request_repaint();
            };
            if let Err(e) = doc.write_masks(&masks) {
                return fail(format!("{e:#}"));
            }
            let mut pcm = vec![];
            if let Some(args) = sound
                && let Ok(o) = crate::ffmpeg::command("ffmpeg").args(&args).stderr(Stdio::null()).output()
            {
                pcm = o.stdout.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            }
            if halt.load(Ordering::Relaxed) {
                return;
            }
            let Ok(mut child) = crate::ffmpeg::command("ffmpeg").args(&video).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
                return fail("ffmpeg was not found. Install it to play the timeline".into());
            };
            let Some(mut out) = child.stdout.take() else { return fail("ffmpeg gave no picture".into()) };
            if tx.send(Msg::Sound(pcm)).is_ok() {
                let size = (w * h * 4) as usize;
                while !halt.load(Ordering::Relaxed) {
                    let mut frame = vec![0u8; size];
                    if out.read_exact(&mut frame).is_err() || tx.send(Msg::Frame(frame)).is_err() {
                        break;
                    }
                    ctx2.request_repaint();
                }
            }
            let _ = child.kill();
            let _ = child.wait();
        });
        self.playing = Some(Playback {
            rx,
            stop,
            from: self.head,
            end,
            rev: self.rev,
            fps: fps as f32,
            w: w as usize,
            h: h as usize,
            sound: None,
            started: None,
            shown: -1,
            at: self.head,
        });
        ctx.request_repaint();
    }

    pub(super) fn play_tick(&mut self, ctx: &egui::Context) {
        let Some(p) = &mut self.playing else { return };
        if p.rev != self.rev || (self.head - p.at).abs() > 1e-3 {
            self.playing = None;
            return;
        }
        let mut newest = None;
        let mut failed = None;
        loop {
            let due = p.started.map_or(0, |s| (s.elapsed().as_secs_f32() * p.fps) as i64);
            if p.sound.is_some() && p.shown >= due {
                break;
            }
            match p.rx.try_recv() {
                Ok(Msg::Sound(s)) => p.sound = Some(s),
                Ok(Msg::Frame(f)) => {
                    if p.started.is_none() {
                        p.started = Some(Instant::now());
                        if let Some(s) = p.sound.as_mut().filter(|s| !s.is_empty()) {
                            crate::sfx::play::pcm(Arc::new(Pcm { data: std::mem::take(s), rate: SOUND_RATE as f32 }), 1.0, 0.0, 0);
                        }
                    }
                    p.shown += 1;
                    newest = Some(f);
                }
                Ok(Msg::Failed(e)) => {
                    failed = Some(e);
                    break;
                }
                Err(_) => break,
            }
        }
        if let Some(e) = failed {
            notify(Level::Warn, e);
            self.playing = None;
            return;
        }
        if let Some(s) = p.started {
            p.at = (p.from + s.elapsed().as_secs_f32()).min(p.end);
            self.head = p.at;
        }
        let done = p.at >= p.end;
        let (w, h) = (p.w, p.h);
        if let Some(px) = newest {
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &px);
            self.px = Some((w, h, px));
            match &mut self.frame {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.frame = Some(ctx.load_texture("cut_frame", img, egui::TextureOptions::LINEAR)),
            }
        }
        if done {
            self.playing = None;
            self.frame_for = None;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(15));
    }
}
