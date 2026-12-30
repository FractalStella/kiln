use anyhow::Context as _;
use std::{
    collections::VecDeque,
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

pub const HOST_PROTO: u32 = 3;

pub struct CursorImg {
    pub w: usize,
    pub h: usize,
    pub hx: f32,
    pub hy: f32,
    pub rgba: Vec<u8>,
    pub rev: u32,
}

pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

pub struct Host {
    child: Child,
    stdin: ChildStdin,
    waiting: Arc<Mutex<VecDeque<(u64, mpsc::Sender<String>)>>>,
    next_id: u64,
    spare: Vec<u8>,
    pub ready: Arc<AtomicBool>,
    pub proto: Arc<std::sync::atomic::AtomicU32>,
    pub game_quit: Arc<AtomicBool>,
    clipboard: Arc<Mutex<Option<String>>>,
    pub quit_events: Arc<std::sync::atomic::AtomicU32>,
    pub mouse_mode: Arc<std::sync::atomic::AtomicU32>,
    pub window_mode: Arc<std::sync::atomic::AtomicU32>,
    pub cursor_shape: Arc<std::sync::atomic::AtomicU32>,
    pub cursor_img: Arc<Mutex<Option<CursorImg>>>,
    edits: Arc<std::sync::atomic::AtomicU64>,
    pub log: Arc<Mutex<Vec<String>>>,
    shm: PathBuf,
    file: Option<File>,
    seq: u32,
    pub project: PathBuf,
    live: bool,
    shm2: PathBuf,
    file2: Option<File>,
    seq2: u32,
    pub is_game: bool,
}

fn read_at(f: &File, buf: &mut [u8], off: u64) -> std::io::Result<usize> {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileExt::read_at(f, buf, off)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::FileExt::seek_read(f, buf, off)
    }
}

#[cfg(unix)]
fn signal_of(st: &std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    st.signal()
}
#[cfg(not(unix))]
fn signal_of(_st: &std::process::ExitStatus) -> Option<i32> {
    None
}

pub fn reply_head(rest: &str) -> Option<(usize, u64)> {
    let mut parts = rest.split_whitespace();
    let length = parts.next()?.parse().ok()?;
    Some((length, parts.next().and_then(|p| p.parse().ok()).unwrap_or(0)))
}

pub fn take_waiting<T>(queue: &mut VecDeque<(u64, T)>, id: u64) -> Option<T> {
    if id == 0 {
        return queue.pop_front().map(|q| q.1);
    }
    let at = queue.iter().position(|q| q.0 == id)?;
    queue.drain(..=at).next_back().map(|q| q.1)
}

