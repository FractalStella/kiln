use super::*;
#[test]
fn crash_reports_from_games_are_stored() {
    let d = std::env::temp_dir().join(format!("kiln-report-srv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let h = spawn("127.0.0.1:0", &d).unwrap();
    let a = agent();
    let url = format!("http://127.0.0.1:{}/report", h.port);
    let (code, body) = req(&a, "POST", &url, None, Some(br#"{"message":"boom","game":"X"}"#.to_vec()), true);
    assert_eq!(code, 200, "{}", String::from_utf8_lossy(&body));
    assert_eq!(std::fs::read_dir(d.join("reports")).unwrap().count(), 1);
    let (bad, _) = req(&a, "POST", &url, None, Some(b"not json".to_vec()), false);
    assert_eq!(bad, 400);
    let (big, _) = req(&a, "POST", &url, None, Some(vec![b'a'; 70000]), true);
    assert_eq!(big, 400);
    h.stop();
    let _ = std::fs::remove_dir_all(&d);
}
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().http_status_as_error(false).build().into()
}
fn req(a: &ureq::Agent, method: &str, url: &str, token: Option<&str>, body: Option<Vec<u8>>, json_body: bool) -> (u16, Vec<u8>) {
    let tok = token.map(|t| format!("Bearer {t}"));
    let mut r = match (method, body) {
        ("GET", _) => {
            let mut r = a.get(url);
            if let Some(t) = &tok {
                r = r.header("Authorization", t);
            }
            r.call()
        }
        ("DELETE", _) => {
            let mut r = a.delete(url);
            if let Some(t) = &tok {
                r = r.header("Authorization", t);
            }
            r.call()
        }
        ("PUT", Some(b)) => {
            let mut r = a.put(url);
            if let Some(t) = &tok {
                r = r.header("Authorization", t);
            }
            r.send(&b[..])
        }
        (_, Some(b)) => {
            let mut r = a.post(url);
            if let Some(t) = &tok {
                r = r.header("Authorization", t);
            }
            if json_body {
                r = r.header("Content-Type", "application/json");
            }
            r.send(&b[..])
        }
        _ => unreachable!(),
    }
    .expect("request");
    let code = r.status().as_u16();
    let mut out = vec![];
    let _ = r.body_mut().as_reader().read_to_end(&mut out);
    (code, out)
}
fn j(b: &[u8]) -> Value {
    serde_json::from_slice(b).unwrap_or(Value::Null)
}
#[test]
fn accounts_saves_and_rooms() {
    let dir = std::env::temp_dir().join(format!("kiln-server-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let h = spawn("127.0.0.1:0", &dir).expect("start");
    let base = format!("http://127.0.0.1:{}", h.port);
    let a = agent();
    assert_eq!(req(&a, "GET", &format!("{base}/api/health"), None, None, false).0, 200);
    assert_eq!(req(&a, "GET", &format!("{base}/api/saves"), None, None, false).0, 401, "needs login");
    let (c, b) = req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"mira","pass":"secret1"}"#.to_vec()), true);
    assert_eq!(c, 200);
    let t1 = j(&b)["token"].as_str().unwrap().to_string();
    assert_eq!(
        req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"mira","pass":"other22"}"#.to_vec()), true).0,
        409,
        "name taken"
    );
    assert_eq!(
        req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"x","pass":"secret1"}"#.to_vec()), true).0,
        400,
        "bad name"
    );
    assert_eq!(req(&a, "POST", &format!("{base}/api/login"), None, Some(br#"{"user":"mira","pass":"wrong"}"#.to_vec()), true).0, 401);
    let (c, b) = req(&a, "POST", &format!("{base}/api/login"), None, Some(br#"{"user":"mira","pass":"secret1"}"#.to_vec()), true);
    assert_eq!(c, 200);
    let t1b = j(&b)["token"].as_str().unwrap().to_string();
    assert_ne!(t1, t1b);
    let data = (0..5000u32).flat_map(|i| i.to_le_bytes()).collect::<Vec<u8>>();
    assert_eq!(req(&a, "PUT", &format!("{base}/api/saves/3"), Some(&t1), Some(data.clone()), false).0, 200);
    let (c, got) = req(&a, "GET", &format!("{base}/api/saves/3"), Some(&t1b), None, false);
    assert_eq!((c, got.len()), (200, data.len()));
    assert_eq!(got, data);
    let (_, l) = req(&a, "GET", &format!("{base}/api/saves"), Some(&t1), None, false);
    assert_eq!(j(&l)[0]["slot"], 3);
    assert_eq!(j(&l)[0]["size"], data.len());
    assert_eq!(req(&a, "PUT", &format!("{base}/api/saves/999"), Some(&t1), Some(vec![1]), false).0, 400);
    assert_eq!(req(&a, "PUT", &format!("{base}/api/saves/1"), Some(&t1), Some(vec![0u8; MAX_BODY + 10]), false).0, 413);
    let (_, b2) = req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"brom","pass":"secret2"}"#.to_vec()), true);
    let t2 = j(&b2)["token"].as_str().unwrap().to_string();
    assert_eq!(req(&a, "GET", &format!("{base}/api/saves/3"), Some(&t2), None, false).0, 404, "saves are per user");
    let (c, b) = req(&a, "POST", &format!("{base}/api/rooms"), Some(&t1), Some(br#"{"name":"duel","max":2}"#.to_vec()), true);
    assert_eq!(c, 200);
    let id = j(&b)["id"].as_str().unwrap().to_string();
    let (_, lst) = req(&a, "GET", &format!("{base}/api/rooms"), Some(&t2), None, false);
    assert_eq!(j(&lst)[0]["name"], "duel");
    assert_eq!(
        req(&a, "POST", &format!("{base}/api/rooms/{id}/send"), Some(&t2), Some(br#"{"data":1}"#.to_vec()), true).0,
        403,
        "must join first"
    );
    assert_eq!(req(&a, "POST", &format!("{base}/api/rooms/{id}/join"), Some(&t2), Some(b"{}".to_vec()), true).0, 200);
    assert_eq!(
        req(&a, "POST", &format!("{base}/api/rooms/{id}/send"), Some(&t2), Some(br#"{"data":{"move":"e4"}}"#.to_vec()), true).0,
        200
    );
    assert_eq!(req(&a, "POST", &format!("{base}/api/rooms/{id}/send"), Some(&t1), Some(br#"{"data":"hi"}"#.to_vec()), true).0, 200);
    let (_, p) = req(&a, "GET", &format!("{base}/api/rooms/{id}/poll?since=0"), Some(&t1), None, false);
    let pj = j(&p);
    assert_eq!(pj["messages"].as_array().unwrap().len(), 2);
    assert_eq!(pj["messages"][0]["from"], "brom");
    assert_eq!(pj["messages"][0]["data"]["move"], "e4");
    assert_eq!(pj["members"].as_array().unwrap().len(), 2);
    let (_, p2) = req(&a, "GET", &format!("{base}/api/rooms/{id}/poll?since=1"), Some(&t2), None, false);
    assert_eq!(j(&p2)["messages"].as_array().unwrap().len(), 1);
    let (_, b3) = req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"third","pass":"secret3"}"#.to_vec()), true);
    let t3 = j(&b3)["token"].as_str().unwrap().to_string();
    assert_eq!(req(&a, "POST", &format!("{base}/api/rooms/{id}/join"), Some(&t3), Some(b"{}".to_vec()), true).0, 409, "room is full");
    assert_eq!(req(&a, "DELETE", &format!("{base}/api/saves/3"), Some(&t1), None, false).0, 200);
    assert_eq!(req(&a, "GET", &format!("{base}/api/saves/3"), Some(&t1), None, false).0, 404);
    // leaderboards
    let b = format!("{base}/api/scores/speedrun");
    let (_, r1) = req(&a, "POST", &b, Some(&t1), Some(br#"{"score":120.5,"mode":"low"}"#.to_vec()), true);
    assert_eq!(j(&r1)["rank"], 1);
    req(&a, "POST", &b, Some(&t2), Some(br#"{"score":99.0,"mode":"low"}"#.to_vec()), true);
    let (_, r3) = req(&a, "POST", &b, Some(&t1), Some(br#"{"score":150.0,"mode":"low"}"#.to_vec()), true);
    assert_eq!(j(&r3)["improved"], false);
    assert_eq!(j(&r3)["best"], 120.5);
    assert_eq!(j(&r3)["rank"], 2);
    let (_, top) = req(&a, "GET", &format!("{b}?limit=5&mode=low"), Some(&t1), None, false);
    assert_eq!(j(&top)["top"][0]["user"], "brom");
    assert_eq!(j(&top)["top"].as_array().unwrap().len(), 2);
    assert_eq!(req(&a, "POST", &format!("{base}/api/scores/bad%20name"), Some(&t1), Some(br#"{"score":1}"#.to_vec()), true).0, 400);
    // friends
    assert_eq!(req(&a, "POST", &format!("{base}/api/friends"), Some(&t1), Some(br#"{"name":"nobody"}"#.to_vec()), true).0, 404);
    assert_eq!(req(&a, "POST", &format!("{base}/api/friends"), Some(&t1), Some(br#"{"name":"brom"}"#.to_vec()), true).0, 200);
    let (_, f1) = req(&a, "GET", &format!("{base}/api/friends"), Some(&t1), None, false);
    assert_eq!(j(&f1)[0]["name"], "brom");
    assert_eq!(j(&f1)[0]["mutual"], false);
    req(&a, "POST", &format!("{base}/api/friends"), Some(&t2), Some(br#"{"name":"mira"}"#.to_vec()), true);
    let (_, f2) = req(&a, "GET", &format!("{base}/api/friends"), Some(&t1), None, false);
    assert_eq!(j(&f2)[0]["mutual"], true);
    // password change, export, admin
    assert_eq!(
        req(&a, "POST", &format!("{base}/api/password"), Some(&t1), Some(br#"{"old":"nope","new":"newpass1"}"#.to_vec()), true).0,
        401
    );
    assert_eq!(
        req(&a, "POST", &format!("{base}/api/password"), Some(&t1), Some(br#"{"old":"secret1","new":"newpass1"}"#.to_vec()), true).0,
        200
    );
    assert_eq!(req(&a, "POST", &format!("{base}/api/login"), None, Some(br#"{"user":"mira","pass":"newpass1"}"#.to_vec()), true).0, 200);
    let (_, ex) = req(&a, "GET", &format!("{base}/api/export"), Some(&t1), None, false);
    assert_eq!(j(&ex)["user"], "mira");
    assert_eq!(j(&ex)["scores"][0]["a"], "speedrun");
    assert_eq!(req(&a, "GET", &format!("{base}/api/admin/stats"), None, None, false).0, 403);
    unsafe { std::env::set_var("KILN_ADMIN_TOKEN", "adm1n") };
    let ar = |m: &str, path: &str, body: Option<Vec<u8>>| {
        let mut r = ureq::http::Request::builder().method(m).uri(format!("{base}{path}")).header("X-Admin-Token", "adm1n");
        if body.is_some() {
            r = r.header("Content-Type", "application/json");
        }
        let rq = r.body(body.unwrap_or_default()).unwrap();
        let mut resp = a.run(rq).unwrap();
        let c = resp.status().as_u16();
        (c, resp.body_mut().read_to_vec().unwrap_or_default())
    };
    let (c, st1) = ar("GET", "/api/admin/stats", None);
    assert_eq!(c, 200);
    assert!(j(&st1)["users"].as_i64().unwrap() >= 3);
    assert_eq!(ar("POST", "/api/admin/reset", Some(br#"{"user":"brom","pass":"reset123"}"#.to_vec())).0, 200);
    assert_eq!(req(&a, "POST", &format!("{base}/api/login"), None, Some(br#"{"user":"brom","pass":"reset123"}"#.to_vec()), true).0, 200);
    assert_eq!(req(&a, "POST", &format!("{base}/api/delete-account"), Some(&t1), Some(br#"{"pass":"wrong"}"#.to_vec()), true).0, 401);
    assert_eq!(req(&a, "POST", &format!("{base}/api/delete-account"), Some(&t1), Some(br#"{"pass":"newpass1"}"#.to_vec()), true).0, 200);
    assert_eq!(req(&a, "GET", &format!("{base}/api/me"), Some(&t1), None, false).0, 401);
    unsafe { std::env::remove_var("KILN_ADMIN_TOKEN") };
    h.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_admin_page_is_served_and_its_data_needs_the_token() {
    unsafe {
        std::env::set_var("KILN_ADMIN_TOKEN", "test-token-123");
    }
    let d = std::env::temp_dir().join(format!("kiln-admin-srv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let h = spawn("127.0.0.1:0", &d).unwrap();
    let a = agent();
    let base = format!("http://127.0.0.1:{}", h.port);
    let (code, page) = req(&a, "GET", &format!("{base}/admin"), None, None, false);
    assert!(code == 200 && String::from_utf8_lossy(&page).contains("Admin token"));
    let (denied, _) = req(&a, "GET", &format!("{base}/api/admin/users"), None, None, false);
    assert_eq!(denied, 403);
    let (made, _) = req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"mira","pass":"secret99"}"#.to_vec()), true);
    assert_eq!(made, 200);
    let mut reply = a.get(&format!("{base}/api/admin/users")).header("X-Admin-Token", "test-token-123").call().unwrap();
    let list: serde_json::Value = serde_json::from_str(&reply.body_mut().read_to_string().unwrap()).unwrap();
    assert_eq!(list["users"][0]["name"], "mira");
    assert_eq!(list["users"][0]["saves"], 0);
    h.stop();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_websocket_handshake_answer_matches_the_standard_example() {
    assert_eq!(live::accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    assert_eq!(live::base64(b"Ma"), "TWE=");
}

#[test]
fn a_room_message_arrives_over_a_live_socket() {
    use std::io::{Read, Write};
    let d = std::env::temp_dir().join(format!("kiln-live-srv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let h = spawn("127.0.0.1:0", &d).unwrap();
    let a = agent();
    let base = format!("http://127.0.0.1:{}", h.port);
    let (_, body) = req(&a, "POST", &format!("{base}/api/register"), None, Some(br#"{"user":"mira","pass":"secret99"}"#.to_vec()), true);
    let token = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["token"].as_str().unwrap().to_string();
    let (_, body) = req(&a, "POST", &format!("{base}/api/rooms"), Some(&token), Some(br#"{"name":"r"}"#.to_vec()), true);
    let room = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"].as_str().unwrap().to_string();
    let mut socket = std::net::TcpStream::connect(("127.0.0.1", h.live_port)).unwrap();
    socket.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
    write!(
        socket,
        "GET /rooms/{room}?token={token} HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
    )
    .unwrap();
    let mut head = vec![];
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        socket.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    assert!(String::from_utf8_lossy(&head).starts_with("HTTP/1.1 101"));
    let text = br#"{"move":3}"#;
    let mask = [1u8, 2, 3, 4];
    let mut out = vec![0x81, 0x80 | text.len() as u8];
    out.extend_from_slice(&mask);
    out.extend(text.iter().enumerate().map(|(i, c)| c ^ mask[i % 4]));
    socket.write_all(&out).unwrap();
    let mut lead = [0u8; 2];
    socket.read_exact(&mut lead).unwrap();
    assert_eq!(lead[0], 0x81);
    let mut payload = vec![0u8; lead[1] as usize];
    socket.read_exact(&mut payload).unwrap();
    let got: serde_json::Value = serde_json::from_slice(&payload).unwrap();
    assert_eq!((got["from"].as_str(), got["data"]["move"].as_i64()), (Some("mira"), Some(3)));
    h.stop();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn score_rules_refuse_out_of_range_and_flag_jumps() {
    let rules = json!({"run": {"min": 0, "max": 1000, "every_seconds": 5, "jump": 10}});
    assert!(score_problem(&rules, "run", 5000.0, None, None).is_some_and(|p| p.0));
    assert!(score_problem(&rules, "run", 50.0, Some(10.0), Some(1)).is_some_and(|p| p.0));
    assert!(score_problem(&rules, "run", 500.0, Some(10.0), Some(60)).is_some_and(|p| !p.0));
    assert!(score_problem(&rules, "run", 50.0, Some(10.0), Some(60)).is_none());
    assert!(score_problem(&rules, "other", 1e9, None, None).is_none());
}

#[test]
fn rooms_survive_a_restart() {
    let d = std::env::temp_dir().join(format!("kiln-rooms-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let st = State {
        db: Mutex::new(Connection::open_in_memory().unwrap()),
        rooms: Mutex::new(HashMap::new()),
        reports: d.join("reports"),
        data: d.clone(),
        buckets: Mutex::new(HashMap::new()),
    };
    let mut rooms = HashMap::new();
    rooms.insert(
        "ab12".to_string(),
        Room {
            name: "Lobby".into(),
            max: 4,
            members: vec!["sam".into()],
            msgs: vec![(1, "sam".into(), json!("hi"))],
            next: 2,
            last: Instant::now(),
            listeners: vec![],
        },
    );
    save_rooms(&st, &rooms);
    let back = load_rooms(&d);
    assert_eq!(back["ab12"].members, vec!["sam".to_string()]);
    assert_eq!(back["ab12"].msgs[0].2, json!("hi"));
    for _ in 0..5 {
        assert!(allow(&st, "ip", 0.0, 5.0));
    }
    assert!(!allow(&st, "ip", 0.0, 5.0));
    let _ = std::fs::remove_dir_all(&d);
}
