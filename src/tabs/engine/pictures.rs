use super::*;
use eframe::egui::RichText;
use image::{DynamicImage, GenericImageView, ImageFormat};
use serde_json::{json, Value};

fn is_picture(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.as_str())) }

fn pictures_in(root: &Path, dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![]; super::hub::walk_files_pub(root, dir, &mut out, &["png", "jpg", "jpeg", "webp"]); out.retain(|p| is_picture(p)); out.sort(); out
}

fn has_alpha(img: &DynamicImage) -> bool { img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 255) }

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Report { pub files: usize, pub before: u64, pub after: u64, pub failed: Vec<String> }

#[derive(Clone, Copy, Debug)]
pub(super) struct Opts { pub max_edge: u32, pub jpeg_quality: u8, pub opaque_to_jpeg: bool }
impl Default for Opts { fn default() -> Self { Opts { max_edge: 2048, jpeg_quality: 88, opaque_to_jpeg: false } } }

fn save_jpeg(img: &DynamicImage, path: &Path, quality: u8) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), quality);
    enc.encode_image(&img.to_rgb8()).map_err(|e| e.to_string())
}

pub(super) fn optimise(project: &Path, folder: &Path, out_dir: &Path, opts: Opts) -> Report {
    let mut report = Report::default();
    for file in pictures_in(project, folder) {
        let rel = file.strip_prefix(folder).unwrap_or(&file).to_path_buf();
        let Ok(bytes) = std::fs::metadata(&file).map(|m| m.len()) else { continue };
        let result = (|| -> Result<u64, String> {
            let mut img = crate::imgfmt::open(&file).map_err(|e| e.to_string())?;
            let (w, h) = img.dimensions();
            if opts.max_edge > 0 && w.max(h) > opts.max_edge { img = img.resize(opts.max_edge, opts.max_edge, image::imageops::FilterType::Lanczos3); }
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("png").to_lowercase();
            let mut target = out_dir.join(&rel);
            let jpeg = ext == "jpg" || ext == "jpeg" || (opts.opaque_to_jpeg && ext == "png" && !has_alpha(&img));
            if jpeg && ext == "png" { target.set_extension("jpg"); }
            if let Some(parent) = target.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            if jpeg { save_jpeg(&img, &target, opts.jpeg_quality)?; }
            else if ext == "webp" { img.save_with_format(&target, ImageFormat::WebP).map_err(|e| e.to_string())?; }
            else { img.save_with_format(&target, ImageFormat::Png).map_err(|e| e.to_string())?; }
            std::fs::metadata(&target).map(|m| m.len()).map_err(|e| e.to_string())
        })();
        match result { Ok(after) => { report.files += 1; report.before += bytes; report.after += after; } Err(e) => report.failed.push(format!("{}: {e}", rel.display())) }
    }
    report
}

fn res_path(project: &Path, p: &Path) -> String { format!("res://{}", p.strip_prefix(project).unwrap_or(p).to_string_lossy().replace('\\', "/")) }
fn from_res(project: &Path, r: &str) -> PathBuf { project.join(r.trim_start_matches("res://")) }

