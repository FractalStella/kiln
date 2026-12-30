//! Gives kiln.exe its icon and its name, which Windows shows in folders, in the task bar and in the Task Manager. And makes the
//! list of everything Kiln is made with, for its settings.
use image::ExtendedColorType::Rgba8;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use std::error::Error;
use std::path::Path;

mod credits;
#[path = "../src/logo.rs"]
mod logo;
#[allow(dead_code)]
#[path = "../src/version.rs"]
mod version;

/// The sizes that Windows asks for, in pixels.
const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

fn main() {
    credits::write();
    for file in ["build", "assets", "src/logo.rs", "src/version.rs"] {
        println!("cargo::rerun-if-changed={file}");
    }
    println!("cargo::rerun-if-env-changed=KILN_VERSION");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows")
        && let Err(e) = dress()
    {
        // Kiln works without it, so a computer that cannot do it can still build.
        println!("cargo::warning=kiln.exe has no icon: {e}");
    }
}

/// Writes the icon, and puts it in the program.
fn dress() -> Result<(), Box<dyn Error>> {
    let icon = Path::new(&std::env::var("OUT_DIR")?).join("kiln.ico");
    let frame = |size: u32| -> Result<IcoFrame<'static>, Box<dyn Error>> {
        let picture = logo::logo(size, version::is_beta()).ok_or("the logo cannot be drawn")?;
        Ok(IcoFrame::as_png(&picture, picture.width(), picture.height(), Rgba8)?)
    };
    let frames = SIZES.into_iter().map(frame).collect::<Result<Vec<_>, _>>()?;
    IcoEncoder::new(std::fs::File::create(&icon)?).encode_images(&frames)?;
    let mut program = winresource::WindowsResource::new();
    program.set_icon(icon.to_str().ok_or("the folder has a strange name")?);
    program.set("ProductName", version::name()).set("FileDescription", version::name()).set("ProductVersion", version::VERSION);
    Ok(program.compile()?)
}
