// Puts Kiln's logo in place of Godot's default pictures in a Godot source checkout, before it is compiled
// (tools/build_engine.sh and tools/build_templates.sh run `kiln-rs --brand-godot <dir>`): the loading splash,
// the fallback window icon, the Windows .ico and the Android launcher icons. Each picture is drawn at the size of
// the one it replaces, so a new Godot version with other sizes still works; a picture Godot no longer has is skipped.
use std::path::{Path, PathBuf};

const LOGO: &str = include_str!("../../../assets/icons/kiln.svg");
// theme::BACKGROUND, written out: this runs without a window.
const BACKGROUND: [u8; 4] = [0x10, 0x09, 0x08, 0xff];

// Godot's default pictures (checked on 4.8). The first two must exist: if they are gone, Godot moved them and this list needs updating.
const MUST: &[&str] = &["main/app_icon.png", "main/splash.png"];
const MAYBE: &[&str] = &["main/splash_editor.png", "icon.png", "logo.png"];
const ICONS: &[&str] = &["platform/windows/godot.ico", "platform/windows/godot_console.ico"];
const ANDROID: &str = "platform/android/java";

/// Replaces the pictures and returns the files it wrote.
pub fn brand(godot: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut done = vec![];
    for rel in MUST {
        let path = godot.join(rel);
        anyhow::ensure!(
            path.is_file(),
            "{} is missing: Godot moved its default pictures, update src/modules/forge/branding.rs",
            path.display()
        );
    }
    let mut pngs: Vec<PathBuf> = MUST.iter().chain(MAYBE).map(|r| godot.join(r)).filter(|p| p.is_file()).collect();
    android_icons(&godot.join(ANDROID), &mut pngs);
    for path in pngs {
        let (w, h) = image::image_dimensions(&path)?;
        let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        picture(w, h, kind(&name))?.save(&path)?;
        done.push(path);
    }
    for rel in ICONS {
        let path = godot.join(rel);
        if path.is_file() {
            ico(&path)?;
            done.push(path);
        }
    }
    Ok(done)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    // The whole picture is the logo (app icons).
    Full,
    // The logo small in the middle of a clear picture (splash, Android adaptive foreground: its outer third is cut off).
    Centred,
    // A plain fill (Android adaptive background).
    Fill,
}

pub(crate) fn kind(file_name: &str) -> Kind {
    if file_name.contains("background") {
        Kind::Fill
    } else if file_name.contains("splash") || file_name.contains("foreground") {
        Kind::Centred
    } else {
        Kind::Full
    }
}

pub(crate) fn picture(w: u32, h: u32, kind: Kind) -> anyhow::Result<image::RgbaImage> {
    let mut out = image::RgbaImage::new(w, h);
    let share = match kind {
        Kind::Fill => {
            out.pixels_mut().for_each(|p| *p = image::Rgba(BACKGROUND));
            return Ok(out);
        }
        Kind::Full => 1.0,
        Kind::Centred => 0.5,
    };
    let side = ((w.min(h) as f32 * share).round() as u32).max(1);
    let (lw, lh, px) =
        crate::util::svg::rasterize(LOGO, side, side).ok_or_else(|| anyhow::anyhow!("assets/icons/kiln.svg does not draw"))?;
    let logo = image::RgbaImage::from_raw(lw as u32, lh as u32, px).ok_or_else(|| anyhow::anyhow!("logo size"))?;
    image::imageops::overlay(&mut out, &logo, ((w - lw as u32) / 2) as i64, ((h - lh as u32) / 2) as i64);
    Ok(out)
}

fn ico(path: &Path) -> anyhow::Result<()> {
    let mut frames = vec![];
    for size in [16, 32, 48, 256] {
        let img = picture(size, size, Kind::Full)?;
        frames.push(image::codecs::ico::IcoFrame::as_png(img.as_raw(), size, size, image::ExtendedColorType::Rgba8)?);
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    image::codecs::ico::IcoEncoder::new(file).encode_images(&frames)?;
    Ok(())
}

// Every icon*.png under a res/mipmap* folder of Godot's Android project.
fn android_icons(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            android_icons(&path, out);
        } else if path.extension().is_some_and(|x| x == "png")
            && path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("icon"))
            && path.parent().and_then(|p| p.file_name()).is_some_and(|n| n.to_string_lossy().starts_with("mipmap"))
        {
            out.push(path);
        }
    }
}

/// Godot's stock robot icon, which new Godot projects start with: Forge shows Kiln's logo instead.
/// Recognised by its two colours (the blue head on the dark square), which no other icon is likely to pair.
pub fn is_stock_godot_icon(svg: &str) -> bool {
    let s = svg.to_ascii_lowercase();
    s.contains("#478cbf") && s.contains("#363d52")
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/forge/branding.rs"]
mod tests;
