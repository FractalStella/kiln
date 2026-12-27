use crate::theme;
use anyhow::Context as _;
use eframe::egui;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const SIGNER: &str = include_str!("../../../../../../godot/tools/kiln_mod_sign.gd");

pub(super) fn template(project: &Path, id: &str, out: &Path) -> anyhow::Result<PathBuf> {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    if id.is_empty() {
        return Err(anyhow::anyhow!("Give the mod an id (letters, digits, _)"));
    }
    let name = std::fs::read_to_string(project.join(crate::project::godot::GAME_FILE))
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("config/name=").map(|v| v.trim_matches('"').to_string())))
        .unwrap_or_else(|| "the game".into());
    let file = out.join(format!("{id}.zip"));
    let f = std::fs::File::create(&file)?;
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
            "extends Node\n\n# Runs when the game loads this mod. With the game's script check on, no script in the pack may touch files, the network or the OS.\nfunc mod_ready(mods: Node) -> void:\n\tprint(\"Mod ready\")\n".into(),
        ),
        (
            format!("{base}/README.txt"),
            format!("A mod for {name}.\nPut items, quests, battle, relations, music, moments, cast and match_three data next to mod.json as .json (battle, relations, cast and match_three also as .tres); same ids replace the game's.\nFiles at the game's own paths (scenes/...) replace those files.\nZip this folder structure and drop it into the game's mods folder.\n"),
        ),
    ];
    for (path, text) in files {
        z.start_file(path, opt)?;
        z.write_all(text.as_bytes())?;
    }
    z.finish()?;
    Ok(file)
}

fn run_signer(args: &[&str]) -> anyhow::Result<String> {
    let engine = crate::platform::engine::any().context("The engine is not installed")?;
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let out = crate::platform::engine::run_script(&engine, "mod-sign", SIGNER, None, &args)?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    text.lines().find_map(|l| l.strip_prefix("KILNMOD ").map(String::from)).context("The engine gave no answer")
}

fn key_dir() -> PathBuf {
    crate::shell::data_dir(false).unwrap_or_else(std::env::temp_dir).join("mod_keys")
}

fn folder_name(project: &Path) -> String {
    project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "game".into())
}

pub(super) fn private_key(project: &Path) -> PathBuf {
    private_key_in(&key_dir(), project)
}

pub(super) fn private_key_in(dir: &Path, project: &Path) -> PathBuf {
    let full = std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
    let tag = &crate::util::text::sha256_hex(full.to_string_lossy().as_bytes())[..12];
    dir.join(format!("{}-{tag}.key", folder_name(project)))
}

// Keys used to be named after the game's folder only, so two games with the same folder name shared one file.
// An old key moves to this game only when its public half is the one this game ships.
fn old_key(project: &Path) -> Option<PathBuf> {
    let old = key_dir().join(format!("{}.key", folder_name(project)));
    (old.is_file() && project.join("kiln/mods_key.pub").is_file()).then_some(old)
}

fn claim_old_key(project: &Path) -> anyhow::Result<()> {
    let key = private_key(project);
    let Some(old) = old_key(project).filter(|_| !key.is_file()) else { return Ok(()) };
    let answer = run_signer(&["public", &old.to_string_lossy()])?;
    let Some(public) = answer.strip_prefix("PUB ") else { return Ok(()) };
    use base64::Engine as _;
    let public = base64::engine::general_purpose::STANDARD.decode(public.trim()).unwrap_or_default();
    let shipped = std::fs::read(project.join("kiln/mods_key.pub")).unwrap_or_default();
    if !public.is_empty() && String::from_utf8_lossy(&public).trim() == String::from_utf8_lossy(&shipped).trim() {
        std::fs::rename(&old, &key)?;
    }
    Ok(())
}

pub(super) fn keygen(project: &Path) -> anyhow::Result<()> {
    let private = private_key(project);
    std::fs::create_dir_all(private.parent().unwrap_or(Path::new(".")))?;
    std::fs::create_dir_all(project.join("kiln"))?;
    let public = project.join("kiln/mods_key.pub");
    let answer = run_signer(&["keygen", &private.to_string_lossy(), &public.to_string_lossy()])?;
    if answer == "OK" { Ok(()) } else { Err(anyhow::Error::msg(answer)) }
}

pub(super) fn mod_folder(pack: &Path) -> Option<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(pack).ok()?).ok()?;
    (0..z.len()).find_map(|i| {
        let name = z.by_index(i).ok()?.name().ok()?.to_string();
        name.strip_prefix("kiln_mods/").and_then(|r| r.strip_suffix("/mod.json")).map(String::from)
    })
}

