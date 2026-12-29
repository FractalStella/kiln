//! A small web server for the tests.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

/// Answers every request with these bytes, and gives the address.
pub fn serve(bytes: Vec<u8>) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", server.local_addr().unwrap());
    thread::spawn(move || {
        for client in server.incoming() {
            let mut client = client.unwrap();
            let asked = BufReader::new(client.try_clone().unwrap());
            let _ = asked.lines().map_while(Result::ok).find(|line| line.is_empty());
            let _ = write!(client, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
            let _ = client.write_all(&bytes);
        }
    });
    address
}