pub(super) fn thumbnails(project: &Path, width: u32, height: u32, force: bool) -> (usize, Vec<String>) {
    let file = project.join("kiln").join("moments.json");
    let Some(mut moments) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()) else { return (0, vec!["kiln/moments.json is missing".into()]) };
    let out_dir = project.join("kiln").join("thumbs"); let mut made = 0; let mut notes = vec![];
    for m in moments.iter_mut() {
        let id = m["id"].as_str().unwrap_or("").to_string();
        if id.is_empty() || (!force && m["thumb"].as_str().is_some_and(|t| !t.is_empty())) { continue; }
        let source = m["pages"].as_array().and_then(|a| a.first()).and_then(|v| v.as_str()).or_else(|| m["path"].as_str()).unwrap_or("").to_string();
        if source.is_empty() || !is_picture(Path::new(&source)) { continue; }
        let path = from_res(project, &source);
        match crate::imgfmt::open(&path) {
            Ok(img) => {
                let thumb = img.resize_to_fill(width, height, image::imageops::FilterType::Lanczos3);
                let _ = std::fs::create_dir_all(&out_dir);
                let target = out_dir.join(format!("{id}.png"));
                match thumb.save_with_format(&target, ImageFormat::Png) { Ok(_) => { m["thumb"] = json!(res_path(project, &target)); made += 1; } Err(e) => notes.push(format!("{id}: {e}")) }
            }
            Err(e) => notes.push(format!("{id}: {source}: {e}")),
        }
    }
    if made > 0 { let _ = std::fs::write(&file, serde_json::to_string_pretty(&moments).unwrap_or_default() + "\n"); }
    (made, notes)
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placed { pub name: String, pub page: usize, pub x: u32, pub y: u32, pub w: u32, pub h: u32 }

pub(super) fn shelf_pack(sizes: &[(String, u32, u32)], page: u32, pad: u32) -> Result<Vec<Placed>, String> {
    let mut order: Vec<usize> = (0..sizes.len()).collect(); order.sort_by(|a, b| sizes[*b].2.cmp(&sizes[*a].2).then(sizes[*a].0.cmp(&sizes[*b].0)));
    let mut out: Vec<Placed> = vec![]; let (mut pg, mut x, mut y, mut shelf) = (0usize, 0u32, 0u32, 0u32);
    for i in order {
        let (name, w, h) = (&sizes[i].0, sizes[i].1, sizes[i].2);
        if w + pad * 2 > page || h + pad * 2 > page { return Err(format!("{name} is {w}x{h}, bigger than a {page} page")); }
        if x + w + pad * 2 > page { x = 0; y += shelf; shelf = 0; }
        if y + h + pad * 2 > page { pg += 1; x = 0; y = 0; shelf = 0; }
        out.push(Placed { name: name.clone(), page: pg, x: x + pad, y: y + pad, w, h }); x += w + pad * 2; shelf = shelf.max(h + pad * 2);
    }
    Ok(out)
}

pub(super) fn pack_atlas(project: &Path, folder: &Path, name: &str, page: u32) -> Result<(usize, usize), String> {
    let files = pictures_in(project, folder); if files.is_empty() { return Err("no pictures in that folder".into()); }
    let mut images: Vec<(String, DynamicImage)> = vec![];
    for f in &files { let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(); images.push((stem, crate::imgfmt::open(f).map_err(|e| format!("{}: {e}", f.display()))?)); }
    let sizes: Vec<(String, u32, u32)> = images.iter().map(|(n, i)| (n.clone(), i.width(), i.height())).collect();
    let placed = shelf_pack(&sizes, page, 2)?; let pages = placed.iter().map(|p| p.page).max().unwrap_or(0) + 1;
    let out_dir = project.join("atlas"); std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let mut sheets: Vec<image::RgbaImage> = (0..pages).map(|_| image::RgbaImage::new(page, page)).collect();
    let mut index = serde_json::Map::new();
    for p in &placed {
        let img = &images.iter().find(|(n, _)| n == &p.name).unwrap().1;
        image::imageops::overlay(&mut sheets[p.page], &img.to_rgba8(), p.x as i64, p.y as i64);
        index.insert(p.name.clone(), json!({"page": p.page, "x": p.x, "y": p.y, "w": p.w, "h": p.h}));
        let sheet = res_path(project, &out_dir.join(format!("{name}_{}.png", p.page)));
        let tres = format!("[gd_resource type=\"AtlasTexture\" load_steps=2 format=3]\n\n[ext_resource type=\"Texture2D\" path=\"{sheet}\" id=\"1\"]\n\n[resource]\natlas = ExtResource(\"1\")\nregion = Rect2({}, {}, {}, {})\n", p.x, p.y, p.w, p.h);
        std::fs::write(out_dir.join(format!("{name}_{}.tres", p.name)), tres).map_err(|e| e.to_string())?;
    }
    for (i, sheet) in sheets.iter().enumerate() { sheet.save_with_format(out_dir.join(format!("{name}_{i}.png")), ImageFormat::Png).map_err(|e| e.to_string())?; }
    std::fs::write(out_dir.join(format!("{name}.json")), serde_json::to_string_pretty(&Value::Object(index)).unwrap_or_default() + "\n").map_err(|e| e.to_string())?;
    Ok((placed.len(), pages))
}

