use std::path::{Path, PathBuf};

pub const SHORTCUT: &str = "Kiln.lnk";
const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kiln";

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
pub fn places(local_app_data: &Path, app_data: &Path, profile: &Path) -> Places {
    let folder = local_app_data.join("Programs").join("Kiln");
    Places {
        program: folder.join("kiln.exe"),
        menu: app_data.join("Microsoft").join("Windows").join("Start Menu").join("Programs").join(SHORTCUT),
        desktop: profile.join("Desktop").join(SHORTCUT),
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
pub fn registry_values(p: &Places, version: &str, bytes: u64) -> Vec<[String; 3]> {
    let text = |name: &str, value: String| [name.to_string(), "REG_SZ".to_string(), value];
    vec![
        text("DisplayName", "Kiln".into()),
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

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let mut c = std::process::Command::new(program);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("{program} failed: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}
pub fn special_folder(kind: &str) -> Option<PathBuf> {
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("[Environment]::GetFolderPath('{kind}')")]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then(|| PathBuf::from(text))
}
fn here() -> Result<Places, String> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).ok_or(format!("Windows did not say where {n} is"));
    let mut p = places(&var("LOCALAPPDATA")?, &var("APPDATA")?, &var("USERPROFILE")?);
    if let Some(desktop) = special_folder("Desktop") {
        p.desktop = desktop.join(SHORTCUT);
    }
    if let Some(menu) = special_folder("Programs") {
        p.menu = menu.join(SHORTCUT);
    }
    Ok(p)
}

pub fn install(version: &str) -> Result<PathBuf, String> {
    let p = here()?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&p.folder).map_err(|e| format!("Could not make {}: {e}", p.folder.display()))?;
    if me != p.program {
        std::fs::copy(&me, &p.program).map_err(|e| format!("Could not copy Kiln: {e}. Close Kiln if it is running and try again"))?;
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
        return Err(format!("Kiln was copied to {}, but no shortcut could be made.\n\n{}", p.program.display(), missed.join("\n")));
    }
    let bytes = std::fs::metadata(&p.program).map(|m| m.len()).unwrap_or(0);
    for [name, kind, value] in registry_values(&p, version, bytes) {
        run("reg", &["add", KEY, "/v", &name, "/t", &kind, "/d", &value, "/f"])?;
    }
    Ok(p.program)
}
pub fn uninstall() -> Result<(), String> {
    let p = here()?;
    for link in [&p.menu, &p.desktop] {
        let _ = std::fs::remove_file(link);
    }
    let _ = run("reg", &["delete", KEY, "/f"]);
    let command = format!("ping 127.0.0.1 -n 3 >nul & del /f /q \"{}\" & rmdir \"{}\"", p.program.display(), p.folder.display());
    std::process::Command::new("cmd").args(["/C", &command]).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn handle(what: Asked, version: &str) -> bool {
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
                "Install Kiln",
                &format!(
                    "Install Kiln {version} for you only?\n\nIt goes in your user folder, with Start menu and desktop shortcuts. No administrator rights are needed. To run it without installing, download the portable file instead."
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
                                "Kiln is installed, but the Blender helper scripts could not be downloaded. Only the Blender features need them. Run setup again when you are online.\n\n{e}"
                            ),
                        );
                    }
                    if confirm("Kiln is installed", "Open Kiln now?") {
                        let _ = std::process::Command::new(program).spawn();
                    }
                }
                Err(e) => say("Kiln could not be installed", &e),
            }
            true
        }
        Asked::Uninstall => {
            if confirm("Remove Kiln", "Remove the Kiln program and its shortcuts?\n\nYour projects, documents and settings are kept.") {
                match uninstall() {
                    Ok(()) => say("Kiln is removed", "Your files were not touched."),
                    Err(e) => say("Kiln could not be removed", &e),
                }
            }
            true
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/platform/winsetup/tests.rs"]
mod tests;
