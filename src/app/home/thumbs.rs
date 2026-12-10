// Recent-file previews: screenshots of the module, saved under the data dir's thumbs/.
use super::*;

pub fn thumb_path(dir: &Path, file: &Path) -> PathBuf {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in file.display().to_string().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    dir.join(format!("{h:016x}.png"))
}
pub(super) fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string())
}
type Decoded = Option<(u32, u32, Vec<u8>)>;

// Thumbnails read and decoded on worker threads; the texture is made on the next frame after.
#[derive(Default)]
pub(super) struct Previews {
    ready: std::collections::HashMap<PathBuf, (SystemTime, Option<egui::TextureHandle>)>,
    loading: std::collections::HashMap<PathBuf, (SystemTime, std::sync::mpsc::Receiver<Decoded>)>,
}

impl Home {
    pub(super) fn preview(&mut self, ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
        let path = thumb_path(self.thumbs.as_ref()?, file);
        let when = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
        let cache = &mut self.previews;
        // Collect every finished load, not only this file's: a card that left the page (search,
        // project switch) would otherwise keep its load, and the 100 ms repaint, forever.
        let mut done = Vec::new();
        cache.loading.retain(|f, (t, rx)| match rx.try_recv() {
            Ok(decoded) => {
                done.push((f.clone(), *t, decoded));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
        });
        for (f, t, decoded) in done {
            let tex = decoded.map(|(w, h, px)| {
                crate::ui::texture::upload(
                    ctx,
                    format!("thumb_{}", f.display()),
                    [w as usize, h as usize],
                    &px,
                    egui::TextureOptions::LINEAR,
                )
            });
            cache.ready.insert(f, (t, tex));
        }
        let shown = cache.ready.get(file).and_then(|(_, tex)| tex.clone());
        let current = cache.ready.get(file).is_some_and(|(t, _)| *t == when);
        if !current && !cache.loading.get(file).is_some_and(|(t, _)| *t == when) {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(std::fs::read(&path).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)));
            });
            cache.loading.insert(file.to_path_buf(), (when, rx));
        }
        if !cache.loading.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        // An older thumbnail stays up while the new one loads.
        shown
    }
}