pub fn shm_path() -> PathBuf {
    let base = if Path::new("/dev/shm").is_dir() { PathBuf::from("/dev/shm") } else { std::env::temp_dir() };
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    base.join(format!("kiln-engine-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))
}

const IMPORT_STAMP: &str = "kiln_import_stamp";
// There while an import runs.
const IMPORT_RUNNING: &str = "kiln_import_running";
const CLASS_LIST: &str = "global_script_class_cache.cfg";
const UIDS: &str = "uid_cache.bin";

/// Whether the engine has imported this game to the end: Kiln can be closed in the middle.
pub fn imported(project: &Path) -> bool {
    written(project) && !project.join(".godot").join(IMPORT_RUNNING).exists()
}

/// Whether an import wrote its lists. The one of class names alone doesn't say so: the Ember compiler writes it too.
fn written(project: &Path) -> bool {
    let made = |name: &str| project.join(".godot").join(name).is_file();
    made(CLASS_LIST) && (made(IMPORT_STAMP) || made(UIDS))
}

/// The next start imports the game again.
pub fn forget_import(project: &Path) {
    for name in [CLASS_LIST, IMPORT_STAMP, UIDS] {
        _ = std::fs::remove_file(project.join(".godot").join(name));
    }
}

/// What the import is called in the list of running work, with how far it is behind it. A caller's own words that start
/// with this ("Importing files to open menu.tscn") stay.
pub const IMPORTING: &str = "Importing files";

// Runs the engine's import and keeps `work` telling how far it is, behind `name`: a large game takes minutes the first time.
fn run_import(bin: &Path, project: &Path, work: &crate::modules::Working, name: &str) -> anyhow::Result<std::process::ExitStatus> {
    let mut engine = crate::quiet_command::quiet_command(bin);
    engine.args(["--headless", "--path"]).arg(project).arg("--import");
    crate::quiet_command::run_to_end(&mut engine, &|line| {
        if let Some(percent) = import_percent(&line) {
            work.say(format!("{name}, {percent}%"));
        }
    })
}

// "[  38% ] reimport | tree.png" with colour codes in between. The other steps count from 0 again and take no time.
fn import_percent(line: &str) -> Option<u8> {
    let (percent, step) = line.trim_start().strip_prefix('[')?.split_once('%')?;
    if step.contains("reimport") { percent.trim().parse().ok() } else { None }
}

/// Per game, when its last import that worked began. Locked while one runs: two at once would write the same files.
fn last_import(project: &Path) -> Arc<Mutex<Option<std::time::Instant>>> {
    static GAMES: Mutex<std::collections::BTreeMap<PathBuf, Arc<Mutex<Option<std::time::Instant>>>>> =
        Mutex::new(std::collections::BTreeMap::new());
    let key = project.canonicalize().unwrap_or_else(|_| project.to_path_buf());
    GAMES.lock().unwrap_or_else(|broken| broken.into_inner()).entry(key).or_default().clone()
}

/// Runs `import` once no other one of this game runs. One that began after this was called did the work already.
fn one_at_a_time(project: &Path, import: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
    let asked = std::time::Instant::now();
    let last = last_import(project);
    let mut last = last.lock().unwrap_or_else(|broken| broken.into_inner());
    if last.is_some_and(|began| began > asked) {
        return Ok(());
    }
    let began = std::time::Instant::now();
    import()?;
    *last = Some(began);
    Ok(())
}

/// Imports the game's files, after any other import of the same game. Meanwhile `work`, the caller's running work, tells how far that is.
pub fn import_project(bin: &Path, project: &Path, force: bool, work: &crate::modules::Working) -> anyhow::Result<()> {
    let imported = imported(project);
    // The engine reads only compiled Ember scripts. What is wrong with them shows in Problems, once Forge is open.
    _ = crate::lang::dot_ember::build(project);
    if !force && imported {
        return Ok(());
    }
    one_at_a_time(project, || {
        // The one it waited for did what was asked.
        if !force && self::imported(project) { Ok(()) } else { run_whole_import(bin, project, work) }
    })
}

fn run_whole_import(bin: &Path, project: &Path, work: &crate::modules::Working) -> anyhow::Result<()> {
    let imported = imported(project);
    let running = project.join(".godot").join(IMPORT_RUNNING);
    // Only the first time: a game that was imported before stays usable while it is done again.
    if !imported {
        _ = std::fs::create_dir_all(project.join(".godot"));
        _ = std::fs::write(&running, b"");
    }
    let before = work.say(IMPORTING);
    let name = if before.starts_with(IMPORTING) { before.clone() } else { IMPORTING.to_string() };
    work.say(name.clone());
    let mut result = run_import(bin, project, work, &name);
    if result.as_ref().is_ok_and(|ended| !ended.success()) {
        std::thread::sleep(std::time::Duration::from_millis(600));
        result = run_import(bin, project, work, &name);
    }
    work.say(before);
    let ended = result.context("The engine could not be started")?;
    // `--import` has crashed on exit after doing its work; what it wrote means the import itself succeeded.
    if !ended.success() && !written(project) {
        anyhow::bail!("The first import of the project failed: the engine stopped with {ended}");
    }
    _ = std::fs::remove_file(running);
    // The engine wrote its own list of class names.
    _ = crate::lang::dot_ember::build(project);
    let _ = std::fs::write(project.join(".godot").join(IMPORT_STAMP), b"");
    if let Some(root) = crate::workspace::current_folder().filter(|root| project.starts_with(root)) {
        let _ = crate::auto_export::keep_godot_ids(&root);
    }
    Ok(())
}

pub fn matching_uids(scene: &str, project: &Path) -> Option<String> {
    let mut changed = false;
    let lines: Vec<String> = scene
        .split('\n')
        .map(|line| {
            if !line.starts_with("[ext_resource ") {
                return line.to_string();
            }
            let value = |key: &str| {
                let at = line.find(&format!(" {key}=\""))? + key.len() + 3;
                Some(&line[at..at + line[at..].find('"')?])
            };
            let (Some(uid), Some(path)) = (value("uid"), value("path")) else { return line.to_string() };
            let Some(real) = std::fs::read_to_string(project.join(format!("{}.uid", path.trim_start_matches("res://"))))
                .ok()
                .map(|t| t.trim().to_string())
                .filter(|t| t.starts_with("uid://"))
            else {
                return line.to_string();
            };
            if real == uid {
                return line.to_string();
            }
            changed = true;
            line.replacen(&format!(" uid=\"{uid}\""), &format!(" uid=\"{real}\""), 1)
        })
        .collect();
    changed.then(|| lines.join("\n"))
}

pub fn repair_scene_uids(project: &Path) {
    for res in super::panels::scenes_in(project) {
        let file = project.join(res.trim_start_matches("res://"));
        if !file.extension().is_some_and(|e| e == "tscn") {
            continue;
        }
        if let Some(fixed) = std::fs::read_to_string(&file).ok().and_then(|t| matching_uids(&t, project)) {
            let _ = crate::util::files::save_file(&file, fixed.as_bytes());
        }
    }
}

pub fn needs_import(project: &Path) -> bool {
    let stamp: Option<std::time::SystemTime> = std::fs::metadata(project.join(".godot").join(IMPORT_STAMP)).and_then(|m| m.modified()).ok();
    fn walk(dir: &Path, stamp: Option<std::time::SystemTime>) -> bool {
        let Ok(rd) = std::fs::read_dir(dir) else { return false };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if p.is_dir() {
                // The engine never imports what is in such a folder, or in another game.
                let skipped = [".gdignore", crate::project::godot::GAME_FILE].iter().any(|file| p.join(file).exists());
                if !skipped && walk(&p, stamp) {
                    return true;
                }
                continue;
            }
            let Some(ext) = p.extension().and_then(|x| x.to_str()).map(|x| x.to_ascii_lowercase()) else { continue };
            if ext == "uid" {
                let cache = dir
                    .ancestors()
                    .find(|a| a.join(crate::project::godot::GAME_FILE).is_file())
                    .and_then(|a| std::fs::metadata(a.join(".godot").join("uid_cache.bin")).and_then(|m| m.modified()).ok());
                if let Ok(a) = std::fs::metadata(&p).and_then(|m| m.modified())
                    && cache.is_none_or(|c| a > c)
                    && stamp.is_none_or(|t| a > t)
                {
                    return true;
                }
                continue;
            }
            if !super::watch::IMPORTED.contains(&ext.as_str()) {
                continue;
            }
            let side = PathBuf::from(format!("{}.import", p.display()));
            let stale = match (std::fs::metadata(&p).and_then(|m| m.modified()), std::fs::metadata(&side).and_then(|m| m.modified())) {
                (Ok(a), Ok(b)) => a > b && stamp.map_or(true, |t| a > t),
                (_, Err(_)) => true,
                _ => false,
            };
            if stale {
                return true;
            }
        }
        false
    }
    walk(project, stamp)
}

pub static AUDIO_PEAKS: Mutex<Vec<(String, f32, f32)>> = Mutex::new(Vec::new());

pub(super) fn asked_renderer(project: &Path) -> String {
    let text: String = crate::project::godot::settings_text(project);
    super::pcfg::get(&text, "rendering/renderer/rendering_method")
        .map(|v| super::pcfg::unquote(&v))
        .unwrap_or_else(|| "forward_plus".into())
}

static OPENGL_FAILED: AtomicBool = AtomicBool::new(false);

pub fn draws_with_opengl() -> bool {
    !OPENGL_FAILED.load(Ordering::Acquire) && std::env::var("KILN_GL").map_or(true, |v| v != "0")
}

pub fn give_up_on_opengl(asked: &str) -> bool {
    asked == "gl_compatibility" && draws_with_opengl() && !OPENGL_FAILED.swap(true, Ordering::AcqRel)
}

static SIMPLER: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn graphics_steps(asked: &str) -> &'static [(Option<&'static str>, &'static str, &'static str)] {
    const MOBILE: (Option<&str>, &str, &str) = (Some("mobile"), "vulkan", "the Mobile renderer");
    const OPENGL: (Option<&str>, &str, &str) = (Some("gl_compatibility"), "opengl3", "OpenGL");
    match asked {
        "gl_compatibility" => &[OPENGL, MOBILE],
        "mobile" => &[(Some("mobile"), "vulkan", "the Mobile renderer"), OPENGL],
        _ => &[(None, "vulkan", "the full renderer"), MOBILE, OPENGL],
    }
}

