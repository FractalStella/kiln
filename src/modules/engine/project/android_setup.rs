use crate::theme;
use eframe::egui;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

const TOOLS_LINUX: &str = "https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip";
const TOOLS_WINDOWS: &str = "https://dl.google.com/android/repository/commandlinetools-win-11076708_latest.zip";
pub(super) const PACKAGES: &[&str] =
    &["platform-tools", "build-tools;35.0.0", "platforms;android-35", "cmake;3.10.2.4988404", "ndk;28.1.13356709"];

pub(super) fn java_home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("JAVA_HOME").map(PathBuf::from).filter(|p| p.join("bin").is_dir()) {
        return Some(home);
    }
    let out = crate::quiet_command::quiet_command("java").args(["-XshowSettings:properties", "-version"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
    text.lines().find_map(|l| l.trim().strip_prefix("java.home = ")).map(PathBuf::from).filter(|p| p.is_dir())
}

pub(super) fn kiln_sdk() -> PathBuf {
    crate::shell::data_dir(false).unwrap_or_else(std::env::temp_dir).join("android-sdk")
}

pub(super) fn sdk_home() -> Option<PathBuf> {
    let mut places: Vec<PathBuf> =
        ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(|k| std::env::var_os(k).map(PathBuf::from)).collect();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("LOCALAPPDATA")) {
        let home = PathBuf::from(home);
        places.push(home.join("Android").join("Sdk"));
        places.push(home.join("Android").join("sdk"));
    }
    places.push(kiln_sdk());
    places.into_iter().find(|p| p.join("platform-tools").is_dir() || p.join("cmdline-tools").is_dir())
}

fn sdkmanager(sdk: &Path) -> PathBuf {
    sdk.join("cmdline-tools").join("latest").join("bin").join(if cfg!(windows) { "sdkmanager.bat" } else { "sdkmanager" })
}

/// Godot's editor settings file for this engine version, where export reads the SDK and Java paths.
pub(super) fn editor_settings(version: &str) -> Option<PathBuf> {
    let short: String = version.split('.').take(2).collect::<Vec<_>>().join(".");
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Godot"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .map(|d| d.join("godot"))
    }?;
    Some(base.join(format!("editor_settings-{short}.tres")))
}

/// Sets export/android/android_sdk_path and java_sdk_path in an editor settings text (adding the file's skeleton if empty).
pub(super) fn with_paths(text: &str, sdk: &Path, java: Option<&Path>) -> String {
    let mut out = if text.trim().is_empty() {
        "[gd_resource type=\"EditorSettings\" format=3]\n\n[resource]\n".to_string()
    } else {
        text.to_string()
    };
    let mut set = |key: &str, value: &str| {
        let line = format!("{key} = \"{}\"", value.replace('\\', "/"));
        let mut lines: Vec<String> = out.lines().map(String::from).collect();
        if let Some(at) = lines.iter().position(|l| l.starts_with(&format!("{key} ="))) {
            lines[at] = line;
        } else if let Some(at) = lines.iter().position(|l| l.trim() == "[resource]") {
            lines.insert(at + 1, line);
        } else {
            lines.push(line);
        }
        out = lines.join("\n") + "\n";
    };
    set("export/android/android_sdk_path", &sdk.to_string_lossy());
    if let Some(j) = java {
        set("export/android/java_sdk_path", &j.to_string_lossy());
    }
    out
}

pub(super) fn write_settings(version: &str, sdk: &Path, java: Option<&Path>) -> Result<PathBuf, String> {
    let file = editor_settings(version).ok_or("No settings folder")?;
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    crate::util::files::save_file(&file, with_paths(&text, sdk, java)).map_err(|e| e.to_string())?;
    Ok(file)
}

