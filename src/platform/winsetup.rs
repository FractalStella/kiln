use anyhow::Context as _;
use std::path::{Path, PathBuf};

// A test build installs as "Kiln Beta" (update::app_name): its own folder, shortcuts and uninstall entry, next to Kiln.
fn shortcut(name: &str) -> String {
    format!("{name}.lnk")
}
fn key(name: &str) -> String {
    format!(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}")
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Asked {
    Run,
    Install,
    Uninstall,
}

pub fn asked(exe: &Path, args: &[String]) -> Asked {
    if args.iter().any(|a| a == "--uninstall") {
        return Asked::Uninstall;
    }
    if args.iter().any(|a| a == "--install") {
        return Asked::Install;
    }
    let name = exe.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if args.len() <= 1 && name.contains("setup") { Asked::Install } else { Asked::Run }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Places {
    pub folder: PathBuf,
    pub program: PathBuf,
    pub menu: PathBuf,
    pub desktop: PathBuf,
}
pub fn places(local_app_data: &Path, app_data: &Path, profile: &Path, name: &str) -> Places {
    let folder = local_app_data.join("Programs").join(name);
    Places {
        program: folder.join("kiln.exe"),
        menu: app_data.join("Microsoft").join("Windows").join("Start Menu").join("Programs").join(shortcut(name)),
        desktop: profile.join("Desktop").join(shortcut(name)),
        folder,
    }
}

pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}
pub fn shortcut_script(link: &Path, target: &Path) -> String {
    format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut({}); $s.TargetPath={}; $s.WorkingDirectory={}; $s.Save()",
        quoted(&link.display().to_string()),
        quoted(&target.display().to_string()),
        quoted(&target.parent().map(|p| p.display().to_string()).unwrap_or_default())
    )
}
pub fn registry_values(p: &Places, name: &str, version: &str, bytes: u64) -> Vec<[String; 3]> {
    let text = |field: &str, value: String| [field.to_string(), "REG_SZ".to_string(), value];
    vec![
        text("DisplayName", name.into()),
        text("DisplayVersion", version.into()),
        text("Publisher", "Fractal".into()),
        text("DisplayIcon", p.program.display().to_string()),
        text("InstallLocation", p.folder.display().to_string()),
        text("UninstallString", format!("\"{}\" --uninstall", p.program.display())),
        ["EstimatedSize".into(), "REG_DWORD".into(), (bytes / 1024).to_string()],
        ["NoModify".into(), "REG_DWORD".into(), "1".into()],
        ["NoRepair".into(), "REG_DWORD".into(), "1".into()],
    ]
}

fn run(program: &str, args: &[&str]) -> anyhow::Result<()> {
    let mut c = crate::quiet_command::quiet_command(program);
    c.args(args);
    let out = c.output().map_err(|e| anyhow::anyhow!("{program}: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(anyhow::anyhow!("{program} failed: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}
pub fn special_folder(kind: &str) -> Option<PathBuf> {
    let mut c = crate::quiet_command::quiet_command("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("[Environment]::GetFolderPath('{kind}')")]);
    let out = c.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then(|| PathBuf::from(text))
}
fn here() -> anyhow::Result<Places> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).with_context(|| format!("Windows did not say where {n} is"));
    let name = crate::update::app_name();
    let mut p = places(&var("LOCALAPPDATA")?, &var("APPDATA")?, &var("USERPROFILE")?, name);
    if let Some(desktop) = special_folder("Desktop") {
        p.desktop = desktop.join(shortcut(name));
    }
    if let Some(menu) = special_folder("Programs") {
        p.menu = menu.join(shortcut(name));
    }
    Ok(p)
}

pub fn install(version: &str) -> anyhow::Result<PathBuf> {
    let p = here()?;
    let me = std::env::current_exe()?;
    std::fs::create_dir_all(&p.folder).map_err(|e| anyhow::anyhow!("Could not make {}: {e}", p.folder.display()))?;
    if me != p.program {
        std::fs::copy(&me, &p.program)
            .map_err(|e| anyhow::anyhow!("Could not copy Kiln: {e}. Close Kiln if it is running and try again"))?;
    }
    let mut missed: Vec<String> = Vec::new();
    for link in [&p.menu, &p.desktop] {
        if let Some(parent) = link.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &shortcut_script(link, &p.program)]) {
            missed.push(format!("{}: {e}", link.display()));
        }
    }
    if missed.len() == 2 {
        return Err(anyhow::anyhow!("Kiln was copied to {}, but no shortcut could be made.\n\n{}", p.program.display(), missed.join("\n")));
    }
    let bytes = std::fs::metadata(&p.program).map(|m| m.len()).unwrap_or(0);
    let app = crate::update::app_name();
    for [name, kind, value] in registry_values(&p, app, version, bytes) {
        run("reg", &["add", &key(app), "/v", &name, "/t", &kind, "/d", &value, "/f"])?;
    }
    Ok(p.program)
}
pub fn uninstall() -> anyhow::Result<()> {
    let p = here()?;
    for link in [&p.menu, &p.desktop] {
        let _ = std::fs::remove_file(link);
    }
    let _ = run("reg", &["delete", &key(crate::update::app_name()), "/f"]);
    let command = format!("ping 127.0.0.1 -n 3 >nul & del /f /q \"{}\" & rmdir \"{}\"", p.program.display(), p.folder.display());
    crate::quiet_command::quiet_command("cmd").args(["/C", &command]).spawn()?;
    Ok(())
}

pub fn handle(what: Asked, version: &str) -> bool {
    let app = crate::update::app_name();
    let say = |title: &str, text: &str| {
        rfd::MessageDialog::new().set_title(title).set_description(text).set_buttons(rfd::MessageButtons::Ok).show();
    };
    let confirm = |title: &str, text: &str| {
        rfd::MessageDialog::new().set_title(title).set_description(text).set_buttons(rfd::MessageButtons::YesNo).show()
            == rfd::MessageDialogResult::Yes
    };
    match what {
        Asked::Run => false,
        Asked::Install => {
            if !confirm(
                &format!("Install {app}"),
                &format!(
                    "Install {app} {version} for you only?\n\nIt goes in your user folder, with Start menu and desktop shortcuts. No administrator rights are needed. To run it without installing, download the portable file instead."
                ),
            ) {
                return true;
            }
            match install(version) {
                Ok(program) => {
                    if let Err(e) = crate::platform::blender::scripts::fetch(&crate::platform::blender::scripts::url_for(version)) {
                        say(
                            "One extra part is missing",
                            &format!(
                                "{app} is installed, but the Blender helper scripts could not be downloaded. Only the Blender features need them. Run setup again when you are online.\n\n{e}"
                            ),
                        );
                    }
                    if confirm(&format!("{app} is installed"), &format!("Open {app} now?")) {
                        let _ = crate::quiet_command::quiet_command(program).spawn();
                    }
                }
                Err(e) => say(&format!("{app} could not be installed"), &format!("{:#}", e)),
            }
            true
        }
        Asked::Uninstall => {
            if confirm(
                &format!("Remove {app}"),
                &format!("Remove the {app} program and its shortcuts?\n\nYour projects, documents and settings are kept."),
            ) {
                match uninstall() {
                    Ok(()) => say(&format!("{app} is removed"), "Your files were not touched."),
                    Err(e) => say(&format!("{app} could not be removed"), &format!("{:#}", e)),
                }
            }
            true
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/platform/winsetup/tests.rs"]
mod tests;
