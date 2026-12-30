//! The backdrop that all windows of Kiln share.
use crate::chance::{self, Drawn};
use crate::choices::{Choices, Pick};
use crate::pictures::{self, Opened, Wallpaper};
use crate::sparks::Sparks;
use egui::{Context, Id, LayerId, Rect, TextureHandle, Ui, Vec2, pos2};
use kiln_base::files::delete_whole;
use kiln_look::colours::{BACKGROUND, NO_TINT};
use kiln_settings::folders::Folders;
use kiln_settings::kept::{Kept, Loaded};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The place that is no module.
pub const HOME: &str = "home";
/// The file in `settings/`, and the folder in `library/`.
const FILE: &str = "backdrop.json";
const FOLDER: &str = "wallpapers";
/// How much of a picture shows at full strength. More, and words on it are hard to read.
const MOST: f32 = 0.4;
/// Smaller than this there is nothing to see.
const LEAST: f32 = 40.0;

pub struct Backdrop {
    folder: Arc<Path>,
    /// The ids of the modules that have no wallpaper until the user chooses one there: colours are judged in them.
    plain: Vec<&'static str>,
    /// None when the file could not even be opened: nothing can be saved then.
    kept: Option<Kept<Choices>>,
    /// What shows while the user drags a slider.
    tried: Mutex<Option<Choices>>,
    /// Read when they are asked for, until something changes.
    all: Mutex<Option<Arc<Vec<Wallpaper>>>>,
    opened: Mutex<Opened>,
    drawn: Mutex<Drawn>,
    sparks: Mutex<Sparks>,
}

impl Backdrop {
    /// Reads the choices, and lets every window find them. `plain` are the ids of the modules in which the user judges colours: they
    /// have no wallpaper until the user chooses one there. The second value is what went wrong, in words and as the system said it.
    pub fn share(ctx: &Context, folders: &Folders, plain: Vec<&'static str>) -> (Arc<Backdrop>, Option<(String, String)>) {
        let (kept, trouble) = match Kept::open(folders.settings.join(FILE)) {
            Ok(Loaded { value, damaged }) => {
                let words = "Your choices for the wallpaper could not be read, so Kiln starts without them. The old file is kept";
                (Some(value), damaged.map(|old| (words.into(), old.display().to_string())))
            }
            Err(e) => (None, Some(("Your choices for the wallpaper cannot be read".into(), e.to_string()))),
        };
        let shared = Arc::new(Backdrop {
            folder: folders.library.join(FOLDER).into(),
            plain,
            kept,
            tried: Mutex::default(),
            all: Mutex::default(),
            opened: Mutex::default(),
            drawn: Mutex::default(),
            sparks: Mutex::default(),
        });
        ctx.data_mut(|d| d.insert_temp(Id::NULL, shared.clone()));
        (shared, trouble)
    }

    /// The one that was shared.
    pub fn of(ctx: &Context) -> Arc<Backdrop> {
        ctx.data(|d| d.get_temp(Id::NULL)).expect("the program shares the backdrop when it starts")
    }

    /// The choices in use.
    pub fn choices(&self) -> Choices {
        let tried = lock(&self.tried).clone();
        tried.or_else(|| Some((*self.kept.as_ref()?.get()).clone())).unwrap_or_default()
    }

    /// Changes the choices and saves them. Nothing changes when they cannot be saved.
    pub fn change(&self, change: impl FnOnce(&mut Choices)) -> Result<()> {
        *lock(&self.tried) = None;
        let kept = self.kept.as_ref().ok_or_else(|| Error::other(format!("{FILE} could not be read when Kiln started")))?;
        kept.change(change)
    }

    /// Shows a change without saving it, until the next [`Backdrop::change`]: for a slider that is dragged.
    pub fn try_out(&self, change: impl FnOnce(&mut Choices)) {
        let mut now = self.choices();
        change(&mut now);
        *lock(&self.tried) = Some(now);
    }

    /// Reads the choices and the user's pictures again, after something else changed them. Gives where a damaged file is now.
    pub fn look_again(&self) -> Result<Option<PathBuf>> {
        *lock(&self.tried) = None;
        self.pictures_changed();
        self.kept.as_ref().map_or(Ok(None), Kept::look_again)
    }

    fn pictures_changed(&self) {
        *lock(&self.all) = None;
        lock(&self.opened).forget_own();
    }

