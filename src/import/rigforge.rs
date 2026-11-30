use crate::{auto_export::ForgeFile, doc::Doc, gpu::Compositor};

pub fn asset_name(stem: &str) -> String { format!("{} on save", stem.trim()) }

pub fn files(c: &mut Compositor, doc: &Doc, stem: &str) -> Vec<ForgeFile> {
    if doc.anims.is_empty() { return vec![]; }
    let Some((project, game)) = crate::auto_export::game_folder() else { return vec![] };
    let res = crate::auto_export::res_dir(&project, &game, "animations");
    let slug = crate::export::slug(stem);
    let made = crate::rigasset::bake(c, doc, &asset_name(stem), 1.0, None).and_then(|a| crate::rigasset::sprite_frames(&a, &slug, &format!("{res}/{slug}")));
    match made {
        Ok((files, _)) => game_files(files, &slug),
        Err(e) => { crate::tabs::notify(crate::tabs::Level::Warn, format!("Could not make the rig's game files: {e}")); vec![] }
    }
}

fn game_files(files: Vec<(String, Vec<u8>)>, slug: &str) -> Vec<ForgeFile> {
    let own = format!("{}.tres", crate::export::slug(&asset_name(slug)));
    files.into_iter().map(|(name, bytes)| { let name = match name.rsplit_once('/') { Some((dir, f)) if f == own => format!("{dir}/{slug}.tres"), _ => name }; ForgeFile::new("animations", name, bytes) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sprite_frames_keep_their_folder_and_the_resource_is_named_after_the_file() {
        let own = format!("hero/{}.tres", crate::export::slug(&asset_name("hero")));
        let out = game_files(vec![("hero/walk.png".into(), vec![1]), (own, vec![2])], "hero");
        assert_eq!(out.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["hero/walk.png", "hero/hero.tres"]);
        assert!(out.iter().all(|f| f.kind == "animations"));
    }
}
