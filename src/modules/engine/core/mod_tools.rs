use crate::theme;
use eframe::egui;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const SIGNER: &str = include_str!("../../../../engine/tools/kiln_mod_sign.gd");

pub(super) fn template(project: &Path, id: &str, out: &Path) -> Result<PathBuf, String> {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if id.is_empty() {
        return Err("Give the mod an id (letters, digits, _)".into());
    }
    let name = std::fs::read_to_string(project.join("project.godot"))
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("config/name=").map(|v| v.trim_matches('"').to_string())))
        .unwrap_or_else(|| "the game".into());
    let file = out.join(format!("{id}.zip"));
    let f = std::fs::File::create(&file).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(f);
    let opt = zip::write::SimpleFileOptions::default();
    let base = format!("kiln_mods/{id}");
    let manifest = serde_json::json!({"id": id, "name": format!("My {name} mod"), "version": "1.0", "author": "", "requires": [], "order": 100, "script": format!("res://{base}/mod.gd")});
    let files: Vec<(String, String)> = vec![
        (format!("{base}/mod.json"), serde_json::to_string_pretty(&manifest).unwrap_or_default()),
        (format!("{base}/items.json"), "[]\n".into()),
        (format!("{base}/quests.json"), "{}\n".into()),
        (format!("{base}/i18n/en.json"), "{}\n".into()),
        (
            format!("{base}/mod.gd"),
            "extends Node\n\n# Runs when the game loads this mod. Mods may not touch files, the network or the OS.\nfunc mod_ready(mods: Node) -> void:\n\tprint(\"Mod ready\")\n".into(),
        ),
        (
            format!("{base}/README.txt"),
            format!("A mod for {name}.\nPut items, quests, battle, relations, music, moments and cast data next to mod.json; same ids replace the game's.\nFiles at the game's own paths (events/..., scenes/...) replace those files.\nZip this folder structure and drop it into the game's mods folder.\n"),
        ),
    ];
    for (path, text) in files {
        z.start_file(path, opt).map_err(|e| e.to_string())?;
        z.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(file)
}

fn run_signer(args: &[&str]) -> Result<String, String> {
    let engine = crate::lint_worker::engine_binary().ok_or("The engine is not installed")?;
    let script = std::env::temp_dir().join(format!("kiln-mod-sign-{}.gd", std::process::id()));
    std::fs::write(&script, SIGNER).map_err(|e| e.to_string())?;
    let out = crate::engine_command::engine_command(&engine)
        .args(["--headless", "-s"])
        .arg(&script)
        .arg("--")
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    text.lines().find_map(|l| l.strip_prefix("KILNMOD ").map(String::from)).ok_or_else(|| "The engine gave no answer".into())
}

pub(super) fn private_key(project: &Path) -> PathBuf {
    crate::shell::data_dir(false)
        .unwrap_or_else(std::env::temp_dir)
        .join("mod_keys")
        .join(format!("{}.key", project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "game".into())))
}

pub(super) fn keygen(project: &Path) -> Result<(), String> {
    let private = private_key(project);
    std::fs::create_dir_all(private.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(project.join("kiln")).map_err(|e| e.to_string())?;
    let public = project.join("kiln/mods_key.pub");
    let answer = run_signer(&["keygen", &private.to_string_lossy(), &public.to_string_lossy()])?;
    if answer == "OK" { Ok(()) } else { Err(answer) }
}

pub(super) fn mod_folder(pack: &Path) -> Option<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack).ok()?).ok()?;
    (0..z.len()).find_map(|i| {
        let name = z.by_index(i).ok()?.name().ok()?.to_string();
        name.strip_prefix("kiln_mods/").and_then(|r| r.strip_suffix("/mod.json")).map(String::from)
    })
}

pub(super) fn add_signature(pack: &Path, folder: &str, signature: &str) -> Result<(), String> {
    let mut old = zip::ZipArchive::new(std::fs::File::open(pack).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let sig_name = format!("kiln_mods/{folder}/mod.sig");
    for i in 0..old.len() {
        let mut f = old.by_index(i).map_err(|e| e.to_string())?;
        let name: String = f.name().map(|n| n.to_string()).unwrap_or_default();
        if name == sig_name || f.is_dir() {
            continue;
        }
        let mut bytes = vec![];
        f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        files.push((name, bytes));
    }
    drop(old);
    let mut z = zip::ZipWriter::new(std::fs::File::create(pack).map_err(|e| e.to_string())?);
    let opt = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    z.start_file(sig_name, opt).map_err(|e| e.to_string())?;
    z.write_all(signature.as_bytes()).map_err(|e| e.to_string())?;
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn sign(project: &Path, pack: &Path) -> Result<(), String> {
    let private = private_key(project);
    if !private.is_file() {
        return Err("Make a signing key first".into());
    }
    let folder = mod_folder(pack).ok_or("That zip has no kiln_mods/<id>/mod.json")?;
    let answer = run_signer(&["sign", &private.to_string_lossy(), &pack.to_string_lossy(), &folder])?;
    let signature = answer.strip_prefix("SIG ").ok_or(answer.clone())?;
    add_signature(pack, &folder, signature)
}

pub(super) fn ui(ui: &mut egui::Ui, project: &Path) {
    if let Some(pack) = crate::tabs::fd::take("mod_sign") {
        match sign(project, &pack) {
            Ok(()) => crate::tabs::notify(crate::tabs::Level::Info, format!("Signed {}", pack.display())),
            Err(e) => crate::tabs::notify(crate::tabs::Level::Error, e),
        }
    }
    let key = egui::Id::unique("mod_template_id");
    let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let id = &mut text;
    egui::CollapsingHeader::new("Mods: template and signing").show(ui, |ui| {
        theme::row(ui, |ui| {
            ui.add(egui::TextEdit::singleline(id).hint_text("mod id").desired_width(120.0));
            if crate::theme::btn(ui, "Make a mod template")
                .on_hover_text("A starter .zip players can fill and drop into the mods folder")
                .clicked()
            {
                let out = project.join("builds");
                let _ = std::fs::create_dir_all(&out);
                match template(project, id, &out) {
                    Ok(f) => crate::tabs::notify(crate::tabs::Level::Info, format!("Made {}", f.display())),
                    Err(e) => crate::tabs::notify(crate::tabs::Level::Error, e),
                }
            }
        });
        let has_key = private_key(project).is_file();
        theme::row(ui, |ui| {
            if ui
                .button(if has_key { "Make a new signing key" } else { "Make a signing key" })
                .on_hover_text("Keeps the private key in Kiln's data folder and puts kiln/mods_key.pub in the game")
                .clicked()
            {
                match keygen(project) {
                    Ok(()) => crate::tabs::notify(crate::tabs::Level::Info, "Signing key made; the game now checks signatures"),
                    Err(e) => crate::tabs::notify(crate::tabs::Level::Error, e),
                }
            }
            if ui.add_enabled(has_key, egui::Button::new("Sign a mod…")).clicked() {
                crate::tabs::fd::pick("mod_sign", || {
                    crate::tabs::fd::Dialog::new().outside_projects().set_title("A mod to sign").add_filter("Mod", &["zip"])
                });
            }
        });
        ui.label(egui::RichText::new("Set require_signed on KilnMods to refuse unsigned packs.").size(11.0).color(theme::BONE3));
    });
    ui.data_mut(|d| d.insert_temp(key, text));
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/mod_tools/tests.rs"]
mod tests;
