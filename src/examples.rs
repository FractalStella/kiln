use std::{path::{Path, PathBuf}, sync::Mutex, time::Instant};

pub const ALL: [(&str, &str, &[u8]); 30] = [
    ("animate", "kanim", include_bytes!("../assets/examples/animate.kanim")),
    ("assets", "kassets", include_bytes!("../assets/examples/assets.kassets")),
    ("audio", "kaudio", include_bytes!("../assets/examples/audio.kaudio")),
    ("board", "kboard", include_bytes!("../assets/examples/board.kboard")),
    ("brushes", "kbrushes", include_bytes!("../assets/examples/brushes.kbrushes")),
    ("cut", "kcut", include_bytes!("../assets/examples/cut.kcut")),
    ("database", "kdata", include_bytes!("../assets/examples/database.kdata")),
    ("fonts", "kfont", include_bytes!("../assets/examples/fonts.kfont")),
    ("level", "klevel", include_bytes!("../assets/examples/level.klevel")),
    ("mind", "kmind", include_bytes!("../assets/examples/mind.kmind")),
    ("model", "kmodel", include_bytes!("../assets/examples/model.kmodel")),
    ("notes", "knotes", include_bytes!("../assets/examples/notes.knotes")),
    ("paint", "kpaint", include_bytes!("../assets/examples/paint.kpaint")),
    ("particles", "kfx", include_bytes!("../assets/examples/particles.kfx")),
    ("photo", "kphoto", include_bytes!("../assets/examples/photo.kphoto")),
    ("pixel", "kpixel", include_bytes!("../assets/examples/pixel.kpixel")),
    ("playtest", "kplay", include_bytes!("../assets/examples/playtest.kplay")),
    ("pose", "kpose", include_bytes!("../assets/examples/pose.kpose")),
    ("present", "kslides", include_bytes!("../assets/examples/present.kslides")),
    ("ref", "kref", include_bytes!("../assets/examples/ref.kref")),
    ("rig", "krig", include_bytes!("../assets/examples/rig.krig")),
    ("rooms", "kroom", include_bytes!("../assets/examples/rooms.kroom")),
    ("scenes", "kscenes", include_bytes!("../assets/examples/scenes.kscenes")),
    ("scribe", "kscribe", include_bytes!("../assets/examples/scribe.kscribe")),
    ("sfx", "ksfx", include_bytes!("../assets/examples/sfx.ksfx")),
    ("story", "kstory", include_bytes!("../assets/examples/story.kstory")),
    ("texture", "ktex", include_bytes!("../assets/examples/texture.ktex")),
    ("tiles", "ktiles", include_bytes!("../assets/examples/tiles.ktiles")),
    ("ui", "kui", include_bytes!("../assets/examples/ui.kui")),
    ("vector", "kvector", include_bytes!("../assets/examples/vector.kvector")),
];

fn entry(module: &str) -> Option<&'static (&'static str, &'static str, &'static [u8])> { let base = crate::suite::base_id(module); ALL.iter().find(|e| e.0 == base) }

pub fn total_bytes() -> u64 { ALL.iter().map(|e| e.2.len() as u64).sum() }

pub fn dir(data: &Path) -> PathBuf { crate::workspace::Workspace::load(data).root().join("Examples") }

pub fn file_in(dir: &Path, module: &str) -> Option<PathBuf> {
    let e = entry(module)?; let title = crate::suite::module(e.0)?.title;
    Some(dir.join(format!("{title} example.{}", e.1)))
}

pub fn present(dir: &Path) -> Vec<&'static str> { ALL.iter().filter(|e| file_in(dir, e.0).is_some_and(|p| p.is_file())).map(|e| e.0).collect() }

static SEEN: Mutex<Option<(PathBuf, Instant, Vec<&'static str>)>> = Mutex::new(None);
pub fn forget() { if let Ok(mut s) = SEEN.lock() { *s = None; } }
pub fn present_cached(dir: &Path) -> Vec<&'static str> {
    if let Ok(mut s) = SEEN.lock() {
        if let Some((d, at, list)) = s.as_ref() && d == dir && at.elapsed().as_secs() < 2 { return list.clone(); }
        let list = present(dir); *s = Some((dir.to_path_buf(), Instant::now(), list.clone())); return list;
    }
    present(dir)
}

pub fn write_all(dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not make {}: {e}", dir.display()))?;
    let mut made = 0;
    for e in ALL.iter() {
        let Some(path) = file_in(dir, e.0) else { continue };
        if path.exists() { continue; }
        crate::project::write_bytes_atomic(&path, e.2).map_err(|err| format!("Could not write {}: {err}", path.display()))?; made += 1;
    }
    forget(); Ok(made)
}

#[derive(Default, Debug, PartialEq)]
pub struct Erased { pub files: usize, pub bytes: u64, pub kept: Vec<String> }

pub fn erase_all(dir: &Path) -> Erased {
    let mut out = Erased::default();
    for e in ALL.iter() {
        let Some(path) = file_in(dir, e.0) else { continue };
        let Ok(found) = std::fs::read(&path) else { continue };
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        if found == e.2 && std::fs::remove_file(&path).is_ok() {
            out.files += 1; out.bytes += found.len() as u64;
            let _ = std::fs::remove_file(path.with_extension(format!("{}.bak", e.1)));
        } else { out.kept.push(name); }
    }
    let _ = std::fs::remove_dir(dir); forget(); out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_module_with_its_own_files_has_an_example_that_reads() {
        for m in crate::suite::MODULES.iter().filter(|m| !m.ext.is_empty()) {
            let e = entry(m.id).unwrap_or_else(|| panic!("{} has no example", m.id)); assert_eq!(e.1, m.ext, "{}", m.id);
            let path = std::env::temp_dir().join(format!("kiln-example-{}-{}.{}", std::process::id(), m.id, m.ext)); std::fs::write(&path, e.2).unwrap();
            let parts = crate::project::read_zip(&path).unwrap_or_else(|err| panic!("{}: {err}", m.id)); let _ = std::fs::remove_file(&path);
            assert!(parts.keys().any(|k| k.contains('/') && !k.starts_with("shared/")), "{} example is empty", m.id);
        }
        assert!(total_bytes() < 4_000_000, "examples grew to {} bytes", total_bytes());
    }
    #[test] fn erasing_removes_untouched_examples_and_keeps_changed_ones() {
        let d = std::env::temp_dir().join(format!("kiln-examples-{}", std::process::id())).join("Examples"); let _ = std::fs::remove_dir_all(&d);
        assert_eq!(write_all(&d).unwrap(), ALL.len()); assert_eq!(present(&d).len(), ALL.len()); assert_eq!(write_all(&d).unwrap(), 0);
        let mine = file_in(&d, "paint").unwrap(); std::fs::write(&mine, b"my own work").unwrap();
        std::fs::write(d.join("holiday.kpaint"), b"another file of mine").unwrap();
        let gone = erase_all(&d);
        assert_eq!(gone.files, ALL.len() - 1); assert_eq!(gone.kept, vec!["Paint example.kpaint".to_string()]); assert!(gone.bytes > 0);
        assert_eq!(std::fs::read(&mine).unwrap(), b"my own work"); assert!(d.join("holiday.kpaint").exists());
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}
