use crate::{auto_export::ForgeFile, gfx::rig2d::doc::Doc, gpu::Compositor};

pub fn asset_name(stem: &str) -> String {
    format!("{} on save", stem.trim())
}

pub fn files(c: &mut Compositor, doc: &Doc, stem: &str) -> Vec<ForgeFile> {
    if doc.anims.is_empty() {
        return vec![];
    }
    let Some((project, game)) = crate::auto_export::game_folder() else { return vec![] };
    let res = crate::auto_export::res_dir(&project, &game, "animations");
    let slug = crate::export::slug(stem);
    let made = crate::rigasset::bake(c, doc, &asset_name(stem), 1.0, None)
        .and_then(|a| crate::rigasset::sprite_frames(&a, &slug, &format!("{res}/{slug}")));
    match made {
        Ok((files, _)) => game_files(files, &slug),
        Err(e) => {
            crate::modules::notify(crate::modules::Level::Warn, format!("Could not make the rig's game files: {e}"));
            vec![]
        }
    }
}

fn game_files(files: Vec<(String, Vec<u8>)>, slug: &str) -> Vec<ForgeFile> {
    let own = format!("{}.tres", crate::export::slug(&asset_name(slug)));
    files
        .into_iter()
        .map(|(name, bytes)| {
            let name = match name.rsplit_once('/') {
                Some((dir, f)) if f == own => format!("{dir}/{slug}.tres"),
                _ => name,
            };
            ForgeFile::new("animations", name, bytes)
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/formats/import/rigforge/tests.rs"]
mod tests;
