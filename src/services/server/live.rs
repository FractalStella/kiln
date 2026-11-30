use super::State;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{Arc, mpsc},
    time::Duration,
};

const BIGGEST_MESSAGE: usize = 64 << 10;

pub(super) fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut message = data.to_vec();
    let bits = (data.len() as u64) * 8;
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bits.to_be_bytes());
    for block in message.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = next;
        }
        for (slot, value) in h.iter_mut().zip([a, b, c, d, e]) {
            *slot = slot.wrapping_add(value);
        }
    }
    let mut out = [0u8; 20];
    for (i, value) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&value.to_be_bytes());
    }
    out
}

pub(super) fn base64(data: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for part in data.chunks(3) {
        let n = (part[0] as u32) << 16 | (*part.get(1).unwrap_or(&0) as u32) << 8 | *part.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= part.len() {
                out.push(SET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub(super) fn accept_key(key: &str) -> String {
    base64(&sha1(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key.trim()).as_bytes()))
}

pub(super) fn frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | opcode];
    match payload.len() {
        n if n < 126 => out.push(n as u8),
        n if n <= u16::MAX as usize => {
            out.push(126);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            out.push(127);
            out.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    out.extend_from_slice(payload);
    out
}

pub(super) fn read_frame(stream: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head)?;
    let (opcode, masked) = (head[0] & 0x0f, head[1] & 0x80 != 0);
    let mut length = (head[1] & 0x7f) as usize;
    if length == 126 {
        let mut more = [0u8; 2];
        stream.read_exact(&mut more)?;
        length = u16::from_be_bytes(more) as usize;
    } else if length == 127 {
        let mut more = [0u8; 8];
        stream.read_exact(&mut more)?;
        length = u64::from_be_bytes(more) as usize;
    }
    if !masked || length > BIGGEST_MESSAGE || head[0] & 0x80 == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unsupported frame"));
    }
    let mut mask = [0u8; 4];
    stream.read_exact(&mut mask)?;
    let mut payload = vec![0u8; length];
    stream.read_exact(&mut payload)?;
    for (i, byte) in payload.iter_mut().enumerate() {
        *byte ^= mask[i % 4];
    }
    Ok((opcode, payload))
}

pub(super) fn post(st: &State, room_id: &str, from: &str, data: Value) -> Option<u64> {
    let mut rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner());
    let room = rooms.get_mut(room_id)?;
    room.last = std::time::Instant::now();
    let seq = room.next;
    room.next += 1;
    let text = json!({"seq": seq, "from": from, "data": data}).to_string();
    room.msgs.push((seq, from.to_string(), data));
    if room.msgs.len() > 500 {
        room.msgs.remove(0);
    }
    room.listeners.retain(|listener| listener.send(text.clone()).is_ok());
    Some(seq)
}

fn request(stream: &mut TcpStream) -> io::Result<(String, String)> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 8192 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "request too long"));
        }
        stream.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head).into_owned();
    let path = text.split_whitespace().nth(1).unwrap_or("").to_string();
    let key = text
        .lines()
        .find_map(|line| {
            line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("sec-websocket-key")).map(|(_, v)| v.trim().to_string())
        })
        .unwrap_or_default();
    Ok((path, key))
}

fn refuse(stream: &mut TcpStream, status: &str) {
    let _ = stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
}

fn serve_one(st: Arc<State>, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let (path, key) = request(&mut stream)?;
    let (route, query) = path.split_once('?').unwrap_or((path.as_str(), ""));
    let room_id = route.trim_matches('/').strip_prefix("rooms/").unwrap_or("").to_string();
    let token = query.split('&').find_map(|kv| kv.strip_prefix("token=")).unwrap_or("").to_string();
    let Some(user) = super::user_of_token(&st, &token) else {
        refuse(&mut stream, "401 Unauthorized");
        return Ok(());
    };
    let (sender, receiver) = mpsc::channel::<String>();
    {
        let mut rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner());
        match rooms.get_mut(&room_id) {
            Some(room) if room.members.contains(&user) && !key.is_empty() => room.listeners.push(sender.clone()),
            _ => {
                drop(rooms);
                refuse(&mut stream, "403 Forbidden");
                return Ok(());
            }
        }
    }
    stream.write_all(
        format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            accept_key(&key)
        )
        .as_bytes(),
    )?;
    stream.set_read_timeout(Some(Duration::from_secs(600)))?;
    let mut writer = stream.try_clone()?;
    let (control, controls) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        loop {
            while let Ok(bytes) = controls.try_recv() {
                if writer.write_all(&bytes).is_err() {
                    return;
                }
            }
            match receiver.recv_timeout(Duration::from_millis(20)) {
                Ok(text) => {
                    if writer.write_all(&frame(1, text.as_bytes())).is_err() {
                        return;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    drop(sender);
    loop {
        let (opcode, payload) = read_frame(&mut stream)?;
        match opcode {
            1 => {
                let still_in = st.rooms.lock().unwrap_or_else(|e| e.into_inner()).get(&room_id).is_some_and(|r| r.members.contains(&user));
                if !still_in {
                    break;
                }
                let Ok(data) = serde_json::from_slice::<Value>(&payload) else { continue };
                post(&st, &room_id, &user, data);
            }
            8 => break,
            9 => {
                let _ = control.send(frame(10, &payload));
            }
            _ => {}
        }
    }
    let _ = control.send(frame(8, &[]));
    Ok(())
}

pub(super) fn listen(st: Arc<State>, address: SocketAddr) -> io::Result<u16> {
    let listener = TcpListener::bind(address)?;
    let port = listener.local_addr()?.port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let st = st.clone();
            std::thread::spawn(move || {
                let _ = serve_one(st, stream);
            });
        }
    });
    Ok(port)
}
