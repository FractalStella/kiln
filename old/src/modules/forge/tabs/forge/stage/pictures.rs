use super::*;
use anyhow::Context as _;
use eframe::egui::RichText;
use image::{DynamicImage, GenericImageView, ImageFormat};
use serde_json::{Value, json};

pub(super) fn is_picture(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.as_str()))
}

fn pictures_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = crate::util::files::source_files(dir, &["png", "jpg", "jpeg", "webp"]);
    out.retain(|p| is_picture(p));
    out.sort();
    out
}

fn has_alpha(img: &DynamicImage) -> bool {
    img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 255)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Report {
    pub files: usize,
    pub before: u64,
    pub after: u64,
    pub failed: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Opts {
    pub max_edge: u32,
    pub jpeg_quality: u8,
    pub opaque_to_jpeg: bool,
    pub lossy_webp: bool,
}
impl Default for Opts {
    fn default() -> Self {
        Opts { max_edge: 2048, jpeg_quality: 88, opaque_to_jpeg: false, lossy_webp: false }
    }
}

pub(super) static JOB: std::sync::Mutex<Option<(usize, usize, Option<String>)>> = std::sync::Mutex::new(None);

fn progress(done: usize, total: usize) {
    if let Ok(mut j) = JOB.lock() {
        *j = Some((done, total, None));
    }
}

const WEBP: &str = include_str!("../../../../../../godot/tools/kiln_webp.gd");

/// Re-encodes PNG copies as lossy WebP through the engine (Image.save_webp). Returns how many were made.
pub(super) fn lossy_webp(files: &[PathBuf], quality: u8) -> anyhow::Result<usize> {
    if files.is_empty() {
        return Ok(0);
    }
    let engine = crate::platform::engine::any().context("Lossy WebP needs the engine")?;
    let list = std::env::temp_dir().join(format!("kiln-webp-{}.txt", std::process::id()));
    let lines: Vec<String> = files.iter().map(|f| format!("{}\t{}", f.display(), f.with_extension("webp").display())).collect();
    crate::util::files::save_file(&list, lines.join("\n"))?;
    let out =
        crate::platform::engine::run_script(&engine, "webp", WEBP, None, &[list.into(), format!("{:.2}", quality as f32 / 100.0).into()])?;
    let text = String::from_utf8_lossy(&out.stdout);
    let made = text
        .lines()
        .find_map(|l| l.strip_prefix("KILNWEBP OK "))
        .and_then(|n| n.trim().parse().ok())
        .context("The engine did not convert the pictures")?;
    for f in files {
        if f.with_extension("webp").is_file() {
            let _ = std::fs::remove_file(f);
        }
    }
    Ok(made)
}

fn save_jpeg(img: &DynamicImage, path: &Path, quality: u8) -> anyhow::Result<()> {
    let file = std::fs::File::create(path)?;
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), quality);
    enc.encode_image(&img.to_rgb8()).map_err(anyhow::Error::from)
}

