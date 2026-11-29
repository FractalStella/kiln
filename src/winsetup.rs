use std::path::{Path, PathBuf};

pub const SHORTCUT: &str = "Kiln.lnk";
const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Kiln";

#[derive(Debug, Clone, Copy, PartialEq)] pub enum Asked { Run, Install, Uninstall }

pub fn asked(exe: &Path, args: &[String]) -> Asked {
    if args.iter().any(|a| a == "--uninstall") { return Asked::Uninstall; }
    if args.iter().any(|a| a == "--install") { return Asked::Install; }
    let name = exe.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if args.len() <= 1 && name.contains("setup") { Asked::Install } else { Asked::Run }
}

#[derive(Debug, Clone, PartialEq)] pub struct Places { pub folder: PathBuf, pub program: PathBuf, pub menu: PathBuf, pub desktop: PathBuf }
pub fn places(local_app_data: &Path, app_data: &Path, profile: &Path) -> Places {
    let folder = local_app_data.join("Programs").join("Kiln");
    Places { program: folder.join("kiln.exe"), menu: app_data.join("Microsoft").join("Windows").join("Start Menu").join("Programs").join(SHORTCUT), desktop: profile.join("Desktop").join(SHORTCUT), folder }
}

pub fn quoted(text: &str) -> String { format!("'{}'", text.replace('\'', "''")) }
pub fn shortcut_script(link: &Path, target: &Path) -> String {
    format!("$s=(New-Object -ComObject WScript.Shell).CreateShortcut({}); $s.TargetPath={}; $s.WorkingDirectory={}; $s.Save()", quoted(&link.display().to_string()), quoted(&target.display().to_string()), quoted(&target.parent().map(|p| p.display().to_string()).unwrap_or_default()))
}
pub fn registry_values(p: &Places, version: &str, bytes: u64) -> Vec<[String; 3]> {
    let text = |name: &str, value: String| [name.to_string(), "REG_SZ".to_string(), value];
    vec![text("DisplayName", "Kiln".into()), text("DisplayVersion", version.into()), text("Publisher", "Fractal".into()), text("DisplayIcon", p.program.display().to_string()), text("InstallLocation", p.folder.display().to_string()),
        text("UninstallString", format!("\"{}\" --uninstall", p.program.display())), ["EstimatedSize".into(), "REG_DWORD".into(), (bytes / 1024).to_string()], ["NoModify".into(), "REG_DWORD".into(), "1".into()], ["NoRepair".into(), "REG_DWORD".into(), "1".into()]]
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let mut c = std::process::Command::new(program); c.args(args);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    let out = c.output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(format!("{program} failed: {}", String::from_utf8_lossy(&out.stderr).trim())) }
}
fn here() -> Result<Places, String> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).ok_or(format!("Windows did not say where {n} is"));
    Ok(places(&var("LOCALAPPDATA")?, &var("APPDATA")?, &var("USERPROFILE")?))
}

pub fn install(version: &str) -> Result<PathBuf, String> {
    let p = here()?; let me = std::env::current_exe().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&p.folder).map_err(|e| format!("Could not make {}: {e}", p.folder.display()))?;
    if me != p.program { std::fs::copy(&me, &p.program).map_err(|e| format!("Could not copy Kiln: {e}. Close Kiln if it is running and try again"))?; }
    for link in [&p.menu, &p.desktop] { run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &shortcut_script(link, &p.program)])?; }
    let bytes = std::fs::metadata(&p.program).map(|m| m.len()).unwrap_or(0);
    for [name, kind, value] in registry_values(&p, version, bytes) { run("reg", &["add", KEY, "/v", &name, "/t", &kind, "/d", &value, "/f"])?; }
    Ok(p.program)
}
pub fn uninstall() -> Result<(), String> {
    let p = here()?;
    for link in [&p.menu, &p.desktop] { let _ = std::fs::remove_file(link); }
    let _ = run("reg", &["delete", KEY, "/f"]);
    let command = format!("ping 127.0.0.1 -n 3 >nul & del /f /q \"{}\" & rmdir \"{}\"", p.program.display(), p.folder.display());
    std::process::Command::new("cmd").args(["/C", &command]).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn handle(what: Asked, version: &str) -> bool {
    let say = |title: &str, text: &str| { rfd::MessageDialog::new().set_title(title).set_description(text).set_buttons(rfd::MessageButtons::Ok).show(); };
    let confirm = |title: &str, text: &str| rfd::MessageDialog::new().set_title(title).set_description(text).set_buttons(rfd::MessageButtons::YesNo).show() == rfd::MessageDialogResult::Yes;
    match what {
        Asked::Run => false,
        Asked::Install => {
            if !confirm("Install Kiln", &format!("Install Kiln {version} for you only?\n\nIt goes in your user folder, with Start menu and desktop shortcuts. No administrator rights are needed. To run it without installing, download the portable file instead.")) { return true; }
            match install(version) { Ok(program) => { if confirm("Kiln is installed", "Open Kiln now?") { let _ = std::process::Command::new(program).spawn(); } } Err(e) => say("Kiln could not be installed", &e) }
            true
        }
        Asked::Uninstall => {
            if confirm("Remove Kiln", "Remove the Kiln program and its shortcuts?\n\nYour projects, documents and settings are kept.") { match uninstall() { Ok(()) => say("Kiln is removed", "Your files were not touched."), Err(e) => say("Kiln could not be removed", &e) } }
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_a_setup_file_or_a_clear_request_installs() {
        let a = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(asked(Path::new("/x/kiln-0.27-setup-x86_64.exe"), &a(&["k"])), Asked::Install);
        assert_eq!(asked(Path::new("/x/kiln-windows-x86_64.exe"), &a(&["k"])), Asked::Run);
        assert_eq!(asked(Path::new("/x/Kiln-Setup.exe"), &a(&["k", "game.kboard"])), Asked::Run, "opening a file never installs");
        assert_eq!(asked(Path::new("/x/kiln.exe"), &a(&["k", "--uninstall"])), Asked::Uninstall); assert_eq!(asked(Path::new("/x/kiln.exe"), &a(&["k", "--install"])), Asked::Install);
    }
    #[test] fn everything_stays_in_the_user_folder_and_paths_are_quoted_safely() {
        let p = places(Path::new("/u/Local"), Path::new("/u/Roaming"), Path::new("/u"));
        assert!(p.program.starts_with("/u/Local") && p.menu.starts_with("/u/Roaming") && p.desktop.starts_with("/u"));
        let s = shortcut_script(Path::new("/u/it's/Kiln.lnk"), &p.program); assert!(s.contains("it''s"), "{s}");
        let v = registry_values(&p, "1.2.3", 2048 * 1024); assert!(v.iter().any(|x| x[0] == "UninstallString" && x[2].ends_with("--uninstall"))); assert!(v.iter().any(|x| x[0] == "EstimatedSize" && x[2] == "2048"));
        assert!(KEY.starts_with("HKCU"), "never needs administrator rights");
    }
}
