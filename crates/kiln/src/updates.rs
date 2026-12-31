//! What the user sees of a new version of Kiln: a button in the top bar, a window that says what is new, and the restart.
//! Finding a version, getting it and changing to it is in `kiln_updates`.
use egui::{Context, Label, RichText, ScrollArea, Ui, vec2};
use kiln_controls::{Answer, Button, Dialog, message, tip};
use kiln_downloads::get::{Progress, Result};
use kiln_look::Icon;
use kiln_look::colours::{TEXT, TEXT_SECONDARY};
use kiln_look::sizes::{CONTROL, gap, text};
use kiln_system::background::{self, Job};
use kiln_updates::list::{self, Release};
use kiln_updates::update::{self, Update};
use kiln_window::{Level, Request, Requests};
use semver::Version;
use std::env::consts::{ARCH, EXE_SUFFIX, OS};
use std::sync::Arc;
use std::time::Duration;

/// The list of versions, for finished ones and betas. The scripts that publish Kiln do not write it yet.
pub const LIST: &str = "https://kiln.genofrac.com/downloads/versions.json";
/// Where every version can be downloaded by hand.
const PAGE: &str = "https://github.com/FractalStella/kiln-releases/releases";

/// The room for how far the download is, in the top bar.
const PROGRESS_W: f32 = 180.0;
/// How often that is drawn again.
const LOOK: Duration = Duration::from_millis(250);
/// In a window that is narrower, the button is only an icon.
const WORDS_FROM: f32 = 900.0;
/// What is new scrolls from this height on.
const NOTES: f32 = 320.0;

/// The Kiln on the disk that this one was started from, and where it hears of new ones.
#[derive(Clone, Debug)]
pub struct Installed {
    pub kiln: update::Kiln,
    /// The address of the list of versions.
    pub list: String,
}

/// How far it is.
enum State {
    /// Nothing is new, or it is not known: without a network there is nothing to say.
    Nothing,
    Looking(Option<Job<Result<Vec<Release>>>>),
    /// The versions that are newer, the newest first, and why the last try to get it failed.
    Found(Vec<Release>, Option<String>),
    Getting(Vec<Release>, Arc<Progress>, Option<Job<Result<()>>>),
    /// The next start changes to it.
    Ready(Version),
}

/// The new version, for the program that shows it.
pub struct Updates {
    installed: Option<Installed>,
    /// Betas count too.
    betas: bool,
    state: State,
    /// What is new is shown.
    open: bool,
    /// The version that the user was told of.
    told: Option<Version>,
}

impl Updates {
    /// Begins to look for a new version. With `betas` those count too. Without `installed` it never does anything.
    pub fn look(ctx: &Context, installed: Option<Installed>, betas: bool) -> Updates {
        let mut updates = Updates { installed, betas, state: State::Nothing, open: false, told: None };
        updates.begin(ctx);
        updates
    }

    /// Reads the list of versions on a thread.
    fn begin(&mut self, ctx: &Context) {
        let Some(Installed { kiln, list }) = self.installed.clone() else { return };
        let (betas, wake) = (self.betas, ctx.clone());
        let look = move || Ok(list::newer(list::read(&list)?, &kiln.version, betas));
        self.state = State::Looking(Some(background::start(move || wake.request_repaint(), look)));
    }

    /// Hears how far the work is, and shows what is new when that was asked. Looks again when the user changed whether `betas`
    /// count, but not while one is downloaded or ready.
    pub fn go_on(&mut self, ctx: &Context, kiln: &mut Requests, betas: bool) {
        if betas != self.betas && matches!(self.state, State::Nothing | State::Looking(_) | State::Found(..)) {
            self.betas = betas;
            self.open = false;
            self.begin(ctx);
        }
        match &mut self.state {
            State::Looking(job) => {
                let Some(answer) = background::take(job) else { return };
                self.state = match answer {
                    Some(Ok(new)) if !new.is_empty() => {
                        let version = &new[0].version;
                        if self.told.as_ref() != Some(version) {
                            kiln.say(Level::Info, format!("Kiln {version} is here. The button at the top shows what is new"));
                            self.told = Some(version.clone());
                        }
                        State::Found(new, None)
                    }
                    _ => State::Nothing,
                };
            }
            State::Getting(new, _, job) => {
                let Some(answer) = background::take(job) else {
                    ctx.request_repaint_after(LOOK);
                    return;
                };
                let why = match answer {
                    Some(Ok(())) => None,
                    Some(Err(why)) => Some(why.to_string()),
                    None => Some("The download stopped".into()),
                };
                let new = std::mem::take(new);
                let version = new[0].version.clone();
                self.state = if let Some(why) = why {
                    kiln.say_more(Level::Error, format!("Kiln {version} could not be downloaded"), why.clone());
                    State::Found(new, Some(why))
                } else {
                    kiln.say(Level::Done, format!("Kiln {version} is ready. It starts when you restart Kiln"));
                    State::Ready(version)
                };
            }
            State::Found(new, failed) if self.open => match show_new(ctx, new, failed.as_deref(), self.installed.as_ref()) {
                Answer::Waiting => {}
                Answer::Cancel => self.open = false,
                Answer::Main => {
                    self.open = false;
                    self.get(ctx);
                }
                Answer::Other(_) => {
                    if let Err(e) = opener::open(PAGE) {
                        kiln.say_more(Level::Warning, format!("The page could not be opened: {PAGE}"), e.to_string());
                    }
                }
            },
            State::Nothing | State::Found(..) | State::Ready(_) => {}
        }
    }

