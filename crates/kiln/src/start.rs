//! What happens before the window opens.
use crate::app::{App, Trouble};
use crate::arguments::Arguments;
use crate::input::Input;
use crate::place::Follow;
use crate::updates::{self, Installed};
use crate::{card, crash, icon, modules, version};
use eframe::egui_wgpu::WgpuSetup;
use eframe::{NativeOptions, Renderer, wgpu};
use egui::ViewportBuilder;
use kiln_settings::folders::Folders;
use kiln_sharing::driver;
use kiln_system::background;
use kiln_system::programs::quiet_command;
use kiln_updates::update::{self, Start};
use std::ffi::OsString;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How long a new version has to open its window before the old one comes back.
const PATIENCE: Duration = Duration::from_secs(60);
/// The longest that Kiln waits for a file that is still written when it closes.
const LAST_SAVE: Duration = Duration::from_secs(60);

/// Runs Kiln until it closes.
pub fn run(arguments: Vec<OsString>) -> ExitCode {
    // Git starts Kiln for every file that it merges.
    if arguments.first().is_some_and(|first| first == driver::FLAG) {
        let names: Vec<String> = arguments[1..].iter().map(|name| name.to_string_lossy().into_owned()).collect();
        let answer = driver::run(&names, modules::DOCUMENTS, |words| eprintln!("{words}"));
        return ExitCode::from(u8::try_from(answer).unwrap_or(1));
    }
    let read = match Arguments::read(arguments.iter().cloned()) {
        Ok(read) => read,
        Err(why) => return fail(why),
    };
    let Some(folders) = folders(&read) else {
        return fail("The system does not say where Kiln can keep its settings. Start it with --folder FOLDER");
    };
    crash::write_reports(Some(folders.state.clone()));

    let mut trouble = None;
    let installed = installed(&folders, &read);
    match installed.as_ref().map(|installed| installed.kiln.at_start(&arguments, PATIENCE)) {
        Some(Start::Leave) => return ExitCode::SUCCESS,
        Some(Start::NotUpdated(why)) => trouble = Some(Trouble { words: "Kiln was not updated", why }),
        Some(Start::Open) | None => {}
    }
    if version::is_beta()
        && read.folder.is_none()
        && let Some(finished) = Folders::of_user(false)
        && let Err(e) = folders.begin_like(&finished, &[kiln_window::UNSAVED, crash::FOLDER])
    {
        trouble = trouble.or(Some(Trouble { words: "Your settings from Kiln could not be copied to this beta", why: e.to_string() }));
    }

    let place = Follow::open(&folders.state).ok();
    let options = options(place.as_ref());
    let (restarts, program) = (Arc::new(AtomicBool::new(false)), installed.as_ref().map(|installed| installed.kiln.program.clone()));
    let asked = restarts.clone();
    let open = move |cc: &eframe::CreationContext<'_>| {
        let input = Input::start(&folders, cc);
        if let Some(state) = &cc.wgpu_render_state {
            card::give(&cc.egui_ctx, state);
        }
        let app = App::new(&cc.egui_ctx, folders, &read, version::is_beta(), installed);
        let app = app.follows(place).hears(input).tells(trouble).restarts(asked);
        Ok(Box::new(app) as Box<dyn eframe::App>)
    };
    let ended = eframe::run_native(version::name(), options, Box::new(open));
    if !background::wait(LAST_SAVE) {
        eprintln!("Kiln closed before everything was written");
    }
    // The Kiln that starts now puts the new one in its place first.
    if restarts.load(Ordering::Relaxed)
        && let Some(program) = program
        && let Err(e) = quiet_command(&program).spawn()
    {
        return fail(&format!("Kiln could not start again. Start it yourself, and it updates then.\n\n{e}"));
    }
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&format!("Kiln's window could not open. A newer driver for the graphics card can help.\n\n{e}")),
    }
}

/// Says why Kiln does not open. On Windows it has no terminal, so a window of the system says it.
fn fail(words: &str) -> ExitCode {
    eprintln!("{words}");
    kiln_saving::choose::tell(version::name(), words);
    ExitCode::FAILURE
}

/// Where this Kiln keeps things. One that was built to work on Kiln has a folder of its own, beside those of the user's Kiln.
fn folders(arguments: &Arguments) -> Option<Folders> {
    if let Some(folder) = &arguments.folder {
        return Some(Folders::inside(&std::path::absolute(folder).ok()?));
    }
    let own = Folders::of_user(version::is_beta())?;
    if cfg!(debug_assertions) { Some(Folders::inside(&own.state.with_file_name("development"))) } else { Some(own) }
}

/// This Kiln, for updates. None for one that was built to work on Kiln, or that was started to try
/// something in another folder: those are never replaced.
fn installed(folders: &Folders, arguments: &Arguments) -> Option<Installed> {
    if cfg!(debug_assertions) || arguments.folder.is_some() {
        return None;
    }
    let kiln = update::Kiln {
        version: version::version(),
        program: std::env::current_exe().ok()?,
        tools: folders.tools.clone(),
        settings: folders.settings.clone(),
    };
    Some(Installed { kiln, list: updates::LIST.into() })
}

/// The window, and the graphics card for what modules draw in 3D.
fn options(place: Option<&Follow>) -> NativeOptions {
    let mut window = place.map(Follow::place).unwrap_or_default().give(ViewportBuilder::default().with_title(version::name()));
    if let Some(icon) = icon::icon(version::is_beta()) {
        window = window.with_icon(icon);
    }
    let mut options = NativeOptions { viewport: window, renderer: Renderer::Wgpu, persist_window: false, ..Default::default() };
    if let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.power_preference = wgpu::PowerPreference::HighPerformance;
        // As large as the card can: the picture of a large painting does not fit in the usual limits.
        setup.device_descriptor = Arc::new(|adapter| {
            let most = adapter.limits();
            wgpu::DeviceDescriptor {
                label: Some("kiln"),
                required_limits: wgpu::Limits {
                    max_texture_dimension_2d: most.max_texture_dimension_2d,
                    max_buffer_size: most.max_buffer_size,
                    max_storage_buffer_binding_size: most.max_storage_buffer_binding_size,
                    ..wgpu::Limits::default()
                },
                ..Default::default()
            }
        });
    }
    options
}