pub fn try_simpler_graphics(asked: &str) -> Option<&'static str> {
    let steps = graphics_steps(asked);
    let next = SIMPLER.load(Ordering::Acquire) as usize + 1;
    let step = steps.get(next)?;
    if step.1 == "opengl3" && !draws_with_opengl() {
        return None;
    }
    SIMPLER.store(next as u8, Ordering::Release);
    Some(step.2)
}

pub(super) fn renderer_for(project: &Path) -> (Option<&'static str>, &'static str) {
    let asked = asked_renderer(project);
    let steps = graphics_steps(&asked);
    let (method, driver, _) = steps[(SIMPLER.load(Ordering::Acquire) as usize).min(steps.len() - 1)];
    if driver == "opengl3" && !draws_with_opengl() {
        return (Some("mobile"), "vulkan");
    }
    (method, driver)
}

fn parse_peaks(text: &str) -> Vec<(String, f32, f32)> {
    text.split('|')
        .filter_map(|entry| {
            let (name, levels) = entry.split_once('=')?;
            let (left, right) = levels.split_once(',')?;
            Some((name.to_string(), left.parse().unwrap_or(-200.0), right.parse().unwrap_or(-200.0)))
        })
        .collect()
}

const STAMPS_PER_LINE: usize = 600;

static STAMPS: std::sync::LazyLock<Mutex<(std::time::Instant, std::collections::HashMap<String, VecDeque<f32>>)>> =
    std::sync::LazyLock::new(|| Mutex::new((std::time::Instant::now(), std::collections::HashMap::new())));

