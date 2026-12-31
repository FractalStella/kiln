//! How long the window stands still while Paint works beside it: after a stroke, while the usage counts are saved and
//! during an autosave or a save.
use super::*;
use std::time::{Duration, Instant};

/// Kiln with Paint on a 2048 px canvas of some layers, its data in a folder of its own.
struct Desk {
    r: Rig,
    now: f64,
    data: tempfile::TempDir,
}

impl Desk {
    fn new(layers: usize) -> Desk {
        // SAFETY: these tests run alone, or with others that do not read it.
        unsafe { std::env::set_var("KILN_PAINT_SPEED", layers.to_string()) };
        let mut r = rig();
        r.app.switch_to(suite::module("paint"));
        let i = r.idx("paint");
        let g = r.app.gpu.clone();
        let mut cx = TabCtx { gpu: &g, rs: &r.rs, shared: &mut r.app.shared, dt: 0.016 };
        r.app.tabs[i].test_scenario(&mut cx);
        // SAFETY: as above.
        unsafe { std::env::remove_var("KILN_PAINT_SPEED") };
        theme::apply(&r.ctx);
        let data = tempfile::tempdir().unwrap();
        r.app.data_dir = Some(data.path().to_path_buf());
        r.app.session = Session::start(data.path()).0;
        let mut desk = Desk { r, now: 0.0, data };
        for _ in 0..40 {
            desk.frame(vec![]);
        }
        desk
    }

    /// One frame, and how long Kiln's own work in it took, in milliseconds.
    fn frame(&mut self, events: Vec<egui::Event>) -> f64 {
        self.now += 1.0 / 165.0;
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0))),
            time: Some(self.now),
            focused: true,
            events,
            ..Default::default()
        };
        let (app, ctx) = (&mut self.r.app, self.r.ctx.clone());
        eframe::App::raw_input_hook(app, &ctx, &mut raw);
        let began = Instant::now();
        let mut out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest()));
        let took = began.elapsed();
        out.textures_delta.clear();
        self.r.rs.queue.submit([]);
        let _ = self.r.rs.device.poll(eframe::wgpu::PollType::Poll);
        // The rest of the frame of a 165 Hz screen.
        std::thread::sleep(Duration::from_millis(6).saturating_sub(took));
        took.as_secs_f64() * 1000.0
    }

    fn at(k: usize) -> egui::Pos2 {
        let f = k as f32;
        egui::pos2(700.0 + (f * 0.021).sin() * 250.0, 540.0 + (f * 0.034).sin() * 250.0)
    }

    fn button(k: usize, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos: Self::at(k), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }
    }

    fn stroke(&mut self, frames: usize) -> Vec<f64> {
        self.frame(vec![egui::Event::PointerMoved(Self::at(0))]);
        let mut all = vec![self.frame(vec![Self::button(0, true)])];
        all.extend((1..frames).map(|k| self.frame(vec![egui::Event::PointerMoved(Self::at(k))])));
        all.push(self.frame(vec![Self::button(frames, false)]));
        all
    }

    fn rest(&mut self, frames: usize) -> Vec<f64> {
        (0..frames).map(|_| self.frame(vec![])).collect()
    }

    /// The frame in which Ctrl+S is pressed.
    fn press_save(&mut self) -> f64 {
        let modifiers = egui::Modifiers::COMMAND;
        self.frame(vec![egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers }])
    }

    /// Undoes `strokes` strokes with Ctrl+Z: the frame of each press, and the milliseconds until the other modules have
    /// the picture without the last one.
    fn undo(&mut self, strokes: usize) -> (Vec<f64>, f64) {
        let revs = |d: &Desk| d.r.app.shared.textures.iter().map(|t| t.rev).sum::<u32>();
        let modifiers = egui::Modifiers::COMMAND;
        let (mut presses, mut wait) = (vec![], 0.0);
        for _ in 0..strokes {
            let (was, began) = (revs(self), Instant::now());
            presses.push(self.frame(vec![egui::Event::Key {
                key: egui::Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }]));
            while revs(self) == was {
                assert!(began.elapsed() < Duration::from_secs(60), "the undo is published");
                self.frame(vec![]);
            }
            wait = began.elapsed().as_secs_f64() * 1000.0;
        }
        (presses, wait)
    }

    fn autosave_due(&mut self) {
        self.r.app.touched = true;
        self.r.app.baseline = Some(0);
        self.r.app.autosave_at = Instant::now() - AUTOSAVE_EVERY;
    }

    /// Frames until the autosave has begun, or until it has ended.
    fn autosave(&mut self, begun: bool) -> Vec<f64> {
        let since = Instant::now();
        let mut all = vec![];
        while self.r.app.autosave_job.is_some() != begun {
            assert!(since.elapsed() < Duration::from_secs(60), "the autosave takes its time");
            all.push(self.frame(vec![]));
        }
        all
    }

    fn autosaved(&self) -> PathBuf {
        self.r.app.session.as_ref().unwrap().own.clone()
    }
}

