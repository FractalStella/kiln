use super::*;
use anyhow::Context as _;
use std::process::Child;
use std::sync::Mutex;

#[derive(Clone, Default)]
pub(super) struct RunOpts {
    pub collisions: bool,
    pub paths: bool,
    pub navigation: bool,
    pub debug_draw: bool,
    pub sync_scene: bool,
    pub keep_server: bool,
    pub break_on_errors: bool,
    pub no_debugger: bool,
    pub on_top: bool,
    pub movie: bool,
    pub movie_path: String,
    pub movie_fps: u32,
    pub movie_seconds: u32,
    pub instances: u8,
    pub args: String,
    pub tags: String,
    pub sent: Option<String>,
}

static OPTS: Mutex<Option<RunOpts>> = Mutex::new(None);
static KIDS: Mutex<Vec<Child>> = Mutex::new(Vec::new());

pub(super) fn opts() -> RunOpts {
    OPTS.lock().ok().and_then(|o| o.clone()).unwrap_or(RunOpts { break_on_errors: true, ..Default::default() })
}
fn set_opts(o: RunOpts) {
    if let Ok(mut g) = OPTS.lock() {
        *g = Some(o);
    }
}

pub(super) fn host_json(o: &RunOpts) -> Value {
    json!({"collisions": o.collisions, "paths": o.paths, "navigation": o.navigation, "debug_draw": o.debug_draw})
}

pub(super) fn instance_args(project: &Path, scene: &str, o: &RunOpts, port: Option<u16>, index: usize) -> Vec<String> {
    let mut a: Vec<String> = vec!["--path".into(), project.to_string_lossy().into_owned()];
    if o.keep_server {
        if let Some(p) = port {
            a.push("--remote-debug".into());
            a.push(format!("tcp://127.0.0.1:{p}"));
        }
    }
    a.push("--position".into());
    a.push(format!("{},{}", 80 + index * 60, 80 + index * 40));
    a.push(scene.into());
    a.push("--".into());
    for t in o.tags.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        a.push(format!("--kiln-feature={t}"));
    }
    a.extend(o.args.split_whitespace().map(String::from));
    a
}

pub(super) fn kill_instances() {
    if let Ok(mut k) = KIDS.lock() {
        for c in k.iter_mut() {
            let _ = c.kill();
            let _ = c.wait();
        }
        k.clear();
    }
}
fn running_instances() -> usize {
    KIDS.lock()
        .map(|mut k| {
            k.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
            k.len()
        })
        .unwrap_or(0)
}

pub(super) fn is_error_stop(reason: &str) -> bool {
    !reason.is_empty() && !reason.eq_ignore_ascii_case("breakpoint")
}

impl Engine {
    pub(super) fn apply_run_opts(&mut self) {
        let o = opts();
        let j = host_json(&o).to_string();
        if o.sent.as_deref() != Some(j.as_str()) {
            self.call("run_opts", json!([host_json(&o)]), Rk::Quiet);
            let mut n = o;
            n.sent = Some(j);
            set_opts(n);
        }
        kill_instances();
    }

