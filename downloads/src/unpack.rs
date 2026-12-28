//! Unpacks archives.

use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

use flate2::read::GzDecoder;
use lzma_rust2::XzReader;

use crate::get::{Error, Result};

/// Unpacks a `.zip`, `.tar.gz` or `.tar.xz` into a folder. What it is comes from its first bytes, not from its name. A
/// file that would land outside the folder is an error.
pub fn unpack(archive: &Path, into: &Path) -> Result<()> {
    std::fs::create_dir_all(into)?;
    let bad = |e: &dyn std::fmt::Display| Error::Failed(format!("The archive cannot be unpacked ({e})"));
    let mut file = BufReader::new(File::open(archive)?);
    let mut start = [0; 6];
    let _ = file.read(&mut start)?;
    file.rewind()?;
    match start {
        [b'P', b'K', ..] => zip::ZipArchive::new(file).and_then(|mut zip| zip.extract(into)).map_err(|e| bad(&e)),
        [0x1f, 0x8b, ..] => tar(GzDecoder::new(file), into).map_err(|e| bad(&e)),
        [0xfd, b'7', b'z', b'X', b'Z', 0] => tar(XzReader::new(file, true), into).map_err(|e| bad(&e)),
        _ => Err(bad(&"it is not a zip or tar file")),
    }
}

/// Unpacks a tar file. `Archive::unpack` skips a file that leaves the folder without a word; this one says so.
fn tar(tar: impl Read, into: &Path) -> std::io::Result<()> {
    for entry in tar::Archive::new(tar).entries()? {
        let mut entry = entry?;
        if !entry.unpack_in(into)? {
            return Err(std::io::Error::other(format!("{} is outside its folder", entry.path()?.display())));
        }
    }
    Ok(())
}