/// Downloads Google's command line tools into Kiln's own SDK folder, accepts the licences the person agreed to in the
/// dialog and installs the packages a Godot Android export needs.
fn install(log: &mpsc::Sender<String>) -> Result<PathBuf, String> {
    let sdk = kiln_sdk();
    let tools = sdk.join("cmdline-tools").join("latest");
    if !sdkmanager(&sdk).is_file() {
        let _ = log.send("Downloading Android command line tools (about 150 MB)".into());
        let url = if cfg!(windows) { TOOLS_WINDOWS } else { TOOLS_LINUX };
        let mut resp = ureq::get(url).header("User-Agent", "kiln").call().map_err(|e| format!("Download failed: {e}"))?;
        let mut bytes = vec![];
        resp.body_mut().as_reader().read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
            let Some(name) = f.enclosed_name() else { continue };
            let rel = name.strip_prefix("cmdline-tools").unwrap_or(&name).to_path_buf();
            let target = tools.join(rel);
            if f.is_dir() {
                std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
                continue;
            }
            std::fs::create_dir_all(target.parent().unwrap_or(&tools)).map_err(|e| e.to_string())?;
            let mut data = vec![];
            f.read_to_end(&mut data).map_err(|e| e.to_string())?;
            std::fs::write(&target, data).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            if let Some(mode) = f.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode));
            }
        }
    }
    let manager = sdkmanager(&sdk);
    let _ = log.send("Accepting the Android SDK licences you agreed to".into());
    let mut child = crate::quiet_command::quiet_command(&manager)
        .arg(format!("--sdk_root={}", sdk.display()))
        .arg("--licenses")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not run sdkmanager (is Java installed?): {e}"))?;
    if let Some(mut input) = child.stdin.take() {
        for _ in 0..30 {
            let _ = input.write_all(b"y\n");
        }
    }
    let _ = child.wait();
    for package in PACKAGES {
        let _ = log.send(format!("Installing {package}"));
        let ok = crate::quiet_command::quiet_command(&manager)
            .arg(format!("--sdk_root={}", sdk.display()))
            .arg(package)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !ok {
            return Err(format!("sdkmanager could not install {package}"));
        }
    }
    Ok(sdk)
}

#[derive(Default)]
pub(crate) struct AndroidUi {
    agreed: bool,
    job: Option<mpsc::Receiver<String>>,
    log: Vec<String>,
}

static STATE: std::sync::Mutex<Option<AndroidUi>> = std::sync::Mutex::new(None);

pub(super) fn panel(ui: &mut egui::Ui) {
    if let Ok(mut g) = STATE.lock() {
        let st = g.get_or_insert_with(AndroidUi::default);
        self::ui(ui, st);
    }
}

pub(super) fn ui(ui: &mut egui::Ui, st: &mut AndroidUi) {
    egui::CollapsingHeader::new("Android tools").id_salt("android_tools").show(ui, |ui| {
        let java = java_home();
        let sdk = sdk_home();
        ui.label(format!(
            "Java: {}",
            java.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "not found (install a JDK 17, such as Temurin)".into())
        ));
        ui.label(format!("Android SDK: {}", sdk.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "not found".into())));
        if let Some(rx) = &st.job {
            while let Ok(line) = rx.try_recv() {
                if let Some(path) = line.strip_prefix("DONE ") {
                    if let (false, Some(v)) = (path.is_empty(), super::export::tool_version()) {
                        match write_settings(&v, Path::new(path), java.as_deref()) {
                            Ok(f) => st.log.push(format!("Ready. The engine's settings now point at it ({})", f.display())),
                            Err(e) => st.log.push(e),
                        }
                    }
                    st.job = None;
                    break;
                }
                st.log.push(line);
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        }
        if let (Some(sdk), Some(v)) = (&sdk, super::export::tool_version()) {
            if crate::theme::btn(ui, "Use these for Android export").clicked() {
                match write_settings(&v, sdk, java.as_deref()) {
                    Ok(f) => st.log.push(format!("Written to {}", f.display())),
                    Err(e) => st.log.push(e),
                }
            }
        }
        crate::forge_ui::toggle(
            ui,
            &mut st.agreed,
            "I agree to the Android SDK licence",
            "https://developer.android.com/studio/terms. Installing accepts it for the packages Kiln installs.",
        );
        let busy = st.job.is_some();
        if ui
            .add_enabled(st.agreed && !busy && java.is_some(), egui::Button::new("Install the Android tools"))
            .on_disabled_hover_text("Needs Java and your agreement to the licence")
            .clicked()
        {
            let (tx, rx) = mpsc::channel();
            st.job = Some(rx);
            std::thread::spawn(move || match install(&tx) {
                Ok(sdk) => {
                    let _ = tx.send(format!("DONE {}", sdk.display()));
                }
                Err(e) => {
                    let _ = tx.send(e);
                    let _ = tx.send(String::from("DONE "));
                }
            });
        }
        for line in st.log.iter().rev().take(6) {
            ui.label(egui::RichText::new(line).size(11.0).color(theme::BONE3));
        }
    });
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/android_setup/tests.rs"]
mod tests;