    pub(super) fn spawn_instances(&mut self, scene: &str) {
        let o = opts();
        let (Some(bin), Some(project)) = (self.bin.clone(), self.project()) else { return };
        let port = self.dbg.as_ref().map(|d| d.port);
        for i in 0..o.instances as usize {
            match crate::quiet_command::quiet_command(&bin)
                .args(instance_args(&project, scene, &o, port, i))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                Ok(c) => {
                    if let Ok(mut k) = KIDS.lock() {
                        k.push(c);
                    }
                }
                Err(e) => {
                    notify(Level::Error, format!("Could not start instance {}: {e}", i + 2));
                    break;
                }
            }
        }
    }

    pub(super) fn debug_built_game(&mut self, program: &Path) -> anyhow::Result<()> {
        let port = self.dbg.as_ref().map(|d| d.port).context("The debugger is not ready yet")?;
        if self.dbg.as_ref().is_some_and(|d| d.is_connected()) {
            return Err(anyhow::anyhow!("Stop the running game first: the debugger takes one game at a time"));
        }
        crate::quiet_command::quiet_command(program)
            .args(["--remote-debug", &format!("tcp://127.0.0.1:{port}")])
            .current_dir(program.parent().unwrap_or(Path::new(".")))
            .spawn()
            .map(|_| ())
            .map_err(|e| anyhow::anyhow!("Could not start {}: {e}", program.display()))
    }

    pub(super) fn menu_debug_more(&mut self, ui: &mut egui::Ui, _acts: &mut Vec<Act>) {
        if crate::theme::btn(ui, "Debug a built game…")
            .on_hover_text("Run an exported debug build and stop at breakpoints, like Play does")
            .clicked()
        {
            let dir = self.project().map(|p| p.join("builds")).unwrap_or_default();
            crate::ui::files::pick_many("debug_built_game", move || crate::ui::files::Dialog::new().outside_projects().set_directory(dir));
            ui.close();
        }
        let mut o = opts();
        let before = o.clone();
        ui.separator();
        crate::forge_ui::toggle(
            ui,
            &mut o.sync_scene,
            "Synchronize scene changes",
            "Edits to nodes and properties show in the running game straight away",
        );
        crate::forge_ui::toggle(
            ui,
            &mut o.no_debugger,
            "Run without the debugger",
            "Scripts run about 10% faster. No live inspector, breakpoints, error pausing or profiler numbers (applies on the next Play)",
        );
        crate::forge_ui::toggle(ui, &mut o.on_top, "Keep Kiln on top", "Kiln's window stays above the game's window");
        crate::forge_ui::toggle(
            ui,
            &mut o.movie,
            "Record a movie on the next Play",
            "Movie Maker: the game runs at a fixed frame rate and every frame is saved to a video file (.avi or .png frames). The game does not run in real time while recording.",
        );
        if o.movie {
            if o.movie_fps == 0 {
                o.movie_fps = 30;
            }
            if o.movie_path.is_empty() {
                o.movie_path = "movie.avi".into();
            }
            ui.horizontal(|ui| {
                ui.label("File");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut o.movie_path).desired_width(170.0).hint_text("movie.avi"));
            });
            ui.horizontal(|ui| {
                ui.label("Frames per second");
                ui.add(crate::theme::kit::DragValue::new(&mut o.movie_fps).range(10..=120));
            });
            ui.horizontal(|ui| {
                ui.label("Stop after (seconds, 0 = when I stop)");
                ui.add(crate::theme::kit::DragValue::new(&mut o.movie_seconds).range(0..=3600));
            });
        }
        ui.separator();
        crate::theme::kit::menu_button(ui, "Run multiple instances", |ui| {
            for n in 0..=4u8 {
                if crate::theme::kit::selectable_label(
                    ui,
                    o.instances == n,
                    if n == 0 { "Just this one".to_string() } else { format!("{} extra", n) },
                )
                .clicked()
                {
                    o.instances = n;
                }
            }
            ui.separator();
            // Was its own "Keep debug server open" entry; it only matters for extra copies (user, 2026-12-21).
            crate::forge_ui::toggle(ui, &mut o.keep_server, "Extra copies use the debugger", "Extra instances connect to Kiln's debugger");
            ui.label("Run arguments");
            ui.add(crate::theme::kit::TextEdit::singleline(&mut o.args).desired_width(220.0).hint_text("--level 3"));
            ui.label("Feature tags (comma)");
            ui.add(crate::theme::kit::TextEdit::singleline(&mut o.tags).desired_width(220.0).hint_text("demo, hard"));
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "Extra games open in their own windows; they read tags and arguments from OS.get_cmdline_user_args().",
            );
        });
        let live = running_instances();
        if crate::theme::btn_if(ui, live > 0, &format!("Close extra instances ({live})"))
            .on_disabled_hover_text("No extra copies are running")
            .clicked()
        {
            kill_instances();
            ui.close();
        }
        self.commit_opts(ui.ctx(), &before, o);
    }

    /// The running game's debug drawing, shown in the Stage's Gizmos menu under "In the running game" (user, 2026-12-21).
    pub(super) fn running_game_toggles(&mut self, ui: &mut egui::Ui) {
        let mut o = opts();
        let before = o.clone();
        crate::forge_ui::toggle(
            ui,
            &mut o.collisions,
            "Collision shapes",
            "Draw collision shapes in the running game: 2D shapes update at once, 3D shapes from the next Play",
        );
        crate::forge_ui::toggle(
            ui,
            &mut o.paths,
            "Paths",
            "Draw Path and Curve nodes in the running game: 2D paths update at once, 3D paths from the next Play",
        );
        crate::forge_ui::toggle(ui, &mut o.navigation, "Navigation", "Draw navigation meshes and regions (from the next Play)");
        crate::forge_ui::toggle(
            ui,
            &mut o.debug_draw,
            "Debug lines",
            "Show the lines your scripts draw with KilnDebug.line() and KilnDebug.line_2d() in the running game, at once",
        );
        self.commit_opts(ui.ctx(), &before, o);
    }

    /// The Output console's switch: stop at script errors (moved from the Debug menu, user 2026-12-21).
    pub(super) fn break_on_errors_toggle(&mut self, ui: &mut egui::Ui) {
        let mut o = opts();
        let before = o.clone();
        crate::forge_ui::toggle(
            ui,
            &mut o.break_on_errors,
            "Break on errors",
            "Stop at script errors; off keeps the game running past them",
        );
        self.commit_opts(ui.ctx(), &before, o);
    }

    /// Stores the run options and passes the live ones to a game that is running.
    fn commit_opts(&mut self, ctx: &egui::Context, before: &RunOpts, mut o: RunOpts) {
        if before.on_top != o.on_top {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if o.on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            }));
        }
        let shapes_changed = before.collisions != o.collisions || before.paths != o.paths || before.navigation != o.navigation;
        let live_changed = shapes_changed || before.debug_draw != o.debug_draw;
        o.sent = opts().sent;
        if self.playing && shapes_changed {
            notify(Level::Info, "2D shapes and paths update now; 3D shapes, 3D paths and navigation show from the next Play");
        }
        if self.playing && live_changed {
            let j = host_json(&o);
            self.call("run_opts", json!([j.clone()]), Rk::Quiet);
            o.sent = Some(j.to_string());
        }
        set_opts(o);
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/debug/run_debug/tests.rs"]
mod tests;