pub(super) fn optimise(folder: &Path, out_dir: &Path, opts: Opts) -> Report {
    let mut report = Report::default();
    let all = pictures_in(folder);
    let total = all.len();
    let mut for_webp: Vec<PathBuf> = vec![];
    for (index, file) in all.into_iter().enumerate() {
        progress(index, total);
        let rel = file.strip_prefix(folder).unwrap_or(&file).to_path_buf();
        let Ok(bytes) = std::fs::metadata(&file).map(|m| m.len()) else { continue };
        let result = (|| -> anyhow::Result<u64> {
            let mut img = crate::imgfmt::open(&file)?;
            let (w, h) = img.dimensions();
            if opts.max_edge > 0 && w.max(h) > opts.max_edge {
                img = img.resize(opts.max_edge, opts.max_edge, image::imageops::FilterType::Lanczos3);
            }
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("png").to_lowercase();
            let mut target = out_dir.join(&rel);
            let jpeg = ext == "jpg" || ext == "jpeg" || (opts.opaque_to_jpeg && ext == "png" && !has_alpha(&img));
            if jpeg && ext == "png" {
                target.set_extension("jpg");
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            if opts.lossy_webp && !jpeg {
                target.set_extension("png");
                img.save_with_format(&target, ImageFormat::Png)?;
                for_webp.push(target.clone());
            } else if jpeg {
                save_jpeg(&img, &target, opts.jpeg_quality)?;
            } else if ext == "webp" {
                img.save_with_format(&target, ImageFormat::WebP)?;
            } else {
                img.save_with_format(&target, ImageFormat::Png)?;
            }
            std::fs::metadata(&target).map(|m| m.len()).map_err(anyhow::Error::from)
        })();
        match result {
            Ok(after) => {
                report.files += 1;
                report.before += bytes;
                report.after += after;
            }
            Err(e) => report.failed.push(format!("{}: {e}", rel.display())),
        }
    }
    if !for_webp.is_empty() {
        let before: u64 = for_webp.iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum();
        match lossy_webp(&for_webp, opts.jpeg_quality) {
            Ok(_) => {
                let after: u64 = for_webp.iter().filter_map(|f| std::fs::metadata(f.with_extension("webp")).ok()).map(|m| m.len()).sum();
                report.after = report.after + after - before.min(report.after);
            }
            Err(e) => report.failed.push(format!("{e:#}")),
        }
    }
    progress(total, total);
    report
}

fn res_path(project: &Path, p: &Path) -> String {
    format!("res://{}", p.strip_prefix(project).unwrap_or(p).to_string_lossy().replace('\\', "/"))
}
fn from_res(project: &Path, r: &str) -> PathBuf {
    project.join(r.trim_start_matches("res://"))
}

pub(super) fn cover_source(project: &Path, m: &Value) -> Option<String> {
    let direct = m["pages"].as_array().and_then(|a| a.first()).and_then(|v| v.as_str()).or_else(|| m["path"].as_str()).unwrap_or("");
    if !direct.is_empty() && is_picture(Path::new(direct)) {
        return Some(direct.to_string());
    }
    if let Some(cover) = m["cover"].as_str().filter(|c| !c.is_empty() && is_picture(Path::new(c))) {
        return Some(cover.to_string());
    }
    let text = std::fs::read_to_string(from_res(project, direct)).ok()?;
    let mut rest = text.as_str();
    while let Some(at) = rest.find("res://") {
        let tail = &rest[at..];
        let end = tail.find(|c: char| c == '"' || c == '\'' || c.is_whitespace() || c == ')').unwrap_or(tail.len());
        let candidate = &tail[..end];
        if is_picture(Path::new(candidate)) && from_res(project, candidate).is_file() {
            return Some(candidate.to_string());
        }
        rest = &tail[end.max(6)..];
    }
    None
}

pub(super) fn thumbnails(project: &Path, width: u32, height: u32, force: bool) -> (usize, Vec<String>) {
    let file = project.join("kiln").join("moments.json");
    let Some(mut moments) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()) else {
        return (0, vec!["kiln/moments.json is missing".into()]);
    };
    let out_dir = project.join("kiln").join("thumbs");
    let mut made = 0;
    let mut notes = vec![];
    for m in moments.iter_mut() {
        let id = m["id"].as_str().unwrap_or("").to_string();
        if id.is_empty() || (!force && m["thumb"].as_str().is_some_and(|t| !t.is_empty())) {
            continue;
        }
        let Some(source) = cover_source(project, m) else { continue };
        let path = from_res(project, &source);
        match crate::imgfmt::open(&path) {
            Ok(img) => {
                let thumb = img.resize_to_fill(width, height, image::imageops::FilterType::Lanczos3);
                let _ = std::fs::create_dir_all(&out_dir);
                let target = out_dir.join(format!("{id}.png"));
                match thumb.save_with_format(&target, ImageFormat::Png) {
                    Ok(_) => {
                        m["thumb"] = json!(res_path(project, &target));
                        made += 1;
                    }
                    Err(e) => notes.push(format!("{id}: {e}")),
                }
            }
            Err(e) => notes.push(format!("{id}: {source}: {e}")),
        }
    }
    if made > 0 {
        let text = serde_json::to_string_pretty(&moments).unwrap_or_default() + "\n";
        if let Err(e) = crate::project::save_game_json(&file, &text) {
            notes.push(format!("moments.json: {e:#}"));
        }
    }
    (made, notes)
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placed {
    pub name: String,
    pub page: usize,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

pub(super) fn shelf_pack(sizes: &[(String, u32, u32)], page: u32, pad: u32) -> anyhow::Result<Vec<Placed>> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by(|a, b| sizes[*b].2.cmp(&sizes[*a].2).then(sizes[*a].0.cmp(&sizes[*b].0)));
    let mut out: Vec<Placed> = vec![];
    let (mut pg, mut x, mut y, mut shelf) = (0usize, 0u32, 0u32, 0u32);
    for i in order {
        let (name, w, h) = (&sizes[i].0, sizes[i].1, sizes[i].2);
        if w + pad * 2 > page || h + pad * 2 > page {
            return Err(anyhow::anyhow!("{name} is {w} × {h}, bigger than a {page} page"));
        }
        if x + w + pad * 2 > page {
            x = 0;
            y += shelf;
            shelf = 0;
        }
        if y + h + pad * 2 > page {
            pg += 1;
            x = 0;
            y = 0;
            shelf = 0;
        }
        out.push(Placed { name: name.clone(), page: pg, x: x + pad, y: y + pad, w, h });
        x += w + pad * 2;
        shelf = shelf.max(h + pad * 2);
    }
    Ok(out)
}

/// Copies each picture's outer pixels into its padding so filtering never bleeds in a neighbour.
pub(super) fn extrude(sheet: &mut image::RgbaImage, x: u32, y: u32, w: u32, h: u32, pad: u32) {
    let (sw, sh) = sheet.dimensions();
    for d in 1..=pad {
        for i in 0..w {
            let top = *sheet.get_pixel(x + i, y);
            let bottom = *sheet.get_pixel(x + i, y + h - 1);
            if y >= d {
                sheet.put_pixel(x + i, y - d, top);
            }
            if y + h - 1 + d < sh {
                sheet.put_pixel(x + i, y + h - 1 + d, bottom);
            }
        }
        for j in 0..h {
            let left = *sheet.get_pixel(x, y + j);
            let right = *sheet.get_pixel(x + w - 1, y + j);
            if x >= d {
                sheet.put_pixel(x - d, y + j, left);
            }
            if x + w - 1 + d < sw {
                sheet.put_pixel(x + w - 1 + d, y + j, right);
            }
        }
    }
    for (cx, cy) in [(x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)] {
        let c = *sheet.get_pixel(cx, cy);
        for dx in 0..=pad {
            for dy in 0..=pad {
                let px = if cx == x { cx.checked_sub(dx) } else { Some(cx + dx).filter(|v| *v < sw) };
                let py = if cy == y { cy.checked_sub(dy) } else { Some(cy + dy).filter(|v| *v < sh) };
                if let (Some(px), Some(py)) = (px, py) {
                    if (px < x || px >= x + w) && (py < y || py >= y + h) {
                        sheet.put_pixel(px, py, c);
                    }
                }
            }
        }
    }
}

// Only the tests use this.
#[cfg(test)]
pub(super) fn pack_atlas(project: &Path, folder: &Path, name: &str, page: u32) -> anyhow::Result<(usize, usize)> {
    pack_atlas_with(project, folder, name, page, 2, false)
}

pub(super) fn pack_atlas_with(
    project: &Path,
    folder: &Path,
    name: &str,
    page: u32,
    pad: u32,
    extrude_edges: bool,
) -> anyhow::Result<(usize, usize)> {
    let files = pictures_in(folder);
    if files.is_empty() {
        return Err(anyhow::anyhow!("no pictures in that folder"));
    }
    let mut images: Vec<(String, DynamicImage)> = vec![];
    for f in &files {
        let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        images.push((stem, crate::imgfmt::open(f).map_err(|e| anyhow::anyhow!("{}: {e}", f.display()))?));
    }
    let sizes: Vec<(String, u32, u32)> = images.iter().map(|(n, i)| (n.clone(), i.width(), i.height())).collect();
    let placed = shelf_pack(&sizes, page, pad)?;
    let pages = placed.iter().map(|p| p.page).max().unwrap_or(0) + 1;
    let out_dir = project.join("atlas");
    std::fs::create_dir_all(&out_dir)?;
    let mut sheets: Vec<image::RgbaImage> = (0..pages).map(|_| image::RgbaImage::new(page, page)).collect();
    let mut index = serde_json::Map::new();
    for p in &placed {
        let img = &images.iter().find(|(n, _)| n == &p.name).unwrap().1;
        image::imageops::overlay(&mut sheets[p.page], &img.to_rgba8(), p.x as i64, p.y as i64);
        if extrude_edges && pad > 0 && p.w > 0 && p.h > 0 {
            extrude(&mut sheets[p.page], p.x, p.y, p.w, p.h, pad);
        }
        index.insert(p.name.clone(), json!({"page": p.page, "x": p.x, "y": p.y, "w": p.w, "h": p.h}));
        let sheet = res_path(project, &out_dir.join(format!("{name}_{}.png", p.page)));
        let tres = format!(
            "[gd_resource type=\"AtlasTexture\" load_steps=2 format=3]\n\n[ext_resource type=\"Texture2D\" path=\"{sheet}\" id=\"1\"]\n\n[resource]\natlas = ExtResource(\"1\")\nregion = Rect2({}, {}, {}, {})\n",
            p.x, p.y, p.w, p.h
        );
        crate::util::files::save_file(out_dir.join(format!("{name}_{}.tres", p.name)), tres)?;
    }
    for (i, sheet) in sheets.iter().enumerate() {
        sheet.save_with_format(out_dir.join(format!("{name}_{i}.png")), ImageFormat::Png)?;
    }
    crate::util::files::save_file(
        out_dir.join(format!("{name}.json")),
        serde_json::to_string_pretty(&Value::Object(index)).unwrap_or_default() + "\n",
    )?;
    Ok((placed.len(), pages))
}

/// Import settings and project switches for a target platform: desktop (VRAM S3TC/BPTC), mobile (ETC2/ASTC),
/// web (Basis Universal, small downloads) or small (lossy, smallest files, no GPU compression).
pub(super) fn platform_compression(project: &Path, folder: &Path, target: &str) -> anyhow::Result<usize> {
    let (mode, high) = match target {
        "desktop" => ("2", "true"),
        "mobile" => ("2", "false"),
        "web" => ("4", "false"),
        "small" => ("1", "false"),
        _ => return Err(anyhow::anyhow!("Unknown platform")),
    };
    let mut n = batch_import_value(folder, "compress/mode", mode);
    n += batch_import_value(folder, "compress/high_quality", high);
    if target == "mobile" || target == "web" {
        crate::project::godot::edit_settings(project, |text| {
            super::pcfg::set(text, "rendering/textures/vram_compression/import_etc2_astc", "true")
        })?;
    }
    Ok(n)
}

pub(super) fn batch_import_value(folder: &Path, key: &str, value: &str) -> usize {
    let mut n = 0;
    for f in pictures_in(folder) {
        let sc = super::assets::sidecar(&f);
        if let Ok(t) = std::fs::read_to_string(&sc) {
            let new = super::assets::write_value(&t, key, value);
            if new != t {
                let _ = crate::util::files::save_file(&sc, new);
                n += 1;
            }
        }
    }
    n
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PicState {
    pub folder: String,
    pub max_edge: String,
    pub quality: String,
    pub to_jpeg: bool,
    pub atlas: String,
    pub msg: String,
    pub key: String,
    pub value: String,
    pub webp: bool,
    pub pad: String,
    pub extrude: bool,
}
impl Default for PicState {
    fn default() -> Self {
        PicState {
            folder: "cg".into(),
            max_edge: "2048".into(),
            quality: "88".into(),
            to_jpeg: false,
            atlas: "sprites".into(),
            msg: String::new(),
            key: "compress/mode".into(),
            value: "2".into(),
            webp: false,
            pad: "2".into(),
            extrude: true,
        }
    }
}

pub(super) fn ui(ui: &mut egui::Ui, st: &mut PicState, proj: &Path) {
    use crate::forge_ui as f;
    use crate::theme::Tone;
    crate::theme::note(ui, Tone::Teal, "Your original pictures are never changed.");
    crate::theme::kit::section_card(ui, "Folder to work on", "Tools 1, 3 and 4 below work on this folder", "layers", |ui| {
        crate::theme::kit::form_row(ui, "Folder", "A folder inside your project, for example cg or art/sprites. No res:// needed.", |ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut st.folder).desired_width(220.0).hint_text("for example cg"));
        });
        let exists = proj.join(st.folder.trim()).is_dir();
        crate::theme::kit::chip(
            ui,
            if exists { "Folder found" } else { "No such folder in this project" },
            if exists { Tone::Moss } else { Tone::Rust },
        );
    });
    let folder = proj.join(st.folder.trim());
    crate::theme::kit::section_card(
        ui,
        "1. Make smaller copies",
        "Shrinks every picture in the folder into a new folder next to it",
        "export",
        |ui| {
            crate::theme::kit::form_row(
                ui,
                "Biggest side (pixels)",
                "Pictures larger than this are scaled down so their longest side is this long. Smaller ones are left alone.",
                |ui| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut st.max_edge).desired_width(70.0).hint_text("2048"));
                },
            );
            crate::theme::kit::form_row(
                ui,
                "JPEG quality (1-100)",
                "Higher looks better and makes bigger files. 85 to 90 is a good balance.",
                |ui| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut st.quality).desired_width(70.0).hint_text("88"));
                },
            );
            f::toggle(
                ui,
                &mut st.to_jpeg,
                "Turn pictures without transparency into JPEG",
                "Smaller files. Pictures with see-through parts stay PNG.",
            );
            f::toggle(
                ui,
                &mut st.webp,
                "Lossy WebP for the rest",
                "Much smaller than PNG; uses the JPEG quality above. Made by the engine.",
            );
            ui.add_space(4.0);
            let job = JOB.lock().ok().and_then(|j| j.clone());
            if let Some((done, total, result)) = &job {
                if let Some(text) = result {
                    st.msg = text.clone();
                    if let Ok(mut j) = JOB.lock() {
                        *j = None;
                    }
                } else {
                    ui.add(
                        crate::theme::look::progress(*done as f32 / (*total).max(1) as f32)
                            .text(format!("{done} of {total}"))
                            .desired_width(260.0),
                    );
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(150));
                }
            }
            ui.horizontal(|ui| {
                let running = job.as_ref().is_some_and(|j| j.2.is_none());
                if crate::theme::btn_if(ui, !running, "Make smaller copies")
                    .on_hover_text("Writes the copies, leaves the originals where they are")
                    .clicked()
                {
                    let opts = Opts {
                        max_edge: st.max_edge.trim().parse().unwrap_or(2048),
                        jpeg_quality: st.quality.trim().parse().unwrap_or(88),
                        opaque_to_jpeg: st.to_jpeg,
                        lossy_webp: st.webp,
                    };
                    let out = proj.join(format!("{}_optimised", st.folder.trim()));
                    let src = folder.clone();
                    progress(0, 1);
                    std::thread::spawn(move || {
                        let r = optimise(&src, &out, opts);
                        let text = format!(
                            "{} picture(s) went from {:.1} MB to {:.1} MB. The copies are in {}{}",
                            r.files,
                            r.before as f64 / 1e6,
                            r.after as f64 / 1e6,
                            out.display(),
                            if r.failed.is_empty() { String::new() } else { format!(" ({} failed: {})", r.failed.len(), r.failed[0]) }
                        );
                        if let Ok(mut j) = JOB.lock() {
                            *j = Some((1, 1, Some(text)));
                        }
                    });
                }
                ui.label(
                    RichText::new(format!("Result: {}_optimised", st.folder.trim()))
                        .size(crate::theme::text::BODY)
                        .color(theme::TEXT_MUTED),
                );
            });
        },
    );
    crate::theme::kit::section_card(
        ui,
        "2. Thumbnails for the gallery",
        "Gives every gallery picture that has no thumbnail a small one",
        "grid",
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new("Makes a 320×200 thumbnail for each moment without one. Ignores the folder above.")
                        .size(crate::theme::text::BODY)
                        .color(theme::TEXT_SECONDARY),
                )
                .wrap(),
            );
            if theme::primary_button(ui, "", "Make thumbnails", "Writes kiln/thumbs/<id>.png and sets it on each moment").clicked() {
                let (n, notes) = thumbnails(proj, 320, 200, false);
                st.msg = format!("{n} thumbnail(s) made{}", notes.first().map(|x| format!(" ({x})")).unwrap_or_default());
            }
        },
    );
    crate::theme::kit::section_card(
        ui,
        "3. Pack into one atlas",
        "Joins the folder's small pictures into a few big sheets so the game draws them faster",
        "box",
        |ui| {
            crate::theme::kit::form_row(
                ui,
                "Atlas name",
                "The sheets are called <name>_0.png, <name>_1.png and so on, inside the atlas folder.",
                |ui| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut st.atlas).desired_width(160.0).hint_text("sprites"));
                },
            );
            crate::theme::kit::form_row(ui, "Padding (pixels)", "Space around each picture on the sheet.", |ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut st.pad).desired_width(50.0).hint_text("2"));
            });
            f::toggle(
                ui,
                &mut st.extrude,
                "Extrude edges",
                "Repeats each picture's border pixels into its padding, so scaled sprites never show seams",
            );
            if theme::primary_button(
                ui,
                "",
                "Pack the folder",
                "Writes atlas/<name>_0.png and a ready-to-use AtlasTexture for every picture",
            )
            .clicked()
            {
                st.msg = match pack_atlas_with(proj, &folder, st.atlas.trim(), 2048, st.pad.trim().parse().unwrap_or(2), st.extrude) {
                    Ok((n, p)) => format!("Packed {n} picture(s) into {p} sheet(s) in the atlas folder"),
                    Err(e) => format!("{e:#}"),
                };
            }
        },
    );
    crate::theme::kit::section_card(
        ui,
        "4. Change an import setting on all of them",
        "For pictures Kiln has already imported. Advanced",
        "sliders",
        |ui| {
            crate::theme::kit::form_row(ui, "Setting", "The name of the import option. compress/mode is the usual one.", |ui| {
                ui.add(crate::theme::kit::TextEdit::singleline(&mut st.key).desired_width(200.0).hint_text("compress/mode"));
            });
            crate::theme::kit::form_row(
                ui,
                "New value",
                "For compress/mode: 0 is lossless, 1 is lossy, 2 is VRAM compressed (fast on the graphics card).",
                |ui| {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut st.value).desired_width(70.0).hint_text("2"));
                },
            );
            ui.add(
                egui::Label::new(
                    RichText::new("compress/mode: 0 lossless, 1 lossy, 2 VRAM compressed.")
                        .size(crate::theme::text::SMALL)
                        .color(theme::TEXT_MUTED),
                )
                .wrap(),
            );
            if theme::primary_button(ui, "", "Apply to the folder", "Edits the .import file of each picture in the folder").clicked() {
                let n = batch_import_value(&folder, st.key.trim(), st.value.trim());
                st.msg = format!("Changed {n} import file(s). The engine imports them again.");
            }
        },
    );
    crate::theme::kit::section_card(
        ui,
        "5. Compression for a platform",
        "Sets the folder's import compression and the project switches for where the game runs",
        "sliders",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                for (target, label, tip) in [
                    ("desktop", "Desktop", "VRAM compressed, high quality (S3TC/BPTC)"),
                    ("mobile", "Phones", "VRAM compressed with ETC2/ASTC switched on"),
                    ("web", "Web", "Basis Universal: small downloads that the browser's GPU unpacks"),
                    ("small", "Smallest files", "Lossy, no GPU compression"),
                ] {
                    if crate::theme::btn_any(ui, label).on_hover_text(tip).clicked() {
                        st.msg = match platform_compression(proj, &folder, target) {
                            Ok(n) => format!("{label}: changed {n} import setting(s). The engine imports them again."),
                            Err(e) => format!("{e:#}"),
                        };
                    }
                }
            });
        },
    );
    if !st.msg.is_empty() {
        crate::theme::note(ui, Tone::Moss, &st.msg.clone());
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/stage/pictures/tests.rs"]
mod tests;
