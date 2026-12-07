//! Kiln server: accounts, cloud saves and rooms with message relay, over plain HTTP + JSON. Self-hosted: `kiln-native --serve`.
use argon2::{Algorithm, Argon2, Params, Version};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::Read,
    path::Path,
    sync::{Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server};

mod live;
mod tls;

const MAX_BODY: usize = 4 << 20;
const MAX_SLOTS: i64 = 64;
const TOKEN_DAYS: i64 = 30;

struct Room {
    name: String,
    max: usize,
    members: Vec<String>,
    msgs: Vec<(u64, String, Value)>,
    next: u64,
    last: Instant,
    listeners: Vec<std::sync::mpsc::Sender<String>>,
}
struct State {
    db: Mutex<Connection>,
    rooms: Mutex<HashMap<String, Room>>,
    reports: std::path::PathBuf,
    data: std::path::PathBuf,
    buckets: Mutex<HashMap<String, (f64, Instant)>>,
}

/// Token bucket per key: `rate` requests a second on average, bursts up to `burst`. False when the caller must wait.
fn allow(st: &State, key: &str, rate: f64, burst: f64) -> bool {
    let mut b = st.buckets.lock().unwrap_or_else(|e| e.into_inner());
    if b.len() > 50_000 {
        b.retain(|_, v| v.1.elapsed() < Duration::from_secs(600));
    }
    let entry = b.entry(key.to_string()).or_insert((burst, Instant::now()));
    let refill = entry.1.elapsed().as_secs_f64() * rate;
    entry.0 = (entry.0 + refill).min(burst);
    entry.1 = Instant::now();
    if entry.0 >= 1.0 {
        entry.0 -= 1.0;
        true
    } else {
        false
    }
}

/// Score rules from boards.json in the data folder: {"board": {"min": 0, "max": 99999, "every_seconds": 5, "jump": 10}}.
fn score_problem(rules: &Value, board: &str, score: f64, previous: Option<f64>, seconds_since: Option<i64>) -> Option<(bool, String)> {
    let r = rules.get(board).or_else(|| rules.get("*"))?;
    if let Some(min) = r["min"].as_f64().filter(|m| score < *m) {
        return Some((true, format!("score below the minimum {min}")));
    }
    if let Some(max) = r["max"].as_f64().filter(|m| score > *m) {
        return Some((true, format!("score above the maximum {max}")));
    }
    if let (Some(every), Some(since)) = (r["every_seconds"].as_i64(), seconds_since) {
        if since < every {
            return Some((true, format!("scores for this board at most every {every} s")));
        }
    }
    if let (Some(jump), Some(prev)) = (r["jump"].as_f64(), previous) {
        if prev > 0.0 && score > prev * jump {
            return Some((false, format!("jumped from {prev} to {score}")));
        }
    }
    None
}

fn save_rooms(st: &State, rooms: &HashMap<String, Room>) {
    let list: Vec<Value> = rooms
        .iter()
        .map(|(id, r)| {
            let tail = r.msgs.len().saturating_sub(50);
            json!({"id": id, "name": r.name, "max": r.max, "members": r.members, "next": r.next,
                "msgs": r.msgs[tail..].iter().map(|m| json!([m.0, m.1, m.2])).collect::<Vec<_>>()})
        })
        .collect();
    let _ = std::fs::write(st.data.join("rooms.json"), Value::Array(list).to_string());
}

