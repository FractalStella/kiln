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
impl Home {
    pub(super) fn preview(&mut self, ctx: &egui::Context, file: &Path) -> Option<egui::TextureHandle> {
        let path = thumb_path(self.thumbs.as_ref()?, file);
        let when = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
        if let Some((t, tex)) = self.previews.get(file) {
            if *t == when {
                return tex.clone();
            }
        }
        let tex = std::fs::read(&path).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)).map(|(w, h, px)| {
            crate::ui::texture::upload(
                ctx,
                format!("thumb_{}", path.display()),
                [w as usize, h as usize],
                &px,
                egui::TextureOptions::LINEAR,
            )
        });
        self.previews.insert(file.to_path_buf(), (when, tex.clone()));
        tex
    }
}
