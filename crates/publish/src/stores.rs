//! Sends builds to itch.io and Steam, with the programs that these two make for it.

use std::fs;
use std::path::{Path, PathBuf};

use kiln_base::files::slashed;
use kiln_game::{Error, Result};
use kiln_system::programs::{quiet_command, run};

use crate::build::{MARK, Preset};

/// The name that itch.io uses for a platform, which also tells its app where a build runs.
pub fn itch_channel(preset: &Preset) -> String {
    match preset.platform.as_str() {
        "Windows Desktop" => "windows".into(),
        "Linux" | "Linux/X11" => "linux".into(),
        "macOS" => "osx".into(),
        "Web" => "html5".into(),
        "Android" => "android".into(),
        _ => preset.folder_name(),
    }
}

/// Where a build goes on itch.io.
#[derive(Clone, Debug, PartialEq)]
pub struct ItchPage {
    /// The page of the game: `user/game`.
    pub game: String,
    pub channel: String,
    pub version: String,
}

/// Sends the folder of a build to itch.io. `butler` is the program of itch.io, and `key` the key of the user, which the
/// program gets in a way that other programs cannot see.
pub fn send_to_itch(butler: &Path, build: &Path, page: &ItchPage, key: &str, log: impl FnMut(String)) -> Result<()> {
    let is_page = page.game.trim().split_once('/').is_some_and(|(user, game)| !user.is_empty() && !game.is_empty());
    if !is_page || page.game.trim().starts_with('-') {
        return Err(Error::Failed("Set the itch.io page first, like user/game".into()));
    }
    if key.trim().is_empty() {
        return Err(Error::Failed("Add your itch.io key first".into()));
    }
    let mut command = quiet_command(butler);
    command.env("BUTLER_API_KEY", key.trim()).arg("push").arg(build).arg(format!("{}:{}", page.game.trim(), page.channel));
    Ok(run(command.args(["--userversion", &page.version, "--ignore", MARK]), log)?)
}

/// A build and the id of the Steam depot that it goes to.
#[derive(Clone, Debug, PartialEq)]
pub struct Depot {
    pub build: PathBuf,
    pub id: String,
}

/// Writes the files that tell Steam's program what to send, and gives the one to run. All depots go as one upload. The
/// files go to `folder`, with the ids in their names. Their form: https://partner.steamgames.com/doc/sdk/uploading
pub fn write_steam_files(folder: &Path, app: &str, depots: &[Depot], about: &str) -> Result<PathBuf> {
    let app = steam_id(app)?;
    let ids = depots.iter().map(|depot| steam_id(&depot.id)).collect::<Result<Vec<_>>>()?;
    if ids.is_empty() {
        return Err(Error::Failed("There is no build to send".into()));
    }
    if let Some((_, twice)) = ids.iter().enumerate().find(|(at, id)| ids[..*at].contains(id)) {
        return Err(Error::Failed(format!("Two builds have the depot id {twice}. Each needs its own")));
    }
    fs::create_dir_all(folder).map_err(Error::about(folder))?;
    let write = |name: String, text: String| {
        let file = folder.join(name);
        fs::write(&file, text).map_err(Error::about(&file)).map(|()| file)
    };
    let mut list = String::new();
    for (depot, id) in depots.iter().zip(&ids) {
        let build = std::path::absolute(&depot.build).map_err(Error::about(&depot.build))?;
        let build = quoted(&slashed(&build));
        let files = "\t\"FileMapping\"\n\t{\n\t\t\"LocalPath\" \"*\"\n\t\t\"DepotPath\" \".\"\n\t\t\"recursive\" \"1\"\n\t}\n";
        let text =
            format!("\"DepotBuild\"\n{{\n\t\"DepotID\" \"{id}\"\n\t\"ContentRoot\" {build}\n{files}\t\"FileExclusion\" \"{MARK}\"\n}}\n");
        write(format!("depot_build_{id}.vdf"), text)?;
        list += &format!("\t\t\"{id}\" \"depot_build_{id}.vdf\"\n");
    }
    let output = quoted(&slashed(&std::path::absolute(folder.join("output"))?));
    let about = quoted(about);
    let text = format!(
        "\"AppBuild\"\n{{\n\t\"AppID\" \"{app}\"\n\t\"Desc\" {about}\n\t\"BuildOutput\" {output}\n\t\"Depots\"\n\t{{\n{list}\t}}\n}}\n"
    );
    write(format!("app_build_{app}_{}.vdf", ids.join("_")), text)
}

/// Sends what `write_steam_files` prepared. `steamcmd` is Steam's program, where `user` signed in before.
pub fn send_to_steam(steamcmd: &Path, files: &Path, user: &str, log: impl FnMut(String)) -> Result<()> {
    let user = user.trim();
    if user.is_empty() || user.starts_with(['+', '-']) {
        return Err(Error::Failed("Enter the name of your Steam build account".into()));
    }
    Ok(run(quiet_command(steamcmd).args(["+login", user, "+run_app_build"]).arg(files).arg("+quit"), log)?)
}

/// An id of Steam, which is a number. It becomes part of a file name too.
fn steam_id(id: &str) -> Result<&str> {
    let id = id.trim();
    let is_id = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
    if is_id { Ok(id) } else { Err(Error::Failed("Fill in the Steam app id and depot id first. Both are numbers".into())) }
}

/// A text in Steam's files, which have no way to write a quote inside one.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "'").replace(['\n', '\r'], " "))
}
