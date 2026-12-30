//! The wallpapers: those in Kiln, and those of the user in `library/wallpapers/`.
use egui::{ColorImage, Context, TextureHandle, TextureOptions, ViewportId};
use image::imageops::FilterType::{Lanczos3, Triangle};
use image::{DynamicImage, ImageFormat, RgbaImage};
use kiln_base::files::{has_ext, save_with};
use kiln_base::text::{file_name, free_name};
use kiln_pictures::open;
use kiln_system::background::{self, Job};
use std::collections::HashMap;
use std::fs;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The width of the pictures in Kiln. Larger ones of the user are made this wide: more is never seen behind panels.
const WIDTH: u32 = 2560;
/// The width of the small ones, to choose from.
const SMALL: u32 = 352;
/// How long a large picture that does not show stays in the memory of the graphics card, in seconds.
const KEPT: f64 = 10.0;
/// The start of the ids of the user's own. The rest is the name of the file.
const OWN: &str = "own:";

/// A picture in Kiln: a file, or a fade from its first colour at the top to the second.
enum Source {
    File(&'static [u8]),
    Fade([u8; 3], [u8; 3]),
}

/// A picture that comes with Kiln.
struct BuiltIn {
    id: &'static str,
    name: &'static str,
    source: Source,
    is_adult: bool,
}

/// Lists pictures of `pictures/` by the names of their files.
macro_rules! file {
    ($id:literal, $name:literal, $is_adult:literal) => {
        BuiltIn { id: $id, name: $name, source: Source::File(include_bytes!(concat!("../pictures/", $id, ".jpg"))), is_adult: $is_adult }
    };
}

/// All of them, in the order they are offered. Adult ones are offered only when the user asks for them.
static BUILT_IN: [BuiltIn; 12] = [
    file!("forge_smith", "Ember by Fractal", false),
    file!("ember_pauline", "Ember by MissPauline", false),
    file!("ember_sweaterweather", "Ember by SweaterWeather", false),
    file!("ember_itov", "Ember by Itov", false),
    file!("ember_nehneh_arms", "Ember by NehNeh", false),
    file!("ember_nehneh_lounge", "Ember by NehNeh 2", false),
    file!("ember_nehneh_chibi", "Ember by NehNeh 3", false),
    file!("ember_nehneh_goggles", "Ember by NehNeh 4", false),
    file!("ember_nehneh_nsfw", "Ember by NehNeh 5", true),
    file!("ember_sweaterweather_nsfw", "Ember by SweaterWeather 2", true),
    BuiltIn { id: "ember_glow", name: "Ember glow", source: Source::Fade([150, 52, 22], [14, 6, 5]), is_adult: false },
    BuiltIn { id: "deep_slate", name: "Deep slate", source: Source::Fade([58, 74, 96], [8, 10, 14]), is_adult: false },
];

/// A wallpaper to choose.
#[derive(Clone, Debug, PartialEq)]
pub struct Wallpaper {
    pub id: String,
    pub name: String,
    pub is_own: bool,
}

/// Whether it is an adult picture of Kiln.
pub fn is_adult(id: &str) -> bool {
    BUILT_IN.iter().any(|one| one.id == id && one.is_adult)
}

/// Every wallpaper: Kiln's, then the user's by name.
pub fn all(folder: &Path) -> Vec<Wallpaper> {
    let built_in = BUILT_IN.iter().map(|one| Wallpaper { id: one.id.into(), name: one.name.into(), is_own: false });
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
    let mut own: Vec<_> = files
        .filter(|file| has_ext(file, &["png"]))
        .filter_map(|file| {
            let name = file.file_stem()?.to_str()?.to_owned();
            Some(Wallpaper { id: format!("{OWN}{name}"), name, is_own: true })
        })
        .collect();
    own.sort_by(|a, b| a.name.cmp(&b.name));
    built_in.chain(own).collect()
}

/// The file of one of the user's own. None for others, and for an id that leads out of the folder.
pub fn file_of(folder: &Path, id: &str) -> Option<PathBuf> {
    let name = id.strip_prefix(OWN)?;
    (file_name(name, "") == name && !name.is_empty()).then(|| folder.join(format!("{name}.png")))
}

/// Copies a picture into the folder, so that it stays when the user moves theirs. Gives its id.
pub fn add(folder: &Path, picture: &Path) -> Result<String> {
    let new = no_wider(open::open(picture).map_err(Error::other)?, WIDTH);
    let title = file_name(&picture.file_stem().unwrap_or_default().to_string_lossy(), "Picture");
    let name = |n: usize| if n == 1 { title.clone() } else { format!("{title} {n}") };
    let name = free_name(1, name, |name| folder.join(format!("{name}.png")).exists());
    save_with(folder.join(format!("{name}.png")), |out| new.write_to(out, ImageFormat::Png).map_err(Error::other))?;
    Ok(format!("{OWN}{name}"))
}

/// Opens a wallpaper, as large as it is shown or small to choose it.
pub fn load(folder: &Path, id: &str, is_small: bool) -> Option<RgbaImage> {
    let picture = match BUILT_IN.iter().find(|one| one.id == id).map(|one| &one.source) {
        Some(Source::Fade(top, bottom)) => return Some(fade(*top, *bottom)),
        Some(Source::File(bytes)) => open::load(bytes).ok()?,
        None => open::open(file_of(folder, id)?).ok()?,
    };
    let picture = if is_small && picture.width() > SMALL { picture.resize(SMALL, u32::MAX, Triangle) } else { no_wider(picture, WIDTH) };
    Some(picture.into_rgba8())
}

/// A picture that fades from top to bottom. It is stretched, so it need not be large.
fn fade(top: [u8; 3], bottom: [u8; 3]) -> RgbaImage {
    const HIGH: u32 = 256;
    RgbaImage::from_fn(8, HIGH, |_, y| {
        let t = y as f32 / (HIGH - 1) as f32;
        let [r, g, b] = std::array::from_fn(|i| (f32::from(top[i]) * (1.0 - t) + f32::from(bottom[i]) * t) as u8);
        image::Rgba([r, g, b, 255])
    })
}

fn no_wider(picture: DynamicImage, width: u32) -> DynamicImage {
    if picture.width() > width { picture.resize(width, u32::MAX, Lanczos3) } else { picture }
}

/// A picture on its way to the screen.
enum Stage {
    Opening(Option<Job<Option<ColorImage>>>),
    /// None when it could not be opened.
    Ready(Option<TextureHandle>),
}

/// A frame counts for no more than this: egui draws nothing while nothing happens, and what is on the screen stays needed.
const FRAME: f64 = 0.1;
/// How many small pictures are opened at once.
const AT_ONCE: usize = 4;

/// The pictures that were opened, by id and whether they are the small ones, each with when it was needed last.
#[derive(Default)]
pub(crate) struct Opened {
    stages: HashMap<(String, bool), (Stage, f64)>,
    /// The large one that each window showed last. It stands in for one that is still being opened, so that nothing blinks.
    last: HashMap<ViewportId, (TextureHandle, f64)>,
    /// The seconds in which Kiln drew, and the time of the last frame.
    clock: f64,
    seen: f64,
}

impl Opened {
    /// The picture, once it is open. Ask in every frame in which it is needed.
    pub fn get(&mut self, ctx: &Context, folder: &Arc<Path>, id: &str, is_small: bool) -> Option<TextureHandle> {
        let now = self.clock;
        let is_busy =
            || self.stages.iter().filter(|((_, small), (stage, _))| *small && matches!(stage, Stage::Opening(_))).count() >= AT_ONCE;
        if is_small && !self.stages.contains_key(&(id.to_owned(), true)) && is_busy() {
            // Its turn comes in the frame after one of the others is open.
            return None;
        }
        let (stage, used) = self.stages.entry((id.into(), is_small)).or_insert_with(|| {
            let (wake, folder, id) = (ctx.clone(), folder.clone(), id.to_owned());
            let most = ctx.input(|i| i.max_texture_side).min(u32::MAX as usize) as u32;
            let work = move || {
                let mut picture = load(&folder, &id, is_small)?;
                if picture.width().max(picture.height()) > most {
                    picture = DynamicImage::from(picture).thumbnail(most, most).into_rgba8();
                }
                Some(ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], &picture))
            };
            (Stage::Opening(Some(background::start(move || wake.request_repaint(), work))), now)
        });
        *used = now;
        if let Stage::Opening(job) = stage
            && let Some(done) = background::take(job)
        {
            let upload = |picture| ctx.load_texture(format!("wallpaper {id}"), picture, TextureOptions::LINEAR);
            *stage = Stage::Ready(done.flatten().map(upload));
        }
        let ready = match stage {
            Stage::Opening(_) => return self.last.get(&ctx.viewport_id()).filter(|_| !is_small).map(|(picture, _)| picture.clone()),
            Stage::Ready(picture) => picture.clone(),
        };
        if !is_small && let Some(picture) = &ready {
            self.last.insert(ctx.viewport_id(), (picture.clone(), now));
        }
        ready
    }

    /// Whether a picture could not be opened.
    pub fn is_broken(&self, id: &str) -> bool {
        matches!(self.stages.get(&(id.to_owned(), true)), Some((Stage::Ready(None), _)))
    }

    /// Lets go of large pictures that were not needed for a while.
    pub fn tidy(&mut self, ctx: &Context) {
        let time = ctx.input(|i| i.time);
        self.clock += (time - self.seen).clamp(0.0, FRAME);
        self.seen = time;
        self.stages.retain(|(_, is_small), (_, used)| *is_small || self.clock - *used < KEPT);
        self.last.retain(|_, (_, used)| self.clock - *used < KEPT);
    }

    /// Lets go of the user's own, except those to `keep`. They are opened again when they are needed.
    pub fn forget_own(&mut self, keep: impl Fn(&str) -> bool) {
        self.stages.retain(|(id, _), _| !id.starts_with(OWN) || keep(id));
    }
}
