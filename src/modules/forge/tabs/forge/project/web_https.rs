// An HTTPS front for testing web exports on phones: installable apps, threads and the camera need HTTPS.
use rustls::{
    ServerConfig, ServerConnection,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
};
use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

fn config(certificate: &Path, key: &Path) -> Result<Arc<ServerConfig>, String> {
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(certificate)
        .map_err(|e| format!("Could not read {}: {e}", certificate.display()))?
        .collect::<Result<_, _>>()
        .map_err(|e| format!("Bad certificate in {}: {e}", certificate.display()))?;
    if chain.is_empty() {
        return Err(format!("No certificate in {}", certificate.display()));
    }
    let key = PrivateKeyDer::from_pem_file(key).map_err(|e| format!("Could not read {}: {e}", key.display()))?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let made = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(|e| format!("The certificate and key do not fit: {e}"))?;
    Ok(Arc::new(made))
}

fn idle(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted)
}

fn carry(config: Arc<ServerConfig>, mut outside: TcpStream, to: u16) -> io::Result<()> {
    let mut inside = TcpStream::connect(("127.0.0.1", to))?;
    outside.set_nonblocking(true)?;
    inside.set_nonblocking(true)?;
    let mut session = ServerConnection::new(config).map_err(io::Error::other)?;
    let mut to_inside: Vec<u8> = vec![];
    let mut buffer = [0u8; 16 << 10];
    let mut moved_at = Instant::now();
    let mut inside_open = true;
    loop {
        let mut moved = false;
        if session.wants_read() {
            match session.read_tls(&mut outside) {
                Ok(0) => return Ok(()),
                Ok(_) => {
                    session.process_new_packets().map_err(io::Error::other)?;
                    moved = true;
                }
                Err(e) if idle(&e) => {}
                Err(e) => return Err(e),
            }
        }
        match session.reader().read(&mut buffer) {
            Ok(0) => {}
            Ok(n) => {
                to_inside.extend_from_slice(&buffer[..n]);
                moved = true;
            }
            Err(e) if idle(&e) => {}
            Err(e) => return Err(e),
        }
        if !to_inside.is_empty() {
            match inside.write(&to_inside) {
                Ok(n) => {
                    to_inside.drain(..n);
                    moved = true;
                }
                Err(e) if idle(&e) => {}
                Err(e) => return Err(e),
            }
        }
        if inside_open && !session.is_handshaking() {
            match inside.read(&mut buffer) {
                Ok(0) => {
                    inside_open = false;
                    session.send_close_notify();
                }
                Ok(n) => {
                    session.writer().write_all(&buffer[..n])?;
                    moved = true;
                }
                Err(e) if idle(&e) => {}
                Err(e) => return Err(e),
            }
        }
        while session.wants_write() {
            match session.write_tls(&mut outside) {
                Ok(_) => moved = true,
                Err(e) if idle(&e) => break,
                Err(e) => return Err(e),
            }
        }
        if !inside_open && !session.wants_write() {
            return Ok(());
        }
        if moved {
            moved_at = Instant::now();
        } else {
            if moved_at.elapsed() > Duration::from_secs(600) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }
}

fn front(config: Arc<ServerConfig>, address: &str, to: u16) -> Result<u16, String> {
    let listener = TcpListener::bind(address).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let config = config.clone();
            std::thread::spawn(move || {
                let _ = carry(config, stream, to);
            });
        }
    });
    Ok(port)
}

/// An HTTPS front on `address` that forwards to a plain local port.
pub(super) fn https_front(certificate: &Path, key: &Path, address: &str, to: u16) -> Result<u16, String> {
    front(config(certificate, key)?, address, to)
}

/// A self-signed certificate for this machine (made with the openssl command once, kept in Kiln's data folder).
pub(super) fn self_signed(dir: &Path) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let (cert, key) = (dir.join("test-cert.pem"), dir.join("test-key.pem"));
    if cert.is_file() && key.is_file() {
        return Ok((cert, key));
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let status = crate::quiet_command::quiet_command("openssl")
        .args(["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "825", "-subj", "/CN=Kiln test server", "-keyout"])
        .arg(&key)
        .arg("-out")
        .arg(&cert)
        .output()
        .map_err(|_| "HTTPS testing needs the openssl command (or put test-cert.pem and test-key.pem in Kiln's data folder)".to_string())?;
    if status.status.success() && cert.is_file() { Ok((cert, key)) } else { Err("openssl could not make a certificate".into()) }
}
