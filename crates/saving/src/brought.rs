//! Makes files of what is dropped on Kiln or pasted: a picture from a web browser comes as its pixels or as a link, and every
//! module takes files.
use kiln_downloads::get::{Progress, Source, get};
use kiln_system::drops::{Dropped, files_in, name_in};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long these files are kept. A module can read one again later, as long as the work is not saved.
pub const KEPT: Duration = Duration::from_secs(7 * 24 * 3600);
/// The most bytes of a picture from the web.
const MOST: u64 = 40 << 20;
/// The longest name, in letters. Those on the web can be longer than a file's can.
const LONGEST: usize = 60;

/// Why there is no file.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    /// For the user.
    pub words: &'static str,
    /// What the system said.
    pub why: Option<String>,
}

/// What a text leads to.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    Files(Vec<PathBuf>),
    /// A picture inside the link itself.
    Picture(Vec<u8>),
    /// The address of something on the web.
    Web(String),
}

/// Reads a link to a picture: an address, a list of files, the path of a file, or a piece of a web page with a picture in it.
pub fn link(text: &str) -> Option<Link> {
    let text = picture_in(text).unwrap_or_else(|| text.trim().to_owned());
    let files: Vec<PathBuf> = files_in(&text).into_iter().filter(|file| file.exists()).collect();
    if !files.is_empty() {
        return Some(Link::Files(files));
    }
    let first = text.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('#'))?;
    if let Ok(data) = data_url::DataUrl::process(first) {
        return data.decode_to_vec().ok().map(|(bytes, _)| Link::Picture(bytes));
    }
    if first.starts_with("https://") || first.starts_with("http://") {
        return (!first.contains(char::is_whitespace)).then(|| Link::Web(first.to_owned()));
    }
    // Windows copies a path with quotes around it.
    let path = Path::new(first.trim_matches('"'));
    (path.is_absolute() && path.is_file()).then(|| Link::Files(vec![path.to_owned()]))
}

/// The address of the first picture in a piece of a web page.
fn picture_in(page: &str) -> Option<String> {
    let picture = &page[page.find("<img")?..];
    let address = picture.split_once("src=\"")?.1.split_once('"')?.0;
    Some(address.replace("&amp;", "&"))
}

/// The files that something stands for. Pixels are saved in a new folder in `folder`, and links are downloaded there. This
/// can take a while: do it beside the window.
pub fn files(dropped: Dropped, folder: &Path) -> Result<Vec<PathBuf>, Failure> {
    let refuse = |words| Err(Failure { words, why: None });
    let (bytes, name) = match dropped {
        Dropped::Files(files) => return Ok(files),
        Dropped::Picture { bytes, name } => (bytes, name),
        Dropped::Text(text) => match link(&text) {
            Some(Link::Files(files)) => return Ok(files),
            Some(Link::Picture(bytes)) => (bytes, String::new()),
            Some(Link::Web(address)) => (download(&address)?, name_in(&address)),
            None => return refuse("Kiln cannot use what was dropped. Drop a picture, or a link to one"),
        },
    };
    let Ok(kind) = image::guess_format(&bytes) else {
        return refuse("What was dropped is not a picture. On a web page, drag the picture itself, not its link");
    };
    let name = Path::new(&name).file_stem().map(|name| name.to_string_lossy()).unwrap_or_default();
    let name: String = name.chars().take(LONGEST).collect();
    let name = kiln_base::text::file_name(&name, "Dropped picture");
    let ending = kind.extensions_str().first().copied().unwrap_or("png");
    let words = "The dropped picture could not be saved. Save it from the browser, then drop the file";
    save(folder, &format!("{name}.{ending}"), &bytes).map(|file| vec![file]).map_err(|e| Failure { words, why: Some(e.to_string()) })
}

/// Saves a file in a new folder, so that two of the same name never meet.
fn save(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let file = tempfile::Builder::new().prefix("").tempdir_in(folder)?.keep().join(name);
    fs::write(&file, bytes)?;
    Ok(file)
}

/// Gets what is at this address.
fn download(address: &str) -> Result<Vec<u8>, Failure> {
    let words = "The dropped picture could not be downloaded. Save it from the browser, then drop the file";
    let why = |e: &dyn ToString| Failure { words, why: Some(e.to_string()) };
    let folder = tempfile::tempdir().map_err(|e| why(&e))?;
    let file = folder.path().join("picture");
    // Nearly every site has the safe address too, and Kiln takes no file over the other.
    let url = address.strip_prefix("http://").map_or_else(|| address.to_owned(), |rest| format!("https://{rest}"));
    get(&Source { url, sha256: None, most: MOST }, &file, &Progress::default()).map_err(|e| why(&e))?;
    fs::read(file).map_err(|e| why(&e))
}

/// The folder for it in the cache. Kiln cannot make it again: only [`tidy`] deletes there.
pub const FOLDER: &str = "dropped";

/// Deletes what was saved in `folder` longer ago than `kept`.
pub fn tidy(folder: &Path, kept: Duration) {
    let Ok(folders) = fs::read_dir(folder) else { return };
    for one in folders.flatten().map(|entry| entry.path()) {
        if kiln_base::files::written_at(&one).and_then(|at| at.elapsed().ok()).is_some_and(|age| age > kept) {
            // Another program can still use it: next time, then.
            let _ = fs::remove_dir_all(&one);
        }
    }
}