fn load_rooms(data: &Path) -> HashMap<String, Room> {
    let list: Value =
        std::fs::read_to_string(data.join("rooms.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    let mut out = HashMap::new();
    for r in list.as_array().into_iter().flatten() {
        let Some(id) = r["id"].as_str() else { continue };
        let msgs = r["msgs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| Some((m[0].as_u64()?, m[1].as_str()?.to_string(), m[2].clone())))
            .collect();
        out.insert(
            id.to_string(),
            Room {
                name: r["name"].as_str().unwrap_or("room").into(),
                max: r["max"].as_u64().unwrap_or(4) as usize,
                members: r["members"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(String::from)).collect(),
                msgs,
                next: r["next"].as_u64().unwrap_or(1),
                last: Instant::now(),
                listeners: vec![],
            },
        );
    }
    out
}

pub struct Handle {
    pub port: u16,
    pub live_port: u16,
    server: Arc<Server>,
    thread: Option<JoinHandle<()>>,
}
impl Handle {
    pub fn stop(mut self) {
        self.server.unblock();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

use crate::util::time::unix_now as now;
fn rand_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn hash(pass: &str, salt: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; 32];
    if let Ok(p) = Params::new(19 * 1024, 2, 1, Some(32)) {
        let _ = Argon2::new(Algorithm::Argon2id, Version::V0x13, p).hash_password_into(pass.as_bytes(), salt, &mut out);
    }
    out
}
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// An HTTPS front on `address` that forwards to a plain local port (used to test web exports on phones).
pub fn https_front(certificate: &Path, key: &Path, address: &str, to: u16) -> Result<u16, String> {
    tls::front(tls::config(certificate, key)?, address, to)
}

/// A self-signed certificate for this machine (made with the openssl command once, kept in Kiln's data folder).
pub fn self_signed(dir: &Path) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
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

pub fn spawn(addr: &str, data_dir: &Path) -> Result<Handle, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let db = Connection::open(data_dir.join("kiln-server.db")).map_err(|e| e.to_string())?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS users(name TEXT PRIMARY KEY, salt BLOB, hash BLOB, created INTEGER); CREATE TABLE IF NOT EXISTS sessions(token TEXT PRIMARY KEY, user TEXT, expires INTEGER); CREATE TABLE IF NOT EXISTS saves(user TEXT, slot INTEGER, data BLOB, updated INTEGER, PRIMARY KEY(user, slot)); CREATE TABLE IF NOT EXISTS scores(board TEXT, user TEXT, score REAL, updated INTEGER, PRIMARY KEY(board, user)); CREATE TABLE IF NOT EXISTS friends(user TEXT, friend TEXT, PRIMARY KEY(user, friend)); CREATE TABLE IF NOT EXISTS flagged(board TEXT, user TEXT, score REAL, why TEXT, at INTEGER);").map_err(|e| e.to_string())?;
    let server = Arc::new(Server::http(addr).map_err(|e| e.to_string())?);
    let port = server.server_addr().to_ip().map_or(0, |a| a.port());
    let st = Arc::new(State {
        db: Mutex::new(db),
        rooms: Mutex::new(load_rooms(data_dir)),
        reports: data_dir.join("reports"),
        data: data_dir.to_path_buf(),
        buckets: Mutex::new(HashMap::new()),
    });
    let srv = server.clone();
    let host = addr.rsplit_once(':').map_or("127.0.0.1", |a| a.0);
    let wanted = if addr.ends_with(":0") { 0 } else { port.wrapping_add(1) };
    let live_port = std::net::ToSocketAddrs::to_socket_addrs(&(host.trim_matches(['[', ']']), wanted))
        .ok()
        .and_then(|mut found| found.next())
        .and_then(|address| live::listen(st.clone(), address).ok())
        .unwrap_or(0);
    let thread = std::thread::spawn(move || {
        for req in srv.incoming_requests() {
            let st = st.clone();
            std::thread::spawn(move || handle(&st, req));
        }
    });
    Ok(Handle { port, live_port, server, thread: Some(thread) })
}

pub fn secure(handle: &Handle, certificate: &Path, key: &Path, address: &str, live_address: &str) -> Result<(u16, u16), String> {
    let config = tls::config(certificate, key)?;
    let web = tls::front(config.clone(), address, handle.port)?;
    let sockets = tls::front(config, live_address, handle.live_port)?;
    Ok((web, sockets))
}

fn user_of_token(st: &State, token: &str) -> Option<String> {
    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
    db.query_row("SELECT user FROM sessions WHERE token = ?1 AND expires > ?2", params![token, now() as i64], |r| r.get(0))
        .optional()
        .ok()
        .flatten()
}

/// Runs the server until the process is stopped.
pub fn serve(addr: &str, data_dir: &Path, certificate: Option<(std::path::PathBuf, std::path::PathBuf)>) -> Result<(), String> {
    let h = spawn(if certificate.is_some() { "127.0.0.1:0" } else { addr }, data_dir)?;
    match certificate {
        Some((certificate, key)) => {
            let (host, port) = addr.rsplit_once(':').ok_or("Bad address")?;
            let port: u16 = port.parse().map_err(|_| "Bad port")?;
            let (web, sockets) = secure(&h, &certificate, &key, addr, &format!("{host}:{}", port.wrapping_add(1)))?;
            eprintln!("Kiln server listening with TLS on https port {web} and wss port {sockets}, data in {}", data_dir.display());
        }
        None => eprintln!(
            "Kiln server listening on {addr} (http port {}, websocket port {}), data in {}",
            h.port,
            h.live_port,
            data_dir.display()
        ),
    }
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

fn reply(req: Request, code: u16, body: Vec<u8>, ctype: &str, extra: Vec<(&str, String)>) {
    let mut r = Response::from_data(body).with_status_code(code);
    if let Ok(h) = Header::from_bytes("Content-Type", ctype) {
        r = r.with_header(h);
    }
    for (k, v) in extra {
        if let Ok(h) = Header::from_bytes(k, v) {
            r = r.with_header(h);
        }
    }
    if let Ok(h) = Header::from_bytes("Access-Control-Allow-Origin", "*") {
        r = r.with_header(h);
    }
    if let Ok(h) = Header::from_bytes("Access-Control-Allow-Headers", "Authorization, Content-Type") {
        r = r.with_header(h);
    }
    if let Ok(h) = Header::from_bytes("Access-Control-Allow-Methods", "GET, POST, PUT, DELETE, OPTIONS") {
        r = r.with_header(h);
    }
    let _ = req.respond(r);
}
fn jr(req: Request, code: u16, v: Value) {
    reply(req, code, v.to_string().into_bytes(), "application/json", vec![]);
}
fn err(req: Request, code: u16, m: &str) {
    jr(req, code, json!({"error": m}));
}

fn auth(st: &State, req: &Request) -> Option<String> {
    let tok = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .map(|h| h.value.as_str().trim_start_matches("Bearer ").trim().to_string())?;
    let db = st.db.lock().ok()?;
    db.query_row("SELECT user FROM sessions WHERE token = ?1 AND expires > ?2", params![tok, now()], |r| r.get::<_, String>(0))
        .optional()
        .ok()
        .flatten()
}

fn valid_user(u: &str) -> bool {
    (3..=24).contains(&u.len()) && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn new_session(db: &Connection, user: &str) -> String {
    let t = rand_hex(24);
    let _ = db.execute("INSERT INTO sessions(token, user, expires) VALUES(?1, ?2, ?3)", params![t, user, now() + TOKEN_DAYS * 86400]);
    let _ = db.execute("DELETE FROM sessions WHERE expires < ?1", params![now()]);
    t
}

fn handle(st: &State, mut req: Request) {
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
    let segs: Vec<&str> = path.trim_matches('/').split('/').collect();
    let method = req.method().clone();
    if method == Method::Options {
        return reply(req, 204, vec![], "text/plain", vec![]);
    }
    let remote = req.remote_addr().map(|a| a.ip());
    let forwarded = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("X-Forwarded-For"))
        .map(|h| h.value.as_str().split(',').next().unwrap_or("").trim().to_string());
    let local_only = remote.is_some_and(|ip| ip.is_loopback()) && forwarded.is_none();
    let ip = match (remote, forwarded) {
        (Some(r), Some(f)) if r.is_loopback() && !f.is_empty() => f,
        (r, _) => r.map(|a| a.to_string()).unwrap_or_default(),
    };
    let strict = matches!(segs.as_slice(), ["api", "login"] | ["api", "register"] | ["api", "password"]);
    if !local_only && (!allow(st, &ip, 20.0, 60.0) || (strict && !allow(st, &format!("auth:{ip}"), 0.1, 6.0))) {
        return err(req, 429, "too many requests, slow down");
    }
    let mut body = vec![];
    if matches!(method, Method::Post | Method::Put) {
        if req.as_reader().take(MAX_BODY as u64 + 1).read_to_end(&mut body).is_err() {
            return err(req, 400, "could not read the body");
        }
        if body.len() > MAX_BODY {
            return err(req, 413, "body too large (4 MB at most)");
        }
    }
    let js = || serde_json::from_slice::<Value>(&body).unwrap_or(Value::Null);
    match (&method, segs.as_slice()) {
        (Method::Post, ["report"]) | (Method::Post, ["api", "report"]) => {
            let v = js();
            if !v.is_object() || body.len() > 65536 {
                return err(req, 400, "send one JSON object under 64 KB");
            }
            let _ = std::fs::create_dir_all(&st.reports);
            let count = std::fs::read_dir(&st.reports).map(|d| d.count()).unwrap_or(0);
            if count >= 20000 {
                return err(req, 507, "the report folder is full");
            }
            let name = format!("report_{}_{}.json", now(), rand_hex(4));
            if std::fs::write(st.reports.join(&name), &body).is_err() {
                return err(req, 500, "could not store the report");
            }
            jr(req, 200, json!({"ok": true, "id": name}))
        }
        (Method::Get, ["admin"]) => reply(req, 200, include_bytes!("admin.html").to_vec(), "text/html; charset=utf-8", vec![]),
        (Method::Get, ["api", "health"]) => jr(req, 200, json!({"ok": true, "time": now()})),
        (Method::Post, ["api", "register"]) => {
            let v = js();
            let (u, p) = (v["user"].as_str().unwrap_or(""), v["pass"].as_str().unwrap_or(""));
            if !valid_user(u) || p.len() < 6 || p.len() > 128 {
                return err(req, 400, "user: 3-24 letters, digits, _ or -; password: 6-128 characters");
            }
            let mut salt = [0u8; 16];
            let _ = getrandom::fill(&mut salt);
            let h = hash(p, &salt);
            let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
            if db
                .execute("INSERT INTO users(name, salt, hash, created) VALUES(?1, ?2, ?3, ?4)", params![u, salt.to_vec(), h, now()])
                .is_err()
            {
                return err(req, 409, "that name is taken");
            }
            let t = new_session(&db, u);
            jr(req, 200, json!({"token": t, "user": u}))
        }
        (Method::Post, ["api", "login"]) => {
            let v = js();
            let (u, p) = (v["user"].as_str().unwrap_or(""), v["pass"].as_str().unwrap_or(""));
            let row = {
                let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                db.query_row("SELECT salt, hash FROM users WHERE name = ?1", params![u], |r| {
                    Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))
                })
                .optional()
                .ok()
                .flatten()
            };
            match row {
                Some((salt, h)) if same(&hash(p, &salt), &h) => {
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let t = new_session(&db, u);
                    jr(req, 200, json!({"token": t, "user": u}))
                }
                _ => {
                    std::thread::sleep(Duration::from_millis(400));
                    err(req, 401, "wrong name or password")
                }
            }
        }
        (Method::Get, ["api", "admin", "stats"])
        | (Method::Get, ["api", "admin", "users"])
        | (Method::Get, ["api", "admin", "flagged"])
        | (Method::Post, ["api", "admin", "reset"]) => {
            let want = std::env::var("KILN_ADMIN_TOKEN").unwrap_or_default();
            let got =
                req.headers().iter().find(|h| h.field.equiv("X-Admin-Token")).map(|h| h.value.as_str().to_string()).unwrap_or_default();
            if want.is_empty() || !same(want.as_bytes(), got.as_bytes()) {
                std::thread::sleep(Duration::from_millis(400));
                return err(req, 403, "admin token missing or wrong (set KILN_ADMIN_TOKEN on the server)");
            }
            let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
            if method == Method::Get && segs.last() == Some(&"flagged") {
                let found: Vec<Value> = db
                    .prepare("SELECT board, user, score, why, at FROM flagged ORDER BY at DESC LIMIT 500")
                    .and_then(|mut q| {
                        q.query_map([], |r| {
                            Ok(json!({"board": r.get::<_, String>(0)?, "user": r.get::<_, String>(1)?, "score": r.get::<_, f64>(2)?, "why": r.get::<_, String>(3)?, "at": r.get::<_, i64>(4)?}))
                        })?
                        .collect()
                    })
                    .unwrap_or_default();
                return jr(req, 200, json!({"flagged": found}));
            }
            if method == Method::Get && segs.last() == Some(&"users") {
                let found: Vec<Value> = db
                    .prepare("SELECT name, (SELECT count(*) FROM saves WHERE saves.user = users.name) FROM users ORDER BY name LIMIT 2000")
                    .and_then(|mut q| {
                        q.query_map([], |r| Ok(json!({"name": r.get::<_, String>(0)?, "saves": r.get::<_, i64>(1)?})))?.collect()
                    })
                    .unwrap_or_default();
                return jr(req, 200, json!({"users": found}));
            }
            if method == Method::Get {
                let n = |t: &str| db.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).unwrap_or(0);
                let rooms = st.rooms.lock().map(|r| r.len()).unwrap_or(0);
                return jr(
                    req,
                    200,
                    json!({"users": n("users"), "saves": n("saves"), "scores": n("scores"), "sessions": n("sessions"), "rooms": rooms}),
                );
            }
            let v = js();
            let (u, p) = (v["user"].as_str().unwrap_or(""), v["pass"].as_str().unwrap_or(""));
            if p.len() < 6 || p.len() > 128 {
                return err(req, 400, "password: 6-128 characters");
            }
            let mut salt = [0u8; 16];
            let _ = getrandom::fill(&mut salt);
            let h = hash(p, &salt);
            let n = db.execute("UPDATE users SET salt = ?1, hash = ?2 WHERE name = ?3", params![salt.to_vec(), h, u]).unwrap_or(0);
            if n == 0 {
                return err(req, 404, "no such user");
            }
            let _ = db.execute("DELETE FROM sessions WHERE user = ?1", params![u]);
            jr(req, 200, json!({"ok": true}))
        }
        _ => {
            let Some(user) = auth(st, &req) else { return err(req, 401, "log in first") };
            match (&method, segs.as_slice()) {
                (Method::Get, ["api", "me"]) => jr(req, 200, json!({"user": user})),
                (Method::Get, ["api", "saves"]) => {
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let mut q = match db.prepare("SELECT slot, length(data), updated FROM saves WHERE user = ?1 ORDER BY slot") {
                        Ok(q) => q,
                        Err(_) => return err(req, 500, "database error"),
                    };
                    let rows: Vec<Value> = q
                        .query_map(params![user], |r| {
                            Ok(json!({"slot": r.get::<_, i64>(0)?, "size": r.get::<_, i64>(1)?, "updated": r.get::<_, i64>(2)?}))
                        })
                        .map(|i| i.flatten().collect())
                        .unwrap_or_default();
                    drop(q);
                    drop(db);
                    jr(req, 200, Value::Array(rows))
                }
                (Method::Put, ["api", "saves", slot]) => {
                    let Ok(s) = slot.parse::<i64>() else { return err(req, 400, "slot must be a number") };
                    if !(0..MAX_SLOTS).contains(&s) {
                        return err(req, 400, "slot out of range");
                    }
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let t = now();
                    if db.execute("INSERT INTO saves(user, slot, data, updated) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(user, slot) DO UPDATE SET data = ?3, updated = ?4", params![user, s, body, t]).is_err() { drop(db); return err(req, 500, "could not store the save"); }
                    drop(db);
                    jr(req, 200, json!({"updated": t}))
                }
                (Method::Get, ["api", "saves", slot]) => {
                    let Ok(s) = slot.parse::<i64>() else { return err(req, 400, "slot must be a number") };
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let row = db
                        .query_row("SELECT data, updated FROM saves WHERE user = ?1 AND slot = ?2", params![user, s], |r| {
                            Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, i64>(1)?))
                        })
                        .optional()
                        .ok()
                        .flatten();
                    drop(db);
                    match row {
                        Some((d, u)) => reply(req, 200, d, "application/octet-stream", vec![("X-Updated", u.to_string())]),
                        None => err(req, 404, "no save in that slot"),
                    }
                }
                (Method::Delete, ["api", "saves", slot]) => {
                    let Ok(s) = slot.parse::<i64>() else { return err(req, 400, "slot must be a number") };
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let n = db.execute("DELETE FROM saves WHERE user = ?1 AND slot = ?2", params![user, s]).unwrap_or(0);
                    drop(db);
                    if n > 0 { jr(req, 200, json!({"ok": true})) } else { err(req, 404, "no save in that slot") }
                }
                (Method::Post, ["api", "password"]) => {
                    let v = js();
                    let (o, n) = (v["old"].as_str().unwrap_or(""), v["new"].as_str().unwrap_or(""));
                    if n.len() < 6 || n.len() > 128 {
                        return err(req, 400, "password: 6-128 characters");
                    }
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let row = db
                        .query_row("SELECT salt, hash FROM users WHERE name = ?1", params![user], |r| {
                            Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))
                        })
                        .optional()
                        .ok()
                        .flatten();
                    match row {
                        Some((salt, h)) if same(&hash(o, &salt), &h) => {
                            let mut ns = [0u8; 16];
                            let _ = getrandom::fill(&mut ns);
                            let nh = hash(n, &ns);
                            let _ = db.execute("UPDATE users SET salt = ?1, hash = ?2 WHERE name = ?3", params![ns.to_vec(), nh, user]);
                            jr(req, 200, json!({"ok": true}))
                        }
                        _ => err(req, 401, "the old password is wrong"),
                    }
                }
                (Method::Post, ["api", "scores", board]) => {
                    let v = js();
                    let Some(sc) = v["score"].as_f64() else { return err(req, 400, "score must be a number") };
                    let low = v["mode"].as_str() == Some("low");
                    if board.len() > 40 || !board.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                        return err(req, 400, "board name: letters, digits, _ or -");
                    }
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let cur: Option<f64> = db
                        .query_row("SELECT score FROM scores WHERE board = ?1 AND user = ?2", params![board, user], |r| r.get(0))
                        .optional()
                        .ok()
                        .flatten();
                    let last: Option<i64> = db
                        .query_row("SELECT updated FROM scores WHERE board = ?1 AND user = ?2", params![board, user], |r| r.get(0))
                        .optional()
                        .ok()
                        .flatten();
                    let rules: Value = std::fs::read_to_string(st.data.join("boards.json"))
                        .ok()
                        .and_then(|t| serde_json::from_str(&t).ok())
                        .unwrap_or(Value::Null);
                    if let Some((refuse, why)) = score_problem(&rules, board, sc, cur, last.map(|l| now() - l)) {
                        let _ = db.execute(
                            "INSERT INTO flagged(board, user, score, why, at) VALUES(?1, ?2, ?3, ?4, ?5)",
                            params![board, user, sc, why, now()],
                        );
                        if refuse {
                            drop(db);
                            return err(req, 422, &format!("score refused: {why}"));
                        }
                    }
                    let better = match cur {
                        None => true,
                        Some(c) => {
                            if low {
                                sc < c
                            } else {
                                sc > c
                            }
                        }
                    };
                    if better {
                        let _ = db.execute("INSERT INTO scores(board, user, score, updated) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(board, user) DO UPDATE SET score = ?3, updated = ?4", params![board, user, sc, now()]);
                    }
                    let best = if better { sc } else { cur.unwrap_or(sc) };
                    let rank: i64 = db
                        .query_row(
                            &format!("SELECT count(*) + 1 FROM scores WHERE board = ?1 AND score {} ?2", if low { "<" } else { ">" }),
                            params![board, best],
                            |r| r.get(0),
                        )
                        .unwrap_or(0);
                    jr(req, 200, json!({"best": best, "rank": rank, "improved": better}))
                }
                (Method::Get, ["api", "scores", board]) => {
                    let limit: i64 =
                        query.split('&').find_map(|kv| kv.strip_prefix("limit=")).and_then(|v| v.parse().ok()).unwrap_or(10).clamp(1, 100);
                    let low = query.contains("mode=low");
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let mut q = match db.prepare(&format!(
                        "SELECT user, score FROM scores WHERE board = ?1 ORDER BY score {}, updated LIMIT ?2",
                        if low { "ASC" } else { "DESC" }
                    )) {
                        Ok(q) => q,
                        Err(_) => return err(req, 500, "database error"),
                    };
                    let rows: Vec<Value> = q
                        .query_map(params![board, limit], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))
                        .map(|it| it.flatten().enumerate().map(|(i, (u, s))| json!({"rank": i + 1, "user": u, "score": s})).collect())
                        .unwrap_or_default();
                    jr(req, 200, json!({"board": board, "top": rows}))
                }
                (Method::Post, ["api", "friends"]) => {
                    let v = js();
                    let f = v["name"].as_str().unwrap_or("");
                    if f == user {
                        return err(req, 400, "that is you");
                    }
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let ex: i64 = db.query_row("SELECT count(*) FROM users WHERE name = ?1", params![f], |r| r.get(0)).unwrap_or(0);
                    if ex == 0 {
                        return err(req, 404, "no such player");
                    }
                    let _ = db.execute("INSERT OR IGNORE INTO friends(user, friend) VALUES(?1, ?2)", params![user, f]);
                    jr(req, 200, json!({"ok": true}))
                }
                (Method::Get, ["api", "friends"]) => {
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let mut q = match db.prepare("SELECT friend, EXISTS(SELECT 1 FROM friends b WHERE b.user = friends.friend AND b.friend = friends.user) FROM friends WHERE user = ?1 ORDER BY friend") { Ok(q) => q, Err(_) => return err(req, 500, "database error") };
                    let rows: Vec<Value> = q
                        .query_map(params![user], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                        .map(|it| it.flatten().map(|(n, m)| json!({"name": n, "mutual": m == 1})).collect())
                        .unwrap_or_default();
                    jr(req, 200, json!(rows))
                }
                (Method::Delete, ["api", "friends", f]) => {
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let _ = db.execute("DELETE FROM friends WHERE user = ?1 AND friend = ?2", params![user, f]);
                    jr(req, 200, json!({"ok": true}))
                }
                (Method::Get, ["api", "export"]) => {
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let created: i64 = db.query_row("SELECT created FROM users WHERE name = ?1", params![user], |r| r.get(0)).unwrap_or(0);
                    let col = |sql: &str| -> Vec<Value> {
                        db.prepare(sql).ok().and_then(|mut q| q.query_map(params![user], |r| Ok(json!({"a": r.get::<_, rusqlite::types::Value>(0).map(|v| match v { rusqlite::types::Value::Text(t) => json!(t), rusqlite::types::Value::Integer(i) => json!(i), rusqlite::types::Value::Real(f) => json!(f), _ => Value::Null }).unwrap_or(Value::Null), "b": r.get::<_, rusqlite::types::Value>(1).map(|v| match v { rusqlite::types::Value::Text(t) => json!(t), rusqlite::types::Value::Integer(i) => json!(i), rusqlite::types::Value::Real(f) => json!(f), _ => Value::Null }).unwrap_or(Value::Null)}))).ok().map(|it| it.flatten().collect())).unwrap_or_default()
                    };
                    jr(
                        req,
                        200,
                        json!({"user": user, "created": created, "saves": col("SELECT slot, updated FROM saves WHERE user = ?1"), "scores": col("SELECT board, score FROM scores WHERE user = ?1"), "friends": col("SELECT friend, 0 FROM friends WHERE user = ?1")}),
                    )
                }
                (Method::Post, ["api", "delete-account"]) => {
                    let v = js();
                    let p = v["pass"].as_str().unwrap_or("");
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let row = db
                        .query_row("SELECT salt, hash FROM users WHERE name = ?1", params![user], |r| {
                            Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))
                        })
                        .optional()
                        .ok()
                        .flatten();
                    match row {
                        Some((salt, h)) if same(&hash(p, &salt), &h) => {
                            for t in ["saves", "scores", "sessions"] {
                                let _ = db.execute(&format!("DELETE FROM {t} WHERE user = ?1"), params![user]);
                            }
                            let _ = db.execute("DELETE FROM friends WHERE user = ?1 OR friend = ?1", params![user]);
                            let _ = db.execute("DELETE FROM users WHERE name = ?1", params![user]);
                            jr(req, 200, json!({"ok": true}))
                        }
                        _ => err(req, 401, "wrong password"),
                    }
                }
                (Method::Get, ["api", "rooms"]) => {
                    let rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner());
                    let v: Vec<Value> = rooms
                        .iter()
                        .filter(|(_, r)| r.members.len() < r.max)
                        .map(|(id, r)| json!({"id": id, "name": r.name, "members": r.members.len(), "max": r.max}))
                        .collect();
                    drop(rooms);
                    jr(req, 200, Value::Array(v))
                }
                (Method::Post, ["api", "rooms"]) => {
                    let v = js();
                    let name: String = v["name"].as_str().unwrap_or("room").chars().take(40).collect();
                    let max = v["max"].as_u64().unwrap_or(4).clamp(2, 16) as usize;
                    let id = rand_hex(4);
                    let mut rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner());
                    rooms.retain(|_, r| r.last.elapsed() < Duration::from_secs(1800) || !r.members.is_empty());
                    if rooms.len() >= 500 {
                        drop(rooms);
                        return err(req, 503, "too many rooms");
                    }
                    rooms.insert(
                        id.clone(),
                        Room { name, max, members: vec![user], msgs: vec![], next: 1, last: Instant::now(), listeners: vec![] },
                    );
                    save_rooms(st, &rooms);
                    drop(rooms);
                    jr(req, 200, json!({"id": id}))
                }
                (Method::Post, ["api", "rooms", id, act]) => {
                    let mut rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner());
                    let Some(r) = rooms.get_mut(*id) else {
                        drop(rooms);
                        return err(req, 404, "no such room");
                    };
                    r.last = Instant::now();
                    match *act {
                        "join" => {
                            if !r.members.contains(&user) {
                                if r.members.len() >= r.max {
                                    drop(rooms);
                                    return err(req, 409, "the room is full");
                                }
                                r.members.push(user);
                            }
                            let m = r.members.clone();
                            save_rooms(st, &rooms);
                            drop(rooms);
                            jr(req, 200, json!({"members": m}))
                        }
                        "leave" => {
                            r.members.retain(|m| *m != user);
                            let gone = r.members.is_empty();
                            if gone {
                                rooms.remove(*id);
                            }
                            save_rooms(st, &rooms);
                            drop(rooms);
                            jr(req, 200, json!({"ok": true}))
                        }
                        "send" => {
                            if !r.members.contains(&user) {
                                drop(rooms);
                                return err(req, 403, "join the room first");
                            }
                            drop(rooms);
                            match live::post(st, id, &user, js()["data"].clone()) {
                                Some(seq) => jr(req, 200, json!({"seq": seq})),
                                None => err(req, 404, "no such room"),
                            }
                        }
                        _ => {
                            drop(rooms);
                            err(req, 404, "unknown room action")
                        }
                    }
                }
                (Method::Get, ["api", "rooms", id, "poll"]) => {
                    let since: u64 = query.split('&').find_map(|kv| kv.strip_prefix("since=")).and_then(|v| v.parse().ok()).unwrap_or(0);
                    let mut rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner());
                    let Some(r) = rooms.get_mut(*id) else {
                        drop(rooms);
                        return err(req, 404, "no such room");
                    };
                    if !r.members.contains(&user) {
                        drop(rooms);
                        return err(req, 403, "join the room first");
                    }
                    r.last = Instant::now();
                    let msgs: Vec<Value> =
                        r.msgs.iter().filter(|m| m.0 > since).map(|m| json!({"seq": m.0, "from": m.1, "data": m.2})).collect();
                    let members = r.members.clone();
                    drop(rooms);
                    jr(req, 200, json!({"messages": msgs, "members": members}))
                }
                _ => err(req, 404, "unknown endpoint"),
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/services/server/tests.rs"]
mod tests;
