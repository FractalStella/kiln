//! What Kiln's windows hear besides what egui brings them: pens, controllers, and what is dropped.
//!
//! eframe asks for it only for the main window ([`eframe::App::raw_input_hook`]). The others are reached by a plugin of egui.
use eframe::wgpu::rwh::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use eframe::{CreationContext, window_surfaces};
use egui::{Context, DroppedFile, DroppedFileHandle, Event, HoveredFile, RawInput, ViewportId};
use kiln_commands::buttons::{self, Press};
use kiln_saving::brought::{self, Failure};
use kiln_settings::folders::Folders;
use kiln_system::controllers;
use kiln_system::drops::{Drag, Dropped, Drops};
use kiln_system::pen::{PenFrame, Pens};
use kiln_system::shutdown;
use kiln_system::window::{Host, Screen};
use kiln_work::pen::{Pen, absorb};
use kiln_work::pointer::steady_hover;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

/// The most frames of a pen that wait for a window. One that is hidden does not draw, and takes none.
const MOST_WAITING: usize = 512;
/// A button that was pressed longer ago does nothing any more: the window was hidden, or busy.
const TOO_OLD: Duration = Duration::from_millis(500);

/// Reads the pens and the drops, and gives them to the windows.
pub struct Input {
    pens: Option<Pens>,
    drops: Option<Drops>,
    pen: Pen,
    /// What waits for each window until it draws.
    waiting: HashMap<ViewportId, Waiting>,
    /// The window that something is dragged over.
    over: Option<ViewportId>,
    /// The files of what was dropped, made beside the window.
    files: (Sender<Made>, Receiver<Made>),
    /// The buttons of controllers, and when each went down or up. The window that the user is in takes them.
    buttons: (Sender<Moved>, Receiver<Moved>),
    folder: PathBuf,
    failures: Vec<(ViewportId, Failure)>,
    is_watched: bool,
}

/// The files of what was dropped on a window, or why there are none.
type Made = (ViewportId, Result<Vec<PathBuf>, Failure>);

/// A button that went down or up, and when.
pub type Moved = (Press, Instant);

/// What waits for a window.
#[derive(Default)]
struct Waiting {
    pen: Vec<PenFrame>,
    files: Vec<PathBuf>,
}

impl Input {
    /// Hears nothing by itself yet. What is dropped is saved in the folder for what can be made again.
    pub fn new(folders: &Folders) -> Input {
        Input {
            pens: None,
            drops: None,
            pen: Pen::default(),
            waiting: HashMap::new(),
            over: None,
            files: channel(),
            buttons: channel(),
            folder: folders.cache.join(brought::FOLDER),
            failures: vec![],
            is_watched: false,
        }
    }

    /// Begins to read the pens, the drops and the controllers, for all windows of this Kiln.
    pub fn start(folders: &Folders, cc: &CreationContext<'_>) -> Shared {
        let (screen, host) = (screen(cc), Arc::new(Windows(cc.egui_ctx.clone())));
        let mut input = Input::new(folders);
        input.pens = Pens::start(screen, host.clone());
        input.drops = Drops::start(screen, host);
        let (to, ctx) = (input.buttons(), cc.egui_ctx.clone());
        controllers::start(move |button, down| {
            // Pressed in another program: Kiln does not even wake up.
            let is_used = |window: &ViewportId| ctx.input_for(*window, |i| i.focused);
            let Some((window, _)) = window_surfaces::all().into_iter().find(|(window, _)| is_used(window)) else { return };
            // Nobody listens any more when this fails.
            let _ = to.send((Press { button, down }, Instant::now()));
            ctx.request_repaint_of(window);
        });
        let folder = input.folder.clone();
        thread::spawn(move || brought::tidy(&folder, brought::KEPT));
        Shared::new(input, &cc.egui_ctx)
    }

    /// Where the buttons of controllers are told.
    pub fn buttons(&self) -> Sender<Moved> {
        self.buttons.0.clone()
    }

    /// Reads what the system says, and adds to `raw` what is for its window.
    pub fn feed(&mut self, ctx: &Context, raw: &mut RawInput) {
        let windows = window_surfaces::all();
        let numbers: Vec<usize> = windows.iter().map(|(_, number)| *number).collect();
        if !self.is_watched
            && let Some(main) = window_surfaces::surface_of(ViewportId::ROOT)
        {
            shutdown::watch(main);
            self.is_watched = true;
        }
        let (mut frames, mut drags) = (vec![], vec![]);
        if let Some(pens) = &mut self.pens {
            pens.watch(&numbers);
            frames.extend(pens.frames());
        }
        if let Some(drops) = &mut self.drops {
            drops.watch(&numbers);
            drags.extend(drops.drags());
        }
        self.hear(ctx, &windows, frames, drags);
        self.give(ctx, raw);
    }

