//! What several tests use: a small web server, and archives.
#![allow(dead_code)] // Each test file uses its own part of it.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::time::Duration;

use sha2::{Digest, Sha256};

/// Answers every request with these bytes, and gives the address. A `slow` one sends half, then nothing for a while.
pub fn serve(bytes: Vec<u8>, slow: bool) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/file", server.local_addr().unwrap());
    thread::spawn(move || {
        for client in server.incoming() {
            let (mut client, bytes) = (client.unwrap(), bytes.clone());
            thread::spawn(move || {
                let asked = BufReader::new(client.try_clone().unwrap());
                let _ = asked.lines().map_while(Result::ok).find(|line| line.is_empty());
                let _ = write!(client, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
                let half = if slow { bytes.len() / 2 } else { bytes.len() };
                let _ = client.write_all(&bytes[..half]);
                if slow {
                    thread::sleep(Duration::from_secs(30));
                }
            });
        }
    });
    address
}

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// A zip that holds these files.
pub fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, text) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default().unix_permissions(0o755)).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A tar that holds one file. The name is written as it is, even when it leaves the folder.
pub fn tar(name: &str, text: &str) -> Vec<u8> {
    let mut header = tar::Header::new_gnu();
    header.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name.as_bytes());
    header.set_size(text.len() as u64);
    header.set_mode(0o755);
    header.set_cksum();
    let mut tar = tar::Builder::new(vec![]);
    tar.append(&header, text.as_bytes()).unwrap();
    tar.into_inner().unwrap()
}

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut gzip = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    gzip.write_all(bytes).unwrap();
    gzip.finish().unwrap()
}
