//! Kiln server: accounts, cloud saves and rooms with message relay, over plain HTTP + JSON. Self-hosted: `kiln-native --serve`.
use argon2::{Algorithm, Argon2, Params, Version};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{collections::HashMap, io::Read, path::Path, sync::{Arc, Mutex}, thread::JoinHandle, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use tiny_http::{Header, Method, Request, Response, Server};

const MAX_BODY: usize = 4 << 20;
const MAX_SLOTS: i64 = 64;
const TOKEN_DAYS: i64 = 30;

struct Room { name: String, max: usize, members: Vec<String>, msgs: Vec<(u64, String, Value)>, next: u64, last: Instant }
struct State { db: Mutex<Connection>, rooms: Mutex<HashMap<String, Room>>, reports: std::path::PathBuf }

pub struct Handle { pub port: u16, server: Arc<Server>, thread: Option<JoinHandle<()>> }
impl Handle { pub fn stop(mut self) { self.server.unblock(); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
fn rand_hex(n: usize) -> String { let mut b = vec![0u8; n]; let _ = getrandom::fill(&mut b); b.iter().map(|x| format!("{x:02x}")).collect() }
fn hash(pass: &str, salt: &[u8]) -> Vec<u8> { let mut out = vec![0u8; 32]; if let Ok(p) = Params::new(19 * 1024, 2, 1, Some(32)) { let _ = Argon2::new(Algorithm::Argon2id, Version::V0x13, p).hash_password_into(pass.as_bytes(), salt, &mut out); } out }
fn same(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0 }

pub fn spawn(addr: &str, data_dir: &Path) -> Result<Handle, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let db = Connection::open(data_dir.join("kiln-server.db")).map_err(|e| e.to_string())?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS users(name TEXT PRIMARY KEY, salt BLOB, hash BLOB, created INTEGER); CREATE TABLE IF NOT EXISTS sessions(token TEXT PRIMARY KEY, user TEXT, expires INTEGER); CREATE TABLE IF NOT EXISTS saves(user TEXT, slot INTEGER, data BLOB, updated INTEGER, PRIMARY KEY(user, slot)); CREATE TABLE IF NOT EXISTS scores(board TEXT, user TEXT, score REAL, updated INTEGER, PRIMARY KEY(board, user)); CREATE TABLE IF NOT EXISTS friends(user TEXT, friend TEXT, PRIMARY KEY(user, friend));").map_err(|e| e.to_string())?;
    let server = Arc::new(Server::http(addr).map_err(|e| e.to_string())?); let port = server.server_addr().to_ip().map_or(0, |a| a.port());
    let st = Arc::new(State { db: Mutex::new(db), rooms: Mutex::new(HashMap::new()), reports: data_dir.join("reports") }); let srv = server.clone();
    let thread = std::thread::spawn(move || { for req in srv.incoming_requests() { let st = st.clone(); std::thread::spawn(move || handle(&st, req)); } });
    Ok(Handle { port, server, thread: Some(thread) })
}

/// Runs the server until the process is stopped.
pub fn serve(addr: &str, data_dir: &Path) -> Result<(), String> { let h = spawn(addr, data_dir)?; eprintln!("Kiln server listening on {addr} (port {}), data in {}", h.port, data_dir.display()); loop { std::thread::sleep(Duration::from_secs(3600)); } }

fn reply(req: Request, code: u16, body: Vec<u8>, ctype: &str, extra: Vec<(&str, String)>) {
    let mut r = Response::from_data(body).with_status_code(code); if let Ok(h) = Header::from_bytes("Content-Type", ctype) { r = r.with_header(h); } for (k, v) in extra { if let Ok(h) = Header::from_bytes(k, v) { r = r.with_header(h); } }
    if let Ok(h) = Header::from_bytes("Access-Control-Allow-Origin", "*") { r = r.with_header(h); } if let Ok(h) = Header::from_bytes("Access-Control-Allow-Headers", "Authorization, Content-Type") { r = r.with_header(h); } if let Ok(h) = Header::from_bytes("Access-Control-Allow-Methods", "GET, POST, PUT, DELETE, OPTIONS") { r = r.with_header(h); }
    let _ = req.respond(r);
}
fn jr(req: Request, code: u16, v: Value) { reply(req, code, v.to_string().into_bytes(), "application/json", vec![]); }
fn err(req: Request, code: u16, m: &str) { jr(req, code, json!({"error": m})); }

fn auth(st: &State, req: &Request) -> Option<String> {
    let tok = req.headers().iter().find(|h| h.field.equiv("Authorization")).map(|h| h.value.as_str().trim_start_matches("Bearer ").trim().to_string())?;
    let db = st.db.lock().ok()?; db.query_row("SELECT user FROM sessions WHERE token = ?1 AND expires > ?2", params![tok, now()], |r| r.get::<_, String>(0)).optional().ok().flatten()
}

fn valid_user(u: &str) -> bool { (3..=24).contains(&u.len()) && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') }

fn new_session(db: &Connection, user: &str) -> String { let t = rand_hex(24); let _ = db.execute("INSERT INTO sessions(token, user, expires) VALUES(?1, ?2, ?3)", params![t, user, now() + TOKEN_DAYS * 86400]); let _ = db.execute("DELETE FROM sessions WHERE expires < ?1", params![now()]); t }

fn handle(st: &State, mut req: Request) {
    let url = req.url().to_string(); let (path, query) = url.split_once('?').unwrap_or((url.as_str(), "")); let segs: Vec<&str> = path.trim_matches('/').split('/').collect(); let method = req.method().clone();
    if method == Method::Options { return reply(req, 204, vec![], "text/plain", vec![]); }
    let mut body = vec![]; if matches!(method, Method::Post | Method::Put) { if req.as_reader().take(MAX_BODY as u64 + 1).read_to_end(&mut body).is_err() { return err(req, 400, "could not read the body"); } if body.len() > MAX_BODY { return err(req, 413, "body too large (4 MB at most)"); } }
    let js = || serde_json::from_slice::<Value>(&body).unwrap_or(Value::Null);
    match (&method, segs.as_slice()) {
        (Method::Post, ["report"]) | (Method::Post, ["api", "report"]) => {
            let v = js(); if !v.is_object() || body.len() > 65536 { return err(req, 400, "send one JSON object under 64 KB"); }
            let _ = std::fs::create_dir_all(&st.reports); let count = std::fs::read_dir(&st.reports).map(|d| d.count()).unwrap_or(0); if count >= 20000 { return err(req, 507, "the report folder is full"); }
            let name = format!("report_{}_{}.json", now(), rand_hex(4)); if std::fs::write(st.reports.join(&name), &body).is_err() { return err(req, 500, "could not store the report"); }
            jr(req, 200, json!({"ok": true, "id": name})) }
        (Method::Get, ["api", "health"]) => jr(req, 200, json!({"ok": true, "time": now()})),
        (Method::Post, ["api", "register"]) => { let v = js(); let (u, p) = (v["user"].as_str().unwrap_or(""), v["pass"].as_str().unwrap_or(""));
            if !valid_user(u) || p.len() < 6 || p.len() > 128 { return err(req, 400, "user: 3-24 letters, digits, _ or -; password: 6-128 characters"); }
            let mut salt = [0u8; 16]; let _ = getrandom::fill(&mut salt); let h = hash(p, &salt); let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
            if db.execute("INSERT INTO users(name, salt, hash, created) VALUES(?1, ?2, ?3, ?4)", params![u, salt.to_vec(), h, now()]).is_err() { return err(req, 409, "that name is taken"); }
            let t = new_session(&db, u); jr(req, 200, json!({"token": t, "user": u})) }
        (Method::Post, ["api", "login"]) => { let v = js(); let (u, p) = (v["user"].as_str().unwrap_or(""), v["pass"].as_str().unwrap_or(""));
            let row = { let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); db.query_row("SELECT salt, hash FROM users WHERE name = ?1", params![u], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))).optional().ok().flatten() };
            match row { Some((salt, h)) if same(&hash(p, &salt), &h) => { let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let t = new_session(&db, u); jr(req, 200, json!({"token": t, "user": u})) } _ => { std::thread::sleep(Duration::from_millis(400)); err(req, 401, "wrong name or password") } } }
        (Method::Get, ["api", "admin", "stats"]) | (Method::Post, ["api", "admin", "reset"]) => {
            let want = std::env::var("KILN_ADMIN_TOKEN").unwrap_or_default(); let got = req.headers().iter().find(|h| h.field.equiv("X-Admin-Token")).map(|h| h.value.as_str().to_string()).unwrap_or_default();
            if want.is_empty() || !same(want.as_bytes(), got.as_bytes()) { std::thread::sleep(Duration::from_millis(400)); return err(req, 403, "admin token missing or wrong (set KILN_ADMIN_TOKEN on the server)"); }
            let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
            if method == Method::Get { let n = |t: &str| db.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get::<_, i64>(0)).unwrap_or(0); let rooms = st.rooms.lock().map(|r| r.len()).unwrap_or(0); return jr(req, 200, json!({"users": n("users"), "saves": n("saves"), "scores": n("scores"), "sessions": n("sessions"), "rooms": rooms})); }
            let v = js(); let (u, p) = (v["user"].as_str().unwrap_or(""), v["pass"].as_str().unwrap_or("")); if p.len() < 6 || p.len() > 128 { return err(req, 400, "password: 6-128 characters"); }
            let mut salt = [0u8; 16]; let _ = getrandom::fill(&mut salt); let h = hash(p, &salt); let n = db.execute("UPDATE users SET salt = ?1, hash = ?2 WHERE name = ?3", params![salt.to_vec(), h, u]).unwrap_or(0); if n == 0 { return err(req, 404, "no such user"); } let _ = db.execute("DELETE FROM sessions WHERE user = ?1", params![u]); jr(req, 200, json!({"ok": true})) }
        _ => {
            let Some(user) = auth(st, &req) else { return err(req, 401, "log in first") };
            match (&method, segs.as_slice()) {
                (Method::Get, ["api", "me"]) => jr(req, 200, json!({"user": user})),
                (Method::Get, ["api", "saves"]) => { let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let mut q = match db.prepare("SELECT slot, length(data), updated FROM saves WHERE user = ?1 ORDER BY slot") { Ok(q) => q, Err(_) => return err(req, 500, "database error") };
                    let rows: Vec<Value> = q.query_map(params![user], |r| Ok(json!({"slot": r.get::<_, i64>(0)?, "size": r.get::<_, i64>(1)?, "updated": r.get::<_, i64>(2)?}))).map(|i| i.flatten().collect()).unwrap_or_default(); drop(q); drop(db); jr(req, 200, Value::Array(rows)) }
                (Method::Put, ["api", "saves", slot]) => { let Ok(s) = slot.parse::<i64>() else { return err(req, 400, "slot must be a number") }; if !(0..MAX_SLOTS).contains(&s) { return err(req, 400, "slot out of range"); }
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let t = now(); if db.execute("INSERT INTO saves(user, slot, data, updated) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(user, slot) DO UPDATE SET data = ?3, updated = ?4", params![user, s, body, t]).is_err() { drop(db); return err(req, 500, "could not store the save"); } drop(db); jr(req, 200, json!({"updated": t})) }
                (Method::Get, ["api", "saves", slot]) => { let Ok(s) = slot.parse::<i64>() else { return err(req, 400, "slot must be a number") }; let db = st.db.lock().unwrap_or_else(|e| e.into_inner());
                    let row = db.query_row("SELECT data, updated FROM saves WHERE user = ?1 AND slot = ?2", params![user, s], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, i64>(1)?))).optional().ok().flatten(); drop(db);
                    match row { Some((d, u)) => reply(req, 200, d, "application/octet-stream", vec![("X-Updated", u.to_string())]), None => err(req, 404, "no save in that slot") } }
                (Method::Delete, ["api", "saves", slot]) => { let Ok(s) = slot.parse::<i64>() else { return err(req, 400, "slot must be a number") }; let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let n = db.execute("DELETE FROM saves WHERE user = ?1 AND slot = ?2", params![user, s]).unwrap_or(0); drop(db); if n > 0 { jr(req, 200, json!({"ok": true})) } else { err(req, 404, "no save in that slot") } }
                (Method::Post, ["api", "password"]) => { let v = js(); let (o, n) = (v["old"].as_str().unwrap_or(""), v["new"].as_str().unwrap_or("")); if n.len() < 6 || n.len() > 128 { return err(req, 400, "password: 6-128 characters"); }
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let row = db.query_row("SELECT salt, hash FROM users WHERE name = ?1", params![user], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))).optional().ok().flatten();
                    match row { Some((salt, h)) if same(&hash(o, &salt), &h) => { let mut ns = [0u8; 16]; let _ = getrandom::fill(&mut ns); let nh = hash(n, &ns); let _ = db.execute("UPDATE users SET salt = ?1, hash = ?2 WHERE name = ?3", params![ns.to_vec(), nh, user]); jr(req, 200, json!({"ok": true})) } _ => err(req, 401, "the old password is wrong") } }
                (Method::Post, ["api", "scores", board]) => { let v = js(); let Some(sc) = v["score"].as_f64() else { return err(req, 400, "score must be a number") }; let low = v["mode"].as_str() == Some("low"); if board.len() > 40 || !board.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { return err(req, 400, "board name: letters, digits, _ or -"); }
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let cur: Option<f64> = db.query_row("SELECT score FROM scores WHERE board = ?1 AND user = ?2", params![board, user], |r| r.get(0)).optional().ok().flatten();
                    let better = match cur { None => true, Some(c) => if low { sc < c } else { sc > c } }; if better { let _ = db.execute("INSERT INTO scores(board, user, score, updated) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(board, user) DO UPDATE SET score = ?3, updated = ?4", params![board, user, sc, now()]); }
                    let best = if better { sc } else { cur.unwrap_or(sc) }; let rank: i64 = db.query_row(&format!("SELECT count(*) + 1 FROM scores WHERE board = ?1 AND score {} ?2", if low { "<" } else { ">" }), params![board, best], |r| r.get(0)).unwrap_or(0); jr(req, 200, json!({"best": best, "rank": rank, "improved": better})) }
                (Method::Get, ["api", "scores", board]) => { let limit: i64 = query.split('&').find_map(|kv| kv.strip_prefix("limit=")).and_then(|v| v.parse().ok()).unwrap_or(10).clamp(1, 100); let low = query.contains("mode=low");
                    let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let mut q = match db.prepare(&format!("SELECT user, score FROM scores WHERE board = ?1 ORDER BY score {}, updated LIMIT ?2", if low { "ASC" } else { "DESC" })) { Ok(q) => q, Err(_) => return err(req, 500, "database error") };
                    let rows: Vec<Value> = q.query_map(params![board, limit], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))).map(|it| it.flatten().enumerate().map(|(i, (u, s))| json!({"rank": i + 1, "user": u, "score": s})).collect()).unwrap_or_default(); jr(req, 200, json!({"board": board, "top": rows})) }
                (Method::Post, ["api", "friends"]) => { let v = js(); let f = v["name"].as_str().unwrap_or(""); if f == user { return err(req, 400, "that is you"); } let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let ex: i64 = db.query_row("SELECT count(*) FROM users WHERE name = ?1", params![f], |r| r.get(0)).unwrap_or(0); if ex == 0 { return err(req, 404, "no such player"); } let _ = db.execute("INSERT OR IGNORE INTO friends(user, friend) VALUES(?1, ?2)", params![user, f]); jr(req, 200, json!({"ok": true})) }
                (Method::Get, ["api", "friends"]) => { let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let mut q = match db.prepare("SELECT friend, EXISTS(SELECT 1 FROM friends b WHERE b.user = friends.friend AND b.friend = friends.user) FROM friends WHERE user = ?1 ORDER BY friend") { Ok(q) => q, Err(_) => return err(req, 500, "database error") };
                    let rows: Vec<Value> = q.query_map(params![user], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).map(|it| it.flatten().map(|(n, m)| json!({"name": n, "mutual": m == 1})).collect()).unwrap_or_default(); jr(req, 200, json!(rows)) }
                (Method::Delete, ["api", "friends", f]) => { let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let _ = db.execute("DELETE FROM friends WHERE user = ?1 AND friend = ?2", params![user, f]); jr(req, 200, json!({"ok": true})) }
                (Method::Get, ["api", "export"]) => { let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let created: i64 = db.query_row("SELECT created FROM users WHERE name = ?1", params![user], |r| r.get(0)).unwrap_or(0);
                    let col = |sql: &str| -> Vec<Value> { db.prepare(sql).ok().and_then(|mut q| q.query_map(params![user], |r| Ok(json!({"a": r.get::<_, rusqlite::types::Value>(0).map(|v| match v { rusqlite::types::Value::Text(t) => json!(t), rusqlite::types::Value::Integer(i) => json!(i), rusqlite::types::Value::Real(f) => json!(f), _ => Value::Null }).unwrap_or(Value::Null), "b": r.get::<_, rusqlite::types::Value>(1).map(|v| match v { rusqlite::types::Value::Text(t) => json!(t), rusqlite::types::Value::Integer(i) => json!(i), rusqlite::types::Value::Real(f) => json!(f), _ => Value::Null }).unwrap_or(Value::Null)}))).ok().map(|it| it.flatten().collect())).unwrap_or_default() };
                    jr(req, 200, json!({"user": user, "created": created, "saves": col("SELECT slot, updated FROM saves WHERE user = ?1"), "scores": col("SELECT board, score FROM scores WHERE user = ?1"), "friends": col("SELECT friend, 0 FROM friends WHERE user = ?1")})) }
                (Method::Post, ["api", "delete-account"]) => { let v = js(); let p = v["pass"].as_str().unwrap_or(""); let db = st.db.lock().unwrap_or_else(|e| e.into_inner()); let row = db.query_row("SELECT salt, hash FROM users WHERE name = ?1", params![user], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, Vec<u8>>(1)?))).optional().ok().flatten();
                    match row { Some((salt, h)) if same(&hash(p, &salt), &h) => { for t in ["saves", "scores", "sessions"] { let _ = db.execute(&format!("DELETE FROM {t} WHERE user = ?1"), params![user]); } let _ = db.execute("DELETE FROM friends WHERE user = ?1 OR friend = ?1", params![user]); let _ = db.execute("DELETE FROM users WHERE name = ?1", params![user]); jr(req, 200, json!({"ok": true})) } _ => err(req, 401, "wrong password") } }
                (Method::Get, ["api", "rooms"]) => { let rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner()); let v: Vec<Value> = rooms.iter().filter(|(_, r)| r.members.len() < r.max).map(|(id, r)| json!({"id": id, "name": r.name, "members": r.members.len(), "max": r.max})).collect(); drop(rooms); jr(req, 200, Value::Array(v)) }
                (Method::Post, ["api", "rooms"]) => { let v = js(); let name: String = v["name"].as_str().unwrap_or("room").chars().take(40).collect(); let max = v["max"].as_u64().unwrap_or(4).clamp(2, 16) as usize; let id = rand_hex(4);
                    let mut rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner()); rooms.retain(|_, r| r.last.elapsed() < Duration::from_secs(1800) || !r.members.is_empty()); if rooms.len() >= 500 { drop(rooms); return err(req, 503, "too many rooms"); }
                    rooms.insert(id.clone(), Room { name, max, members: vec![user], msgs: vec![], next: 1, last: Instant::now() }); drop(rooms); jr(req, 200, json!({"id": id})) }
                (Method::Post, ["api", "rooms", id, act]) => { let mut rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner()); let Some(r) = rooms.get_mut(*id) else { drop(rooms); return err(req, 404, "no such room") }; r.last = Instant::now();
                    match *act {
                        "join" => { if !r.members.contains(&user) { if r.members.len() >= r.max { drop(rooms); return err(req, 409, "the room is full"); } r.members.push(user); } let m = r.members.clone(); drop(rooms); jr(req, 200, json!({"members": m})) }
                        "leave" => { r.members.retain(|m| *m != user); let gone = r.members.is_empty(); if gone { rooms.remove(*id); } drop(rooms); jr(req, 200, json!({"ok": true})) }
                        "send" => { if !r.members.contains(&user) { drop(rooms); return err(req, 403, "join the room first"); } let seq = r.next; r.next += 1; r.msgs.push((seq, user, js()["data"].clone())); if r.msgs.len() > 500 { r.msgs.remove(0); } drop(rooms); jr(req, 200, json!({"seq": seq})) }
                        _ => { drop(rooms); err(req, 404, "unknown room action") } } }
                (Method::Get, ["api", "rooms", id, "poll"]) => { let since: u64 = query.split('&').find_map(|kv| kv.strip_prefix("since=")).and_then(|v| v.parse().ok()).unwrap_or(0); let mut rooms = st.rooms.lock().unwrap_or_else(|e| e.into_inner()); let Some(r) = rooms.get_mut(*id) else { drop(rooms); return err(req, 404, "no such room") };
                    if !r.members.contains(&user) { drop(rooms); return err(req, 403, "join the room first"); } r.last = Instant::now(); let msgs: Vec<Value> = r.msgs.iter().filter(|m| m.0 > since).map(|m| json!({"seq": m.0, "from": m.1, "data": m.2})).collect(); let members = r.members.clone(); drop(rooms); jr(req, 200, json!({"messages": msgs, "members": members})) }
                _ => err(req, 404, "unknown endpoint"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn crash_reports_from_games_are_stored() {
        let d = std::env::temp_dir().join(format!("kiln-report-srv-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let h = spawn("127.0.0.1:0", &d).unwrap(); let a = agent(); let url = format!("http://127.0.0.1:{}/report", h.port);
        let (code, body) = req(&a, "POST", &url, None, Some(br#"{"message":"boom","game":"X"}"#.to_vec()), true); assert_eq!(code, 200, "{}", String::from_utf8_lossy(&body)); assert_eq!(std::fs::read_dir(d.join("reports")).unwrap().count(), 1);
        let (bad, _) = req(&a, "POST", &url, None, Some(b"not json".to_vec()), false); assert_eq!(bad, 400); let (big, _) = req(&a, "POST", &url, None, Some(vec![b'a'; 70000]), true); assert_eq!(big, 400); h.stop(); let _ = std::fs::remove_dir_all(&d);
    }
    fn agent() -> ureq::Agent { ureq::Agent::config_builder().http_status_as_error(false).build().into() }
    fn req(a: &ureq::Agent, method: &str, url: &str, token: Option<&str>, body: Option<Vec<u8>>, json_body: bool) -> (u16, Vec<u8>) {
        let tok = token.map(|t| format!("Bearer {t}"));
        let mut r = match (method, body) {
            ("GET", _) => { let mut r = a.get(url); if let Some(t) = &tok { r = r.header("Authorization", t); } r.call() }
            ("DELETE", _) => { let mut r = a.delete(url); if let Some(t) = &tok { r = r.header("Authorization", t); } r.call() }
            ("PUT", Some(b)) => { let mut r = a.put(url); if let Some(t) = &tok { r = r.header("Authorization", t); } r.send(&b[..]) }
            (_, Some(b)) => { let mut r = a.post(url); if let Some(t) = &tok { r = r.header("Authorization", t); } if json_body { r = r.header("Content-Type", "application/json"); } r.send(&b[..]) }
            _ => unreachable!(),
        }.expect("request"); let code = r.status().as_u16(); let mut out = vec![]; let _ = r.body_mut().as_reader().read_to_end(&mut out); (code, out)
    }
    fn j(b: &[u8]) -> Value { serde_json::from_slice(b).unwrap_or(Value::Null) }
    #[test] fn accounts_saves_and_rooms() {
        let dir = std::env::temp_dir().join(format!("kiln-server-test-{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir);
        let h = spawn("127.0.0.1:0", &dir).expect("start"); let base = format!("http://127.0.0.1:{}", h.port); let a = agent();
        assert_eq!(req(&a, "GET", &format!("{base}/api/health"), None, None, false).0, 200);
        assert_eq!(req(&a, "GET", &format!("{base}/api/saves"), None, None, false).0, 401, "needs login");
        let (c, b) = req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"mira","pass":"secret1"}"#.to_vec()), true); assert_eq!(c, 200); let t1 = j(&b)["token"].as_str().unwrap().to_string();
        assert_eq!(req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"mira","pass":"other22"}"#.to_vec()), true).0, 409, "name taken");
        assert_eq!(req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"x","pass":"secret1"}"#.to_vec()), true).0, 400, "bad name");
        assert_eq!(req(&a, "POST", &format!("{base}/api/login"), None, Some(br#"{"user":"mira","pass":"wrong"}"#.to_vec()), true).0, 401);
        let (c, b) = req(&a, "POST", &format!("{base}/api/login"), None, Some(br#"{"user":"mira","pass":"secret1"}"#.to_vec()), true); assert_eq!(c, 200); let t1b = j(&b)["token"].as_str().unwrap().to_string(); assert_ne!(t1, t1b);
        let data = (0..5000u32).flat_map(|i| i.to_le_bytes()).collect::<Vec<u8>>();
        assert_eq!(req(&a, "PUT", &format!("{base}/api/saves/3"), Some(&t1), Some(data.clone()), false).0, 200);
        let (c, got) = req(&a, "GET", &format!("{base}/api/saves/3"), Some(&t1b), None, false); assert_eq!((c, got.len()), (200, data.len())); assert_eq!(got, data);
        let (_, l) = req(&a, "GET", &format!("{base}/api/saves"), Some(&t1), None, false); assert_eq!(j(&l)[0]["slot"], 3); assert_eq!(j(&l)[0]["size"], data.len());
        assert_eq!(req(&a, "PUT", &format!("{base}/api/saves/999"), Some(&t1), Some(vec![1]), false).0, 400);
        assert_eq!(req(&a, "PUT", &format!("{base}/api/saves/1"), Some(&t1), Some(vec![0u8; MAX_BODY + 10]), false).0, 413);
        let (_, b2) = req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"brom","pass":"secret2"}"#.to_vec()), true); let t2 = j(&b2)["token"].as_str().unwrap().to_string();
        assert_eq!(req(&a, "GET", &format!("{base}/api/saves/3"), Some(&t2), None, false).0, 404, "saves are per user");
        let (c, b) = req(&a, "POST", &format!("{base}/api/rooms"), Some(&t1), Some(br#"{"name":"duel","max":2}"#.to_vec()), true); assert_eq!(c, 200); let id = j(&b)["id"].as_str().unwrap().to_string();
        let (_, lst) = req(&a, "GET", &format!("{base}/api/rooms"), Some(&t2), None, false); assert_eq!(j(&lst)[0]["name"], "duel");
        assert_eq!(req(&a, "POST", &format!("{base}/api/rooms/{id}/send"), Some(&t2), Some(br#"{"data":1}"#.to_vec()), true).0, 403, "must join first");
        assert_eq!(req(&a, "POST", &format!("{base}/api/rooms/{id}/join"), Some(&t2), Some(b"{}".to_vec()), true).0, 200);
        assert_eq!(req(&a, "POST", &format!("{base}/api/rooms/{id}/send"), Some(&t2), Some(br#"{"data":{"move":"e4"}}"#.to_vec()), true).0, 200);
        assert_eq!(req(&a, "POST", &format!("{base}/api/rooms/{id}/send"), Some(&t1), Some(br#"{"data":"hi"}"#.to_vec()), true).0, 200);
        let (_, p) = req(&a, "GET", &format!("{base}/api/rooms/{id}/poll?since=0"), Some(&t1), None, false); let pj = j(&p); assert_eq!(pj["messages"].as_array().unwrap().len(), 2); assert_eq!(pj["messages"][0]["from"], "brom"); assert_eq!(pj["messages"][0]["data"]["move"], "e4"); assert_eq!(pj["members"].as_array().unwrap().len(), 2);
        let (_, p2) = req(&a, "GET", &format!("{base}/api/rooms/{id}/poll?since=1"), Some(&t2), None, false); assert_eq!(j(&p2)["messages"].as_array().unwrap().len(), 1);
        let (_, b3) = req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"third","pass":"secret3"}"#.to_vec()), true); let t3 = j(&b3)["token"].as_str().unwrap().to_string();
        assert_eq!(req(&a, "POST", &format!("{base}/api/rooms/{id}/join"), Some(&t3), Some(b"{}".to_vec()), true).0, 409, "room is full");
        assert_eq!(req(&a, "DELETE", &format!("{base}/api/saves/3"), Some(&t1), None, false).0, 200);
        assert_eq!(req(&a, "GET", &format!("{base}/api/saves/3"), Some(&t1), None, false).0, 404);
        // leaderboards
        let b = format!("{base}/api/scores/speedrun");
        let (_, r1) = req(&a, "POST", &b, Some(&t1), Some(br#"{"score":120.5,"mode":"low"}"#.to_vec()), true); assert_eq!(j(&r1)["rank"], 1);
        req(&a, "POST", &b, Some(&t2), Some(br#"{"score":99.0,"mode":"low"}"#.to_vec()), true);
        let (_, r3) = req(&a, "POST", &b, Some(&t1), Some(br#"{"score":150.0,"mode":"low"}"#.to_vec()), true); assert_eq!(j(&r3)["improved"], false); assert_eq!(j(&r3)["best"], 120.5); assert_eq!(j(&r3)["rank"], 2);
        let (_, top) = req(&a, "GET", &format!("{b}?limit=5&mode=low"), Some(&t1), None, false); assert_eq!(j(&top)["top"][0]["user"], "brom"); assert_eq!(j(&top)["top"].as_array().unwrap().len(), 2);
        assert_eq!(req(&a, "POST", &format!("{base}/api/scores/bad%20name"), Some(&t1), Some(br#"{"score":1}"#.to_vec()), true).0, 400);
        // friends
        assert_eq!(req(&a, "POST", &format!("{base}/api/friends"), Some(&t1), Some(br#"{"name":"nobody"}"#.to_vec()), true).0, 404);
        assert_eq!(req(&a, "POST", &format!("{base}/api/friends"), Some(&t1), Some(br#"{"name":"brom"}"#.to_vec()), true).0, 200);
        let (_, f1) = req(&a, "GET", &format!("{base}/api/friends"), Some(&t1), None, false); assert_eq!(j(&f1)[0]["name"], "brom"); assert_eq!(j(&f1)[0]["mutual"], false);
        req(&a, "POST", &format!("{base}/api/friends"), Some(&t2), Some(br#"{"name":"mira"}"#.to_vec()), true); let (_, f2) = req(&a, "GET", &format!("{base}/api/friends"), Some(&t1), None, false); assert_eq!(j(&f2)[0]["mutual"], true);
        // password change, export, admin
        assert_eq!(req(&a, "POST", &format!("{base}/api/password"), Some(&t1), Some(br#"{"old":"nope","new":"newpass1"}"#.to_vec()), true).0, 401);
        assert_eq!(req(&a, "POST", &format!("{base}/api/password"), Some(&t1), Some(br#"{"old":"secret1","new":"newpass1"}"#.to_vec()), true).0, 200);
        assert_eq!(req(&a, "POST", &format!("{base}/api/login"), None, Some(br#"{"user":"mira","pass":"newpass1"}"#.to_vec()), true).0, 200);
        let (_, ex) = req(&a, "GET", &format!("{base}/api/export"), Some(&t1), None, false); assert_eq!(j(&ex)["user"], "mira"); assert_eq!(j(&ex)["scores"][0]["a"], "speedrun");
        assert_eq!(req(&a, "GET", &format!("{base}/api/admin/stats"), None, None, false).0, 403);
        unsafe { std::env::set_var("KILN_ADMIN_TOKEN", "adm1n") }; let ar = |m: &str, path: &str, body: Option<Vec<u8>>| { let mut r = ureq::http::Request::builder().method(m).uri(format!("{base}{path}")).header("X-Admin-Token", "adm1n"); if body.is_some() { r = r.header("Content-Type", "application/json"); } let rq = r.body(body.unwrap_or_default()).unwrap(); let mut resp = a.run(rq).unwrap(); let c = resp.status().as_u16(); (c, resp.body_mut().read_to_vec().unwrap_or_default()) };
        let (c, st1) = ar("GET", "/api/admin/stats", None); assert_eq!(c, 200); assert!(j(&st1)["users"].as_i64().unwrap() >= 3);
        assert_eq!(ar("POST", "/api/admin/reset", Some(br#"{"user":"brom","pass":"reset123"}"#.to_vec())).0, 200); assert_eq!(req(&a, "POST", &format!("{base}/api/login"), None, Some(br#"{"user":"brom","pass":"reset123"}"#.to_vec()), true).0, 200);
        assert_eq!(req(&a, "POST", &format!("{base}/api/delete-account"), Some(&t1), Some(br#"{"pass":"wrong"}"#.to_vec()), true).0, 401);
        assert_eq!(req(&a, "POST", &format!("{base}/api/delete-account"), Some(&t1), Some(br#"{"pass":"newpass1"}"#.to_vec()), true).0, 200); assert_eq!(req(&a, "GET", &format!("{base}/api/me"), Some(&t1), None, false).0, 401); unsafe { std::env::remove_var("KILN_ADMIN_TOKEN") };
        h.stop(); let _ = std::fs::remove_dir_all(&dir);
    }
}