fn tell(what: &str, mut took: Vec<f64>) {
    took.sort_by(f64::total_cmp);
    let over = |ms: f64| took.iter().filter(|t| **t > ms).count();
    println!(
        "FREEZES {what:<34} {:>4} frames, median {:>5.1} ms, worst {:>6.1} ms, over 16 ms: {}, over 33 ms: {}",
        took.len(),
        took[took.len() / 2],
        took[took.len() - 1],
        over(16.0),
        over(33.0)
    );
}

/// `cargo test --profile quick --lib paint_freezes -- --ignored --nocapture`; the speed run of tests.yml has it too.
#[test]
#[ignore = "dev tool: a benchmark"]
fn paint_freezes() {
    let mut desk = Desk::new(8);
    tell("during a stroke", desk.stroke(200));
    tell("after a stroke", desk.rest(100));

    // The counts are saved while the disk is busy with an autosave of 44 MB, as on the owner's PC.
    crate::ui::usage::start(Some(desk.data.path()), true);
    let mut saves = vec![];
    for n in 0..5 {
        desk.rest(3);
        let to = desk.data.path().join(format!("big{n}"));
        let big = std::thread::spawn(move || crate::util::files::save_file(to, vec![n; 44 << 20]).unwrap());
        std::thread::sleep(Duration::from_millis(15));
        let t = Instant::now();
        crate::ui::usage::save();
        saves.push(t.elapsed().as_secs_f64() * 1000.0);
        big.join().unwrap();
    }
    tell("saving the usage counts", saves);
    crate::ui::usage::set_on(false);

    desk.autosave_due();
    tell("until the first autosave begins", desk.autosave(true));
    tell("while it is written", desk.autosave(false));
    desk.stroke(60);
    desk.rest(60);
    desk.autosave_due();
    tell("until an autosave after a stroke", desk.autosave(true));
    // The worst case: drawing on, while the autosave packs and writes.
    tell("a stroke while it is written", desk.stroke(200));
    desk.autosave(false);

    desk.r.app.project_path = Some(desk.data.path().join("drawing.kpaint"));
    desk.press_save();
    desk.rest(400);
    desk.stroke(60);
    desk.rest(60);
    let mut saving = vec![desk.press_save()];
    saving.extend(desk.rest(300));
    tell("Ctrl+S after a stroke", saving);
    desk.stroke(60);
    let mut saving = vec![desk.press_save()];
    saving.extend(desk.rest(300));
    tell("Ctrl+S right after a stroke", saving);
}

/// How long Ctrl+Z takes (QA-0294); run with `paint_freezes`, whose name it holds.
#[test]
#[ignore = "dev tool: a benchmark"]
fn paint_freezes_undo() {
    for layers in [1, 8] {
        let mut desk = Desk::new(layers);
        for _ in 0..8 {
            desk.stroke(12);
            desk.rest(120);
        }
        let (presses, wait) = desk.undo(8);
        tell(&format!("Ctrl+Z, {layers} layers"), presses);
        println!("FREEZES Ctrl+Z, {layers} layers: other modules have the picture after {wait:.0} ms");
    }
}

/// Ctrl+Z with ten busy canvases on the board, each recording a timelapse (QA-0294). The speed run of tests.yml gives it
/// two processor cores and little memory.
#[test]
#[ignore = "dev tool: a benchmark"]
fn paint_many_canvases() {
    // SAFETY: as in `Desk::new`.
    unsafe { std::env::set_var("KILN_PAINT_CANVASES", "10") };
    let mut desk = Desk::new(4);
    // SAFETY: as above.
    unsafe { std::env::remove_var("KILN_PAINT_CANVASES") };
    // Longer than a canvas that was left keeps its layers on the graphics card.
    let since = Instant::now();
    let mut idle = vec![];
    while since.elapsed() < Duration::from_secs(15) {
        idle.push(desk.frame(vec![]));
    }
    tell("ten canvases, nothing done", idle);
    tell("ten canvases, during a stroke", desk.stroke(60));
    desk.rest(60);
    // Few enough that every canvas still has them on a small computer.
    let (presses, wait) = desk.undo(10);
    tell("ten canvases, Ctrl+Z", presses);
    println!("FREEZES ten canvases, Ctrl+Z: other modules have the picture after {wait:.0} ms");
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in status.lines().filter(|l| l.starts_with("VmRSS") || l.starts_with("VmSwap") || l.starts_with("VmHWM")) {
        println!("FREEZES ten canvases, {line}");
    }
}