    /// Begins to download the newest version. This Kiln goes on as it is.
    fn get(&mut self, ctx: &Context) {
        let (State::Found(new, _), Some(Installed { kiln, .. })) = (&mut self.state, self.installed.clone()) else { return };
        let new = std::mem::take(new);
        let (newest, progress, wake) = (new[0].clone(), Arc::new(Progress::default()), ctx.clone());
        let shown = progress.clone();
        let get = move || {
            // The Blender scripts and the engine come along once the modules that use them are here.
            let update = Update { program: newest.source(&program())?, version: newest.version, tools: vec![] };
            kiln.prepare(&update, &progress)
        };
        self.state = State::Getting(new, shown, Some(background::start(move || wake.request_repaint(), get)));
    }

    /// Draws its part of the top bar: nothing most of the time.
    pub fn show(&mut self, ui: &mut Ui, kiln: &mut Requests) {
        let has_room = ui.ctx().content_rect().width() >= WORDS_FROM;
        let button = |name: String, icon: Icon| if has_room { Button::new(name).with_icon(icon) } else { Button::icon(icon, name) };
        match &self.state {
            State::Nothing | State::Looking(_) => {}
            State::Found(new, _) => {
                let button = button(format!("Update to {}", new[0].version), Icon::Import);
                if button.tip("See what is new before you install it").show(ui).clicked() {
                    self.open = true;
                }
            }
            State::Getting(new, progress, _) => {
                let bar = ui.allocate_ui(vec2(PROGRESS_W, CONTROL), |ui| {
                    message::progress(ui, progress.fraction().unwrap_or(0.0), &how_far(progress));
                });
                tip::titled(bar.response, &format!("Downloading Kiln {}", new[0].version), "You can go on working");
            }
            State::Ready(version) => {
                let button = button("Restart to update".into(), Icon::Refresh);
                if button.tip(format!("Starts Kiln {version}. Kiln asks about unsaved work first")).show(ui).clicked() {
                    kiln.ask(Request::Restart);
                }
            }
        }
    }
}

/// The name of Kiln's program for this system, in the list of versions.
pub fn program() -> String {
    format!("kiln-{OS}-{ARCH}{EXE_SUFFIX}")
}

/// How far a download is, in few words.
fn how_far(progress: &Progress) -> String {
    if progress.is_unpacking() {
        return "Unpacking".into();
    }
    match progress.time_left().map(|left| left.as_secs()) {
        None => "Downloading".into(),
        Some(left) if left < 60 => "Downloading, under 1 min".into(),
        Some(left) => format!("Downloading, {} min left", left.div_ceil(60)),
    }
}

/// Shows what is new since this Kiln, and asks whether to install it.
fn show_new(ctx: &Context, new: &[Release], failed: Option<&str>, installed: Option<&Installed>) -> Answer {
    let verb = if failed.is_some() { "Try again" } else { "Install update" };
    let mut dialog = Dialog::new(format!("Update to Kiln {}", new[0].version)).main(verb).icon(Icon::Import).cancel("Later");
    if failed.is_some() {
        dialog = dialog.other("Open the downloads page", "To download it by hand");
    }
    dialog.show(ctx, |ui, _| {
        if let Some(why) = failed {
            message::failure(ui, "The last try failed.", why);
        }
        if let Some(Installed { kiln, .. }) = installed {
            let mut words = format!("You have {}.", kiln.version);
            if failed.is_none() {
                words += " Nothing is downloaded until you press Install update.";
            }
            ui.add(Label::new(RichText::new(words).color(TEXT_SECONDARY)).wrap());
        }
        ScrollArea::vertical().max_height(NOTES).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = gap::S;
            for release in new {
                ui.add_space(gap::S);
                let title = format!("{}, {}", release.version, release.date);
                ui.add(Label::new(RichText::new(title).size(text::HEADING).color(TEXT)).wrap());
                notes(ui, &release.notes);
            }
        });
    })
}

/// Draws the notes of a version. They only have headings, points and plain lines.
fn notes(ui: &mut Ui, words: &str) {
    for line in words.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let bold = line.strip_prefix("**").and_then(|line| line.strip_suffix("**"));
        if let Some(title) = bold.or_else(|| line.strip_prefix('#').map(|line| line.trim_start_matches('#').trim())) {
            ui.add(Label::new(RichText::new(title).color(TEXT)).wrap());
        } else {
            let point = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).map(|line| format!("• {line}"));
            ui.add(Label::new(RichText::new(point.unwrap_or_else(|| line.into())).color(TEXT_SECONDARY)).wrap());
        }
    }
}
