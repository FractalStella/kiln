use crate::{gfx::rig2d::doc::Doc, gpu::Compositor};

pub fn asset_name(stem: &str) -> String {
    format!("{} on save", stem.trim())
}

/// The game's own path for the animations made from the rig file `stem`; `None` without a game project.
pub fn place(stem: &str) -> Option<String> {
    let (project, game) = crate::auto_export::game_folder()?;
    Some(format!("{}/{}", crate::auto_export::res_dir(&project, &game, "animations"), crate::export::slug(stem)))
}

/// Draws every clip into sprite sheets for the game (names and contents). Slow: for a worker, not the interface.
pub fn files(c: &mut Compositor, doc: &Doc, stem: &str, place: &str) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
    let slug = crate::export::slug(stem);
    let asset = crate::rigasset::bake(c, doc, &asset_name(stem), 1.0, None)?;
    let (files, _) = crate::rigasset::sprite_frames(&asset, &slug, place)?;
    Ok(game_files(files, &slug))
}

fn game_files(files: Vec<(String, Vec<u8>)>, slug: &str) -> Vec<(String, Vec<u8>)> {
    let own = format!("{}.tres", crate::export::slug(&asset_name(slug)));
    files
        .into_iter()
        .map(|(name, bytes)| match name.rsplit_once('/') {
            Some((dir, f)) if f == own => (format!("{dir}/{slug}.tres"), bytes),
            _ => (name, bytes),
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/rigforge/tests.rs"]
mod tests;