    /// Takes what the system says of these windows.
    pub fn hear(&mut self, ctx: &Context, windows: &[(ViewportId, usize)], frames: Vec<PenFrame>, drags: Vec<(usize, Drag)>) {
        let window_of = |number: usize| windows.iter().find(|(_, known)| *known == number).map(|(window, _)| *window);
        for frame in frames {
            let Some(window) = window_of(frame.window) else { continue };
            let waiting = &mut self.waiting.entry(window).or_default().pen;
            if waiting.len() < MOST_WAITING {
                waiting.push(frame);
            }
        }
        for (number, drag) in drags {
            let Some(window) = window_of(number) else { continue };
            match drag {
                Drag::Over => self.over = Some(window),
                Drag::Gone => self.over = None,
                Drag::Dropped(dropped) => self.make_files(ctx, window, dropped),
                Drag::Unreadable => {
                    let words = "What was dropped could not be read. Save it as a file, then drop the file";
                    let why = Some("It is too big, or the program it came from does not answer".into());
                    self.failures.push((window, Failure { words, why }));
                }
            }
        }
        for (window, made) in self.files.1.try_iter() {
            match made {
                Ok(files) => self.waiting.entry(window).or_default().files.extend(files),
                Err(failure) => self.failures.push((window, failure)),
            }
        }
    }

    /// Makes files of what was dropped on a window. Beside it: a picture can come from the web.
    fn make_files(&self, ctx: &Context, window: ViewportId, dropped: Dropped) {
        if let Dropped::Files(files) = dropped {
            // Nobody listens any more when this fails.
            let _ = self.files.0.send((window, Ok(files)));
            return;
        }
        let (to, folder, ctx) = (self.files.0.clone(), self.folder.clone(), ctx.clone());
        thread::spawn(move || {
            let _ = to.send((window, brought::files(dropped, &folder)));
            ctx.request_repaint_of(window);
        });
    }

    /// Adds to `raw` what waits for its window.
    pub fn give(&mut self, ctx: &Context, raw: &mut RawInput) {
        let window = raw.viewport_id;
        let Waiting { pen, files } = self.waiting.remove(&window).unwrap_or_default();
        // A window that opens again must not find what was for it before it closed.
        self.waiting.retain(|window, _| raw.viewports.contains_key(window));
        self.over = self.over.filter(|window| raw.viewports.contains_key(window));
        if !pen.is_empty() {
            let newest =
                raw.events.iter().rev().find_map(|event| if let Event::ModifiersChanged(held) = event { Some(*held) } else { None });
            // By its id: egui can still be in another window.
            let held = newest.unwrap_or_else(|| ctx.input_for(window, |input| input.modifiers));
            let zoom = ctx.zoom_factor();
            raw.events.extend(pen.iter().flat_map(|frame| self.pen.events(frame, zoom, held)));
        }
        if self.over == Some(window) {
            raw.hovered_files.push(HoveredFile::default());
        }
        raw.dropped_files.extend(files.into_iter().map(|file| Arc::new(OnDisk(file)) as DroppedFileHandle));
        steady_hover(ctx, raw, !pen.is_empty());
        absorb(ctx, raw);
        let moved: Vec<Moved> = if raw.focused { self.buttons.1.try_iter().collect() } else { vec![] };
        let is_new = |(press, at): Moved| (!press.down || at.elapsed() < TOO_OLD).then_some(press);
        buttons::give(ctx, raw, moved.into_iter().filter_map(is_new));
    }

    /// What went wrong since the last call, and in which window.
    pub fn failures(&mut self) -> Vec<(ViewportId, Failure)> {
        std::mem::take(&mut self.failures)
    }
}

/// A file that was dropped.
#[derive(Debug)]
struct OnDisk(PathBuf);

impl DroppedFile for OnDisk {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// Kiln's windows, for the readers.
struct Windows(Context);

impl Host for Windows {
    fn has(&self, window: usize) -> bool {
        window_surfaces::viewport_of(window).is_some()
    }

    fn draw(&self, window: usize) {
        if let Some(window) = window_surfaces::viewport_of(window) {
            self.0.request_repaint_of(window);
        }
    }
}

/// The window system that Kiln draws on.
fn screen(cc: &CreationContext<'_>) -> Screen {
    let display = cc.display_handle().map(|handle| handle.as_raw());
    let window = cc.window_handle().map(|handle| handle.as_raw());
    match (display, window) {
        (Ok(RawDisplayHandle::Wayland(wayland)), _) => Screen::Wayland(wayland.display),
        (_, Ok(RawWindowHandle::Win32(_))) => Screen::Windows,
        (_, Ok(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_))) => Screen::X11,
        _ => Screen::Other,
    }
}

/// The input that all windows share. The program holds it: the readers must end before the windows close, and the plugins of
/// egui can live longer.
pub struct Shared(Arc<Mutex<Input>>);

impl Shared {
    /// Gives `input` to every window but the main one, which eframe asks for itself.
    pub fn new(input: Input, ctx: &Context) -> Shared {
        let shared = Arc::new(Mutex::new(input));
        ctx.add_plugin(OtherWindows { input: Arc::downgrade(&shared), fed: HashMap::new() });
        Shared(shared)
    }

    pub fn get(&self) -> MutexGuard<'_, Input> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Feeds every window but the main one.
struct OtherWindows {
    input: Weak<Mutex<Input>>,
    /// The last frame that each window was fed in. egui asks in every pass of a frame, and the first one has the input.
    fed: HashMap<ViewportId, u64>,
}

impl egui::Plugin for OtherWindows {
    fn debug_name(&self) -> &'static str {
        "kiln_input"
    }

    fn input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        let window = raw.viewport_id;
        let frame = ctx.cumulative_frame_nr_for(window);
        if window == ViewportId::ROOT || self.fed.insert(window, frame) == Some(frame) {
            return;
        }
        self.fed.retain(|window, _| raw.viewports.contains_key(window));
        if let Some(input) = self.input.upgrade() {
            input.lock().unwrap_or_else(PoisonError::into_inner).feed(ctx, raw);
        }
    }
}