pub fn stamp_restart() {
    if let Ok(mut stamps) = STAMPS.lock() {
        stamps.0 = std::time::Instant::now();
        stamps.1.clear();
    }
}

pub fn stamp(line: &str) {
    if let Ok(mut stamps) = STAMPS.lock() {
        if stamps.1.len() > 2000 {
            stamps.1.clear();
        }
        let at = stamps.0.elapsed().as_secs_f32();
        let times = stamps.1.entry(line.to_string()).or_default();
        if times.len() >= STAMPS_PER_LINE {
            times.pop_front();
        }
        times.push_back(at);
    }
}

pub fn stamp_of(line: &str, later: usize) -> Option<f32> {
    STAMPS.lock().ok().and_then(|stamps| {
        let times = stamps.1.get(line)?;
        times.len().checked_sub(later + 1).and_then(|at| times.get(at).copied())
    })
}

impl Host {
    pub fn start(
        bin: &Path,
        project: &Path,
        script: &Path,
        ctx: Option<eframe::egui::Context>,
        debug_port: Option<u16>,
    ) -> anyhow::Result<Host> {
        Self::start_any(bin, project, Some(script), None, ctx, debug_port, None)
    }
    pub fn start_game(
        bin: &Path,
        project: &Path,
        scene: &str,
        size: (u32, u32),
        ctx: Option<eframe::egui::Context>,
        debug_port: Option<u16>,
        log: Arc<Mutex<Vec<String>>>,
    ) -> anyhow::Result<Host> {
        Self::start_any(bin, project, None, Some((scene, size)), ctx, debug_port, Some(log))
    }
    fn start_any(
        bin: &Path,
        project: &Path,
        script: Option<&Path>,
        game: Option<(&str, (u32, u32))>,
        ctx: Option<eframe::egui::Context>,
        debug_port: Option<u16>,
        shared_log: Option<Arc<Mutex<Vec<String>>>>,
    ) -> anyhow::Result<Host> {
        let shm = if game.is_some() {
            let mut p = shm_path().into_os_string();
            p.push("-game");
            PathBuf::from(p)
        } else {
            shm_path()
        };
        let _ = std::fs::remove_file(&shm);
        let mut cmd = crate::quiet_command::quiet_command(bin);
        if let Some(p) = debug_port {
            cmd.args(["--remote-debug", &format!("tcp://127.0.0.1:{p}")]);
        }
        cmd.arg("--path").arg(project);
        if game.is_some() {
            let o = super::run_debug::opts();
            if o.movie {
                let mut file = std::path::PathBuf::from(if o.movie_path.trim().is_empty() { "movie.avi" } else { o.movie_path.trim() });
                if file.is_relative() {
                    file = project.join(file);
                }
                let fps: u32 = if o.movie_fps == 0 { 30 } else { o.movie_fps };
                cmd.arg("--write-movie").arg(file).args(["--fixed-fps", &fps.to_string()]);
                if o.movie_seconds > 0 {
                    cmd.args(["--quit-after", &(o.movie_seconds * fps).to_string()]);
                }
            }
        }
        if let Some(s) = script {
            cmd.arg("--script").arg(s);
        }
        if let Some((_, (w, h))) = game {
            cmd.args(["--resolution", &format!("{w}x{h}")]);
            cmd.env("KILN_GAME", "1");
        }
        cmd.env("KILN_HZ", display_hz().to_string());
        if let Some((_, (w, h))) = game {
            cmd.env("KILN_WIN", format!("{w}x{h}"));
        }
        let (method, driver) = renderer_for(project);
        if let Some(method) = method {
            cmd.args(["--rendering-method", method]);
        }
        let mut child = cmd.args(["--display-driver", "kiln", "--rendering-driver", driver]);
        if game.is_none() {
            child = child.args(["--max-fps", &display_hz().to_string()]);
        }
        let mut child = child.arg("--kiln-shm").arg(&shm);
        if let Some((scene, _)) = game {
            child = child.arg(scene);
            let own: String = super::run_debug::opts().args;
            if !own.trim().is_empty() {
                child = child.arg("--").args(own.split_whitespace());
            }
        }
        let mut child = child
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| anyhow::anyhow!("Could not start the engine: {e}"))?;
        // Now `kiln_system::shutdown::end_with_kiln`: keep what it gives for as long as the engine runs.
        crate::platform::session_end::track(child.id());
        let stdin = child.stdin.take().context("no stdin")?;
        let out = child.stdout.take().context("no stdout")?;
        let err = child.stderr.take().context("no stderr")?;
        if shared_log.is_none() {
            stamp_restart();
        }
        let waiting: Arc<Mutex<VecDeque<(u64, mpsc::Sender<String>)>>> = Arc::default();
        let ready = Arc::new(AtomicBool::new(false));
        let proto = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let p2 = proto.clone();
        let game_quit = Arc::new(AtomicBool::new(false));
        let gq2 = game_quit.clone();
        let quit_events = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let qe2 = quit_events.clone();
        let mouse_mode = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let mm2 = mouse_mode.clone();
        let window_mode = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let wm2 = window_mode.clone();
        let cursor_shape = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let cs2 = cursor_shape.clone();
        let cursor_img: Arc<Mutex<Option<CursorImg>>> = Arc::default();
        let edits = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let ed2 = edits.clone();
        let ci2 = cursor_img.clone();
        let log: Arc<Mutex<Vec<String>>> = shared_log.unwrap_or_default();
        let (w2, r2, l2, c2) = (waiting.clone(), ready.clone(), log.clone(), ctx.clone());
        let clipboard: Arc<Mutex<Option<String>>> = Default::default();
        let clip2 = clipboard.clone();
        std::thread::spawn(move || {
            let mut rd = BufReader::new(out);
            let mut line = vec![];
            loop {
                line.clear();
                if rd.read_until(b'\n', &mut line).unwrap_or(0) == 0 {
                    break;
                }
                let t = String::from_utf8_lossy(&line).trim_end().to_string();
                if let Some(rest) = t.strip_prefix("\u{1}KILN ") {
                    if rest == "GAMEQUIT" {
                        gq2.store(true, Ordering::Release);
                        qe2.fetch_add(1, Ordering::AcqRel);
                    } else if let Some(v) = rest.strip_prefix("READY") {
                        p2.store(v.trim().parse().unwrap_or(1), Ordering::Release);
                        r2.store(true, Ordering::Release);
                    } else if let Some(v) = rest.strip_prefix("AUDIO ") {
                        if let Ok(mut peaks) = AUDIO_PEAKS.lock() {
                            *peaks = parse_peaks(v);
                        }
                    } else if let Some(v) = rest.strip_prefix("CURSORIMG ") {
                        let nums: Vec<i64> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                        if nums.len() == 4 && nums[0] > 0 && nums[1] > 0 && nums[0] * nums[1] <= 256 * 256 {
                            let mut buf = vec![0u8; (nums[0] * nums[1] * 4) as usize];
                            if rd.read_exact(&mut buf).is_err() {
                                break;
                            }
                            if let Ok(mut c) = ci2.lock() {
                                let rev = c.as_ref().map_or(0, |x| x.rev) + 1;
                                *c = Some(CursorImg {
                                    w: nums[0] as usize,
                                    h: nums[1] as usize,
                                    hx: nums[2] as f32,
                                    hy: nums[3] as f32,
                                    rgba: buf,
                                    rev,
                                });
                            }
                        } else if let Ok(mut c) = ci2.lock() {
                            *c = None;
                        }
                        if let Some(c) = &c2 {
                            c.request_repaint();
                        }
                    } else if let Some(v) = rest.strip_prefix("RUMBLE ") {
                        if let Some(asked) = super::pad::parse_rumble(v) {
                            super::pad::rumble(asked);
                        }
                    } else if let Some(v) = rest.strip_prefix("CLIP ") {
                        if let Ok(mut copied) = clip2.lock() {
                            *copied = String::from_utf8(crate::util::text::unb64_lossy(v.trim())).ok();
                        }
                        if let Some(c) = &c2 {
                            c.request_repaint();
                        }
                    } else if let Some(v) = rest.strip_prefix("CURSOR ") {
                        cs2.store(v.trim().parse().unwrap_or(0), Ordering::Release);
                        if let Some(c) = &c2 {
                            c.request_repaint();
                        }
                    } else if let Some(v) = rest.strip_prefix("WINDOWMODE ") {
                        wm2.store(v.trim().parse().unwrap_or(0), Ordering::Release);
                        if let Some(c) = &c2 {
                            c.request_repaint();
                        }
                    } else if let Some(v) = rest.strip_prefix("CHANGED ") {
                        ed2.store(v.trim().parse().unwrap_or(0), Ordering::Release);
                    } else if let Some(v) = rest.strip_prefix("MOUSE ") {
                        mm2.store(v.trim().parse().unwrap_or(0), Ordering::Release);
                    } else if let Some((n, id)) = rest.strip_prefix("R ").and_then(reply_head) {
                        let mut buf = vec![0u8; n];
                        if rd.read_exact(&mut buf).is_err() {
                            break;
                        }
                        if let Some(tx) = w2.lock().ok().and_then(|mut q| take_waiting(&mut q, id)) {
                            let _ = tx.send(String::from_utf8_lossy(&buf).into_owned());
                        }
                    }
                } else if let Ok(mut l) = l2.lock() {
                    stamp(&t);
                    l.push(t);
                }
                if let Some(c) = &c2 {
                    c.request_repaint();
                }
            }
        });
        let l3 = log.clone();
        std::thread::spawn(move || {
            for t in BufReader::new(err).lines().map_while(Result::ok) {
                if let Ok(mut l) = l3.lock() {
                    stamp(&t);
                    l.push(t);
                }
            }
        });
        let shm2: PathBuf = PathBuf::from(format!("{}.game", shm.display()));
        Ok(Host {
            child,
            stdin,
            waiting,
            next_id: 0,
            spare: Vec::new(),
            ready,
            proto,
            game_quit,
            quit_events,
            mouse_mode,
            window_mode,
            cursor_shape,
            cursor_img,
            edits,
            log,
            shm,
            file: None,
            seq: 0,
            project: project.to_path_buf(),
            live: false,
            shm2,
            file2: None,
            seq2: 0,
            is_game: game.is_some(),
            clipboard,
        })
    }
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
    pub fn exit_note(&mut self) -> Option<String> {
        match self.child.try_wait() {
            Ok(Some(st)) if !st.success() => Some(match (st.code(), signal_of(&st)) {
                (Some(c), _) => format!("The game stopped with exit code {c}"),
                (None, Some(sig)) => format!("The game crashed (signal {sig})"),
                _ => "The game stopped unexpectedly".into(),
            }),
            _ => None,
        }
    }
    /// How many edits the host has announced (`KILN CHANGED`): polls of state that only edits change wait for it.
    pub fn edits(&self) -> u64 {
        self.edits.load(Ordering::Acquire)
    }
    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }
    pub fn proto(&self) -> u32 {
        self.proto.load(Ordering::Acquire)
    }
    fn expect_reply(&mut self) -> (u64, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel();
        self.next_id += 1;
        if let Ok(mut q) = self.waiting.lock() {
            q.push_back((self.next_id, tx));
        }
        (self.next_id, rx)
    }
    pub fn eval(&mut self, src: &str) -> mpsc::Receiver<String> {
        let (id, rx) = self.expect_reply();
        let _ = self.stdin.write_all(format!("eval {} {id}\n", src.len()).as_bytes());
        let _ = self.stdin.write_all(src.as_bytes());
        let _ = self.stdin.flush();
        rx
    }
    pub fn api(&mut self, method: &str, json: &str) -> mpsc::Receiver<String> {
        let (id, rx) = self.expect_reply();
        let payload = format!("{method}\n{json}");
        let _ = self.stdin.write_all(format!("api {} {id}\n", payload.len()).as_bytes());
        let _ = self.stdin.write_all(payload.as_bytes());
        let _ = self.stdin.flush();
        rx
    }
    pub fn set_live(&mut self, on: bool) {
        if self.live != on {
            self.live = on;
            self.send(format!("live {}\n", on as i32));
        }
    }
    fn send(&mut self, s: String) {
        let _ = self.stdin.write_all(s.as_bytes());
        let _ = self.stdin.flush();
    }
    pub fn mouse(&mut self, x: f32, y: f32, buttons: i32, changed: i32, pressed: bool, wheel: f32) {
        self.mouse_rel(x, y, buttons, changed, pressed, wheel, 0.0, 0.0);
    }
    pub fn mouse_rel(&mut self, x: f32, y: f32, buttons: i32, changed: i32, pressed: bool, wheel: f32, rx: f32, ry: f32) {
        self.send(format!("mouse {x} {y} {buttons} {changed} {} {wheel} {rx} {ry}\n", pressed as i32));
    }
    pub fn key(&mut self, keycode: i64, unicode: u32, pressed: bool, mods: i32) {
        self.key_full(keycode, keycode, unicode, pressed, mods);
    }
    pub fn key_full(&mut self, keycode: i64, physical: i64, unicode: u32, pressed: bool, mods: i32) {
        self.send(format!("key {keycode} {unicode} {} {mods} {physical}\n", pressed as i32));
    }
    pub fn joy_button(&mut self, dev: i32, idx: i32, pressed: bool) {
        self.send(format!("joyb {dev} {idx} {}\n", pressed as i32));
    }
    pub fn joy_axis(&mut self, dev: i32, axis: i32, value: f32) {
        self.send(format!("joya {dev} {axis} {value}\n"));
    }
    pub fn cursor_shape(&self) -> u32 {
        self.cursor_shape.load(Ordering::Acquire)
    }
    pub fn cursor_image(&self) -> Option<(usize, usize, f32, f32, u32)> {
        self.cursor_img.lock().ok().and_then(|c| c.as_ref().map(|x| (x.w, x.h, x.hx, x.hy, x.rev)))
    }
    pub fn cursor_pixels(&self) -> Option<Vec<u8>> {
        self.cursor_img.lock().ok().and_then(|c| c.as_ref().map(|x| x.rgba.clone()))
    }
    pub fn window_mode(&self) -> u32 {
        self.window_mode.load(Ordering::Acquire)
    }
    pub fn mouse_mode(&self) -> u32 {
        self.mouse_mode.load(Ordering::Acquire)
    }
    pub fn frame(&mut self) -> Option<Frame> {
        if self.file.is_none() {
            self.file = File::open(&self.shm).ok();
        }
        let f = self.file.as_ref()?;
        let seen = self.seq;
        let (frame, seq) = Self::read_frame(f, seen, &mut self.spare)?;
        self.seq = seq;
        Some(frame)
    }
    pub fn game_frame(&mut self) -> Option<Frame> {
        if self.is_game { self.frame() } else { self.frame_game() }
    }
    pub fn set_clipboard(&mut self, text: &str) {
        self.send(format!("clip {}\n", crate::util::text::b64(text.as_bytes())));
    }
    pub fn take_clipboard(&self) -> Option<String> {
        self.clipboard.lock().ok().and_then(|mut copied| copied.take())
    }
    pub fn gsize(&mut self, w: u32, h: u32) {
        self.send(format!("gsize {w} {h}\n"));
    }
    pub fn greload(&mut self, res: &str) {
        self.send(format!("greload {res}\n"));
    }
    pub fn mexit(&mut self) {
        self.send("mexit\n".to_string());
    }
    pub fn gfocus(&mut self, on: bool) {
        self.send(format!("gfocus {}\n", on as i32));
    }
    pub fn gfps(&mut self, hz: u32) {
        self.send(format!("gfps {hz}\n"));
    }
    pub fn gaudio(&mut self) {
        self.send("gaudio\n".to_string());
    }
    pub fn gscale(&mut self, scale: f32) {
        self.send(format!("gscale {scale}\n"));
    }
    pub fn gpause(&mut self, on: bool) {
        self.send(format!("gpause {}\n", on as i32));
    }
    pub fn frame_game(&mut self) -> Option<Frame> {
        if self.file2.is_none() {
            self.file2 = File::open(&self.shm2).ok();
        }
        let f = self.file2.as_ref()?;
        let seen = self.seq2;
        let (frame, seq) = Self::read_frame(f, seen, &mut self.spare)?;
        self.seq2 = seq;
        Some(frame)
    }
    pub fn recycle(&mut self, frame: Frame) {
        self.spare = frame.rgba;
    }
    fn read_seq(f: &File) -> Option<u32> {
        let mut seq = [0u8; 4];
        if read_at(f, &mut seq, 12).ok()? < 4 {
            return None;
        }
        Some(u32::from_le_bytes(seq))
    }
    // The engine keeps the count odd while it writes pixels (a seqlock): a frame read during a write, or overwritten
    // while being copied, is dropped instead of shown torn.
    fn read_frame(f: &File, seen: u32, spare: &mut Vec<u8>) -> Option<(Frame, u32)> {
        let mut head = [0u8; 16];
        if read_at(f, &mut head, 0).ok()? < 16 {
            return None;
        }
        if u32::from_le_bytes(head[0..4].try_into().ok()?) != 0x4B46524D {
            return None;
        }
        let (w, h, seq) = (
            u32::from_le_bytes(head[4..8].try_into().ok()?) as usize,
            u32::from_le_bytes(head[8..12].try_into().ok()?) as usize,
            u32::from_le_bytes(head[12..16].try_into().ok()?),
        );
        if seq == seen || seq % 2 == 1 || w == 0 || h == 0 || w * h * 4 > 4096 * 2304 * 4 {
            return None;
        }
        let mut rgba = std::mem::take(spare);
        rgba.resize(w * h * 4, 0);
        let mut got = 0;
        while got < rgba.len() {
            let n = read_at(f, &mut rgba[got..], 16 + got as u64).ok()?;
            if n == 0 {
                return None;
            }
            got += n;
        }
        if Self::read_seq(f)? != seq {
            *spare = rgba;
            return None;
        }
        Some((Frame { w, h, rgba }, seq))
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.stdin.write_all(b"quit\n");
        let _ = self.stdin.flush();
        let asked = std::time::Instant::now();
        while asked.elapsed() < std::time::Duration::from_millis(700) && matches!(self.child.try_wait(), Ok(None)) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        crate::platform::session_end::untrack(self.child.id());
        let _ = std::fs::remove_file(&self.shm);
        let _ = std::fs::remove_file(&self.shm2);
    }
}

// Only Hyprland is asked for the refresh rate (hyprctl); other desktops get 60 Hz unless KILN_GAME_HZ is set.
pub fn display_hz() -> u32 {
    static HZ: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *HZ.get_or_init(|| {
        if let Some(v) = std::env::var("KILN_GAME_HZ").ok().and_then(|v| v.parse::<u32>().ok()) {
            return v.clamp(15, 360);
        }
        let out = crate::quiet_command::quiet_command("hyprctl").args(["monitors", "-j"]).output().ok().filter(|o| o.status.success());
        let parsed: Option<u32> = out.and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok()).and_then(|v| {
            let list = v.as_array()?;
            let m = list.iter().find(|m| m["focused"].as_bool() == Some(true)).or(list.first())?;
            Some(m["refreshRate"].as_f64()?.round() as u32)
        });
        parsed.unwrap_or(60).clamp(30, 240)
    })
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/host/import_tests.rs"]
mod import_tests;
#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/host/uid_tests.rs"]
mod uid_tests;

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/host/stamp_tests.rs"]
mod stamp_tests;

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/host/host/protocol_tests.rs"]
mod protocol_tests;