pub(super) fn batch_import_value(project: &Path, folder: &Path, key: &str, value: &str) -> usize {
    let mut n = 0;
    for f in pictures_in(project, folder) {
        let sc = super::assets::sidecar(&f);
        if let Ok(t) = std::fs::read_to_string(&sc) { let new = super::assets::write_value(&t, key, value); if new != t { let _ = std::fs::write(&sc, new); n += 1; } }
    }
    n
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PicState { pub folder: String, pub max_edge: String, pub quality: String, pub to_jpeg: bool, pub atlas: String, pub msg: String, pub key: String, pub value: String }
impl Default for PicState { fn default() -> Self { PicState { folder: "cg".into(), max_edge: "2048".into(), quality: "88".into(), to_jpeg: false, atlas: "sprites".into(), msg: String::new(), key: "compress/mode".into(), value: "2".into() } } }

pub(super) fn ui(ui: &mut egui::Ui, st: &mut PicState, proj: &Path) {
    use crate::forge_ui::{self as f, Tone};
    f::callout(ui, Tone::Teal, "Batch tools for games with hundreds of pictures. Your original pictures are never changed: each tool writes new files or edits import settings.");
    f::slab(ui, "Folder to work on", "Tools 1, 3 and 4 below work on this folder", "layers", |ui| {
        f::field(ui, "Folder", "A folder inside your project, for example cg or art/sprites. No res:// needed.", |ui| { ui.add(egui::TextEdit::singleline(&mut st.folder).desired_width(220.0).hint_text("for example cg")); });
        let exists = proj.join(st.folder.trim()).is_dir();
        f::chip(ui, if exists { "Folder found" } else { "No such folder in this project" }, if exists { Tone::Moss } else { Tone::Rust });
    });
    let folder = proj.join(st.folder.trim());
    f::slab(ui, "1. Make smaller copies", "Shrinks every picture in the folder into a new folder next to it", "export", |ui| {
        f::field(ui, "Biggest side (pixels)", "Pictures larger than this are scaled down so their longest side is this long. Smaller ones are left alone.", |ui| { ui.add(egui::TextEdit::singleline(&mut st.max_edge).desired_width(70.0).hint_text("2048")); });
        f::field(ui, "JPEG quality (1-100)", "Higher looks better and makes bigger files. 85 to 90 is a good balance.", |ui| { ui.add(egui::TextEdit::singleline(&mut st.quality).desired_width(70.0).hint_text("88")); });
        f::toggle(ui, &mut st.to_jpeg, "Turn pictures without transparency into JPEG", "Smaller files. Pictures with see-through parts stay PNG.");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "", "Make smaller copies", "Writes the copies, leaves the originals where they are").clicked() {
                let opts = Opts { max_edge: st.max_edge.trim().parse().unwrap_or(2048), jpeg_quality: st.quality.trim().parse().unwrap_or(88), opaque_to_jpeg: st.to_jpeg };
                let out = proj.join(format!("{}_optimised", st.folder.trim())); let r = optimise(proj, &folder, &out, opts);
                st.msg = format!("{} picture(s) went from {:.1} MB to {:.1} MB. The copies are in {}{}", r.files, r.before as f64 / 1e6, r.after as f64 / 1e6, out.display(), if r.failed.is_empty() { String::new() } else { format!(" ({} failed: {})", r.failed.len(), r.failed[0]) });
            }
            ui.label(RichText::new(format!("Result: {}_optimised", st.folder.trim())).size(11.5).color(theme::BONE3));
        });
    });
    f::slab(ui, "2. Thumbnails for the gallery", "Gives every gallery picture that has no thumbnail a small one", "grid", |ui| {
        ui.add(egui::Label::new(RichText::new("Looks at your gallery moments (Moments tab), makes a 320 by 200 picture for each one without a thumbnail and sets it on the moment. Does not use the folder above.").size(11.5).color(theme::BONE2)).wrap());
        if theme::primary_button(ui, "", "Make thumbnails", "Writes kiln/thumbs/<id>.png and sets it on each moment").clicked() { let (n, notes) = thumbnails(proj, 320, 200, false); st.msg = format!("{n} thumbnail(s) made{}", notes.first().map(|x| format!(" ({x})")).unwrap_or_default()); }
    });
    f::slab(ui, "3. Pack into one atlas", "Joins the folder's small pictures into a few big sheets so the game draws them faster", "box", |ui| {
        f::field(ui, "Atlas name", "The sheets are called <name>_0.png, <name>_1.png and so on, inside the atlas folder.", |ui| { ui.add(egui::TextEdit::singleline(&mut st.atlas).desired_width(160.0).hint_text("sprites")); });
        if theme::primary_button(ui, "", "Pack the folder", "Writes atlas/<name>_0.png and a ready-to-use AtlasTexture for every picture").clicked() { st.msg = match pack_atlas(proj, &folder, st.atlas.trim(), 2048) { Ok((n, p)) => format!("Packed {n} picture(s) into {p} sheet(s) in the atlas folder"), Err(e) => e }; }
    });
    f::slab(ui, "4. Change an import setting on all of them", "For pictures Kiln has already imported. Advanced", "setup", |ui| {
        f::field(ui, "Setting", "The name of the import option. compress/mode is the usual one.", |ui| { ui.add(egui::TextEdit::singleline(&mut st.key).desired_width(200.0).hint_text("compress/mode")); });
        f::field(ui, "New value", "For compress/mode: 0 is lossless, 1 is lossy, 2 is VRAM compressed (fast on the graphics card).", |ui| { ui.add(egui::TextEdit::singleline(&mut st.value).desired_width(70.0).hint_text("2")); });
        ui.add(egui::Label::new(RichText::new("compress/mode: 0 lossless, 1 lossy, 2 VRAM compressed.").size(11.0).color(theme::BONE3)).wrap());
        if theme::primary_button(ui, "", "Apply to the folder", "Edits the .import file of each picture in the folder").clicked() { let n = batch_import_value(proj, &folder, st.key.trim(), st.value.trim()); st.msg = format!("Changed {n} import file(s). The engine imports them again."); }
    });
    if !st.msg.is_empty() { f::callout(ui, Tone::Moss, &st.msg.clone()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("kiln-pics-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(d.join("kiln")).unwrap(); d }
    fn make(path: &Path, w: u32, h: u32, alpha: bool) { std::fs::create_dir_all(path.parent().unwrap()).unwrap(); let mut img = image::RgbaImage::new(w, h); for (x, y, p) in img.enumerate_pixels_mut() { *p = image::Rgba([(x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, 90, if alpha && x < w / 2 { 0 } else { 255 }]); } img.save(path).unwrap(); }
    #[test] fn optimise_shrinks_into_a_copy_and_leaves_originals() {
        let d = project("opt"); make(&d.join("cg/a.png"), 400, 200, false); make(&d.join("cg/sub/b.png"), 100, 100, true);
        let r = optimise(&d, &d.join("cg"), &d.join("cg_optimised"), Opts { max_edge: 200, jpeg_quality: 80, opaque_to_jpeg: true });
        assert_eq!(r.files, 2); assert!(r.failed.is_empty());
        assert_eq!(image::image_dimensions(d.join("cg/a.png")).unwrap(), (400, 200));
        assert!(d.join("cg_optimised/a.jpg").exists() && !d.join("cg_optimised/a.png").exists());
        assert_eq!(image::image_dimensions(d.join("cg_optimised/a.jpg")).unwrap(), (200, 100));
        assert!(d.join("cg_optimised/sub/b.png").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn thumbnails_fill_the_box_and_set_the_moment() {
        let d = project("thumb"); make(&d.join("cg/one.png"), 800, 300, false); make(&d.join("cg/two.png"), 50, 50, false);
        std::fs::write(d.join("kiln/moments.json"), r#"[{"id":"one","kind":"image","path":"res://cg/one.png"},{"id":"set","kind":"image","pages":["res://cg/two.png","res://cg/one.png"]},{"id":"has","kind":"image","path":"res://cg/one.png","thumb":"res://x.png"},{"id":"ev","kind":"events","path":"res://events/a.json"}]"#).unwrap();
        let (n, notes) = thumbnails(&d, 160, 100, false); assert_eq!(n, 2, "{notes:?}");
        assert_eq!(image::image_dimensions(d.join("kiln/thumbs/one.png")).unwrap(), (160, 100));
        let m: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(d.join("kiln/moments.json")).unwrap()).unwrap();
        assert_eq!(m[0]["thumb"], "res://kiln/thumbs/one.png"); assert_eq!(m[1]["thumb"], "res://kiln/thumbs/set.png"); assert_eq!(m[2]["thumb"], "res://x.png"); assert!(m[3]["thumb"].is_null());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn shelf_packing_never_overlaps_or_leaves_the_page() {
        let sizes: Vec<(String, u32, u32)> = (0..30).map(|i| (format!("s{i}"), 40 + (i * 7) % 60, 30 + (i * 13) % 70)).collect();
        let placed = shelf_pack(&sizes, 256, 2).unwrap();
        assert_eq!(placed.len(), 30);
        for (i, a) in placed.iter().enumerate() { assert!(a.x + a.w <= 256 && a.y + a.h <= 256); for b in &placed[i + 1..] { if a.page == b.page { assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} {b:?}"); } } }
        assert!(placed.iter().map(|p| p.page).max().unwrap() >= 1);
        assert!(shelf_pack(&[("big".into(), 300, 10)], 256, 2).is_err());
    }
    #[test] fn atlas_writes_pages_index_and_textures() {
        let d = project("atlas"); make(&d.join("spr/a.png"), 30, 20, true); make(&d.join("spr/b.png"), 16, 16, false);
        let (n, pages) = pack_atlas(&d, &d.join("spr"), "ui", 128).unwrap(); assert_eq!((n, pages), (2, 1));
        assert_eq!(image::image_dimensions(d.join("atlas/ui_0.png")).unwrap(), (128, 128));
        let idx: Value = serde_json::from_str(&std::fs::read_to_string(d.join("atlas/ui.json")).unwrap()).unwrap(); assert_eq!(idx["a"]["w"], 30);
        let tres = std::fs::read_to_string(d.join("atlas/ui_a.tres")).unwrap(); assert!(tres.contains("res://atlas/ui_0.png") && tres.contains("Rect2("));
        assert!(pack_atlas(&d, &d.join("nothing"), "x", 128).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn batch_import_edits_only_existing_sidecars() {
        let d = project("imp"); make(&d.join("cg/a.png"), 8, 8, false); make(&d.join("cg/b.png"), 8, 8, false);
        std::fs::write(d.join("cg/a.png.import"), "[remap]\nimporter=\"texture\"\n\n[params]\n\ncompress/mode=0\n").unwrap();
        let n = batch_import_value(&d, &d.join("cg"), "compress/mode", "2"); assert_eq!(n, 1);
        assert!(std::fs::read_to_string(d.join("cg/a.png.import")).unwrap().contains("compress/mode=2")); assert!(!d.join("cg/b.png.import").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