/// Ctrl+S writes the file beside the window, with the pixels as they were when it was pressed.
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn ctrl_s_saves_what_was_there_and_says_when_it_could_not() {
    let mut desk = Desk::new(8);
    let layers = |path: &std::path::Path| -> std::collections::BTreeMap<String, Vec<u8>> {
        let all = crate::project::load_doc(path).unwrap();
        all.into_iter().filter(|(name, _)| name.starts_with("paint/layers/") && name.ends_with(".png")).collect()
    };
    let file = desk.data.path().join("drawing.kpaint");
    desk.r.app.project_path = Some(file.clone());
    desk.stroke(20);
    desk.rest(80);
    let sync = desk.data.path().join("same.kpaint");
    assert!(desk.r.app.save_to(sync.clone()));
    desk.r.app.project_path = Some(file.clone());
    desk.press_save();
    let since = Instant::now();
    while desk.r.app.save_job.is_none() {
        assert!(since.elapsed() < Duration::from_secs(10), "the save begins");
        desk.frame(vec![]);
    }
    // Drawn on, and asked to save again, while it is written.
    desk.stroke(20);
    desk.r.app.finish_save();
    assert!(!desk.r.app.dirty_modules().is_empty(), "what was drawn meanwhile is unsaved");
    assert!(layers(&file) == layers(&sync));
    assert!(layers(&file).len() == 8);
    desk.rest(80);
    desk.press_save();
    desk.press_save();
    desk.r.app.finish_save();
    assert!(layers(&file) != layers(&sync));
    desk.rest(60);
    assert!(desk.r.app.dirty_modules().is_empty(), "saved, so nothing is unsaved");

    // A folder that is gone: the work stays unsaved.
    desk.r.app.project_path = Some(desk.data.path().join("gone").join("drawing.kpaint"));
    std::fs::write(desk.data.path().join("gone"), "in the way").unwrap();
    desk.press_save();
    desk.r.app.finish_save();
    desk.rest(60);
    assert!(!desk.r.app.dirty_modules().is_empty(), "a save that failed leaves the work unsaved");
}

/// An autosave packs the layers on its own thread, from the pixels as they were when it began, and goes away once
/// everything is saved.
#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn an_autosave_made_beside_the_window_can_be_recovered() {
    /// The pixels of each layer among Paint's entries, whose names begin with `before`.
    fn layers<'a>(all: impl IntoIterator<Item = (&'a String, &'a Vec<u8>)>, before: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
        let names = all.into_iter().filter_map(|(name, png)| Some((name.strip_prefix(before)?, png)));
        let pictures = names.filter(|(name, _)| name.starts_with("layers/") && name.ends_with(".png"));
        pictures.map(|(name, png)| (name.to_string(), crate::imgfmt::decode_rgba(png).unwrap().2)).collect()
    }
    let mut desk = Desk::new(8);
    desk.stroke(20);
    // The picture for the other modules is composed over several frames.
    desk.rest(80);
    let saved = |desk: &mut Desk| layers(desk.r.save("paint").iter().map(|(name, bytes)| (name, bytes)), "");
    let want = saved(&mut desk);
    assert_eq!(want.len(), 8);
    desk.autosave_due();
    desk.autosave(true);
    // Drawn on while it is written: not part of it.
    desk.stroke(20);
    desk.autosave(false);
    assert!(saved(&mut desk) != want);
    let crash = desk.data.path().join("crash.kiln");
    std::fs::copy(desk.autosaved(), &crash).unwrap();
    assert!(layers(&crate::project::load_doc(&crash).unwrap(), "paint/") == want, "the layers are in it as they were when it began");

    // Everything is saved while an autosave is still being written: that one must not stay behind.
    desk.autosave_due();
    desk.autosave(true);
    desk.r.app.mark_clean_soon();
    desk.r.app.drop_autosave();
    desk.autosave(false);
    assert!(!desk.autosaved().exists(), "nothing is unsaved, so nothing is left to recover");

    let ctx = desk.r.ctx.clone();
    assert!(desk.r.app.recover_all(&crash, &ctx).is_some());
    assert!(saved(&mut desk) == want, "the recovered layers are the ones drawn");
}