pub(super) fn add_signature(pack: &Path, folder: &str, signature: &str) -> anyhow::Result<()> {
    let mut old = zip::ZipArchive::new(std::fs::File::open(pack)?)?;
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let sig_name = format!("kiln_mods/{folder}/mod.sig");
    for i in 0..old.len() {
        let mut f = old.by_index(i)?;
        let name: String = f.name().map(|n| n.to_string()).unwrap_or_default();
        if name == sig_name || f.is_dir() {
            continue;
        }
        let mut bytes = vec![];
        f.read_to_end(&mut bytes)?;
        files.push((name, bytes));
    }
    drop(old);
    let mut z = zip::ZipWriter::new(std::fs::File::create(pack)?);
    let opt = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        z.start_file(name, opt)?;
        z.write_all(&bytes)?;
    }
    z.start_file(sig_name, opt)?;
    z.write_all(signature.as_bytes())?;
    z.finish()?;
    Ok(())
}

pub(super) fn sign(project: &Path, pack: &Path) -> anyhow::Result<()> {
    claim_old_key(project)?;
    let private = private_key(project);
    if !private.is_file() {
        return Err(anyhow::anyhow!("Make a signing key first"));
    }
    let folder = mod_folder(pack).context("That zip has no kiln_mods/<id>/mod.json")?;
    let answer = run_signer(&["sign", &private.to_string_lossy(), &pack.to_string_lossy(), &folder])?;
    let signature = answer.strip_prefix("SIG ").ok_or(answer.clone()).map_err(anyhow::Error::msg)?;
    add_signature(pack, &folder, signature)
}

pub(super) fn ui(ui: &mut egui::Ui, project: &Path) {
    if let Some(pack) = crate::ui::files::take(&crate::ui::files::Asker::of(project).key("mod_sign")) {
        match sign(project, &pack) {
            Ok(()) => crate::modules::notify(crate::modules::Level::Info, format!("Signed {}", pack.display())),
            Err(e) => crate::modules::notify(crate::modules::Level::Error, format!("{e:#}")),
        }
    }
    let key = egui::Id::unique("mod_template_id");
    let mut text: String = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let id = &mut text;
    crate::theme::kit::Fold::new("Mods: template and signing").show(ui, |ui| {
        theme::row(ui, |ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(id).hint_text("e.g. more_swords").desired_width(120.0));
            if crate::theme::btn(ui, "Make a mod template")
                .on_hover_text("A starter .zip players can fill and drop into the mods folder")
                .clicked()
            {
                let out = project.join("builds");
                let _ = std::fs::create_dir_all(&out);
                match template(project, id, &out) {
                    Ok(f) => crate::modules::notify(crate::modules::Level::Info, format!("Made {}", f.display())),
                    Err(e) => crate::modules::notify(crate::modules::Level::Error, format!("{e:#}")),
                }
            }
        });
        let path_key = egui::Id::unique(("mod_key_path", project));
        let key_path: PathBuf = ui.data(|d| d.get_temp(path_key)).unwrap_or_else(|| private_key(project));
        ui.data_mut(|d| d.insert_temp(path_key, key_path.clone()));
        let has_key = key_path.is_file() || old_key(project).is_some();
        let confirm_key = egui::Id::unique(("mod_key_replace", project));
        let mut confirming: bool = ui.data(|d| d.get_temp(confirm_key)).unwrap_or(false) && has_key;
        let mut make = false;
        theme::row(ui, |ui| {
            if confirming {
                ui.label(theme::danger("Replace the key? Packs signed with the old one stop loading."));
                if crate::theme::btn(ui, "Discard the old key and make a new one").clicked() {
                    make = true;
                    confirming = false;
                }
                if crate::theme::btn(ui, "Keep the old key").clicked() {
                    confirming = false;
                }
                return;
            }
            if crate::theme::btn(ui, if has_key { "Make a new signing key" } else { "Make a signing key" })
                .on_hover_text("Keeps the private key in Kiln's data folder and puts kiln/mods_key.pub in the game")
                .clicked()
            {
                if has_key {
                    confirming = true;
                } else {
                    make = true;
                }
            }
            if crate::theme::btn_if(ui, has_key, "Sign a mod…").clicked() {
                crate::ui::files::pick(&crate::ui::files::Asker::of(project).key("mod_sign"), || {
                    crate::ui::files::Dialog::new().outside_projects().set_title("A mod to sign").add_filter("Mod", &["zip"])
                });
            }
        });
        ui.data_mut(|d| d.insert_temp(confirm_key, confirming));
        if make {
            match keygen(project) {
                Ok(()) => crate::modules::notify(crate::modules::Level::Info, "Signing key made: packs signed with it show as signed"),
                Err(e) => crate::modules::notify(crate::modules::Level::Error, format!("{e:#}")),
            }
        }
        ui.label(
            egui::RichText::new("Turn on Project Settings > kiln/mods/require_signed to refuse unsigned packs.")
                .size(crate::theme::text::SMALL)
                .color(theme::TEXT_MUTED),
        );
    });
    ui.data_mut(|d| d.insert_temp(key, text));
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/core/mod_tools/tests.rs"]
mod tests;