    /// The wallpapers to choose from.
    pub fn offered(&self) -> Vec<Wallpaper> {
        let all = lock(&self.all).get_or_insert_with(|| Arc::new(pictures::all(&self.folder))).clone();
        let choices = self.choices();
        all.iter().filter(|one| choices.allows(&one.id)).cloned().collect()
    }

    /// The small picture of a wallpaper. None while it is being opened.
    pub fn small(&self, ctx: &Context, id: &str) -> Option<TextureHandle> {
        lock(&self.opened).get(ctx, &self.folder, id, true)
    }

    /// Copies pictures of the user into Kiln and chooses them. It takes a moment, so call it on a thread. The error names those that
    /// could not be read; the others are there.
    pub fn add(&self, files: &[PathBuf]) -> Result<()> {
        let mut failed = vec![];
        for file in files {
            let added = pictures::add(&self.folder, file)
                .and_then(|id| self.change(|choices| if choices.random { choices.pool.push(id) } else { choices.picture = Some(id) }));
            if let Err(e) = added {
                failed.push(format!("{}: {e}", file.display()));
            }
        }
        self.pictures_changed();
        if failed.is_empty() { Ok(()) } else { Err(Error::other(failed.join("\n"))) }
    }

    /// Deletes one of the user's pictures.
    pub fn remove(&self, id: &str) -> Result<()> {
        delete_whole(&pictures::file_of(&self.folder, id).ok_or_else(|| Error::other("It is not one of your pictures"))?)?;
        self.pictures_changed();
        self.change(|choices| choices.forget(id))
    }

    /// The ids that chance picks from: those of the user's choice that are there.
    pub fn pool(&self) -> Vec<String> {
        let pool = self.choices().pool;
        self.offered().into_iter().map(|one| one.id).filter(|id| pool.contains(id)).collect()
    }

    /// What is chosen for a place.
    pub fn pick(&self, place: &str) -> Pick {
        self.choices().at(place, self.plain.contains(&place))
    }

    /// The id of the wallpaper of a place.
    pub fn at(&self, place: &str) -> Option<String> {
        let choices = self.choices();
        if !choices.on {
            return None;
        }
        match choices.at(place, self.plain.contains(&place)) {
            Pick::Nothing => None,
            Pick::Picture(id) => Some(id),
            Pick::Same if choices.random => lock(&self.drawn).at(place, &self.pool(), chance::roll()),
            Pick::Same => choices.everywhere().map(Into::into),
        }
    }

    /// A place closed: chance picks a new one for it next time.
    pub fn closed(&self, place: &str) {
        lock(&self.drawn).forget(place);
    }

    /// Chance picks a new one for every place; `place` gets another one than it has.
    pub fn draw_again(&self, place: &str) {
        lock(&self.drawn).again(place);
    }

    /// Draws the wallpaper of a place behind everything in the window of `ctx`. Call it before anything else is drawn. False when
    /// there is none: then panels need not let anything through.
    pub fn behind(&self, ctx: &Context, place: &str) -> bool {
        let strength = self.choices().strength.clamp(0.0, 1.0);
        let window = ctx.content_rect();
        lock(&self.opened).tidy(ctx);
        if strength == 0.0 || window.width() < LEAST || window.height() < LEAST {
            return false;
        }
        let Some(id) = self.at(place) else { return false };
        let Some(picture) = lock(&self.opened).get(ctx, &self.folder, &id, false) else { return false };
        let painter = ctx.layer_painter(LayerId::background());
        painter.rect_filled(window, 0.0, BACKGROUND);
        painter.image(picture.id(), window, middle_of(picture.resolution_vec2(), window.size()), NO_TINT.gamma_multiply(strength * MOST));
        true
    }

    /// Draws the pattern and the sparks on the whole page of Home, before what is on it.
    pub fn home(&self, ui: &Ui) {
        let (choices, page) = (self.choices(), ui.max_rect());
        if page.width() < LEAST || page.height() < LEAST {
            return;
        }
        if choices.has_pattern {
            choices.pattern.show(ui, page, choices.pattern_strength);
        }
        if choices.sparks {
            lock(&self.sparks).show(ui, page);
        }
    }
}

/// The part of a picture that fills `room` without changing its shape: as much as fits, from its middle. From 0 to 1.
pub fn middle_of(picture: Vec2, room: Vec2) -> Rect {
    let scale = (room.x / picture.x).max(room.y / picture.y);
    Rect::from_center_size(pos2(0.5, 0.5), room / (picture * scale))
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}
