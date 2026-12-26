use super::*;

fn frame(method: &str, body: &str) -> Vec<u8> {
    let text = format!("{{\"seq\":1,\"type\":\"request\",\"command\":\"{method}\",\"arguments\":{body}}}");
    format!("Content-Length: {}\r\n\r\n{}", text.len(), text).into_bytes()
}

fn replies(bytes: &[u8]) -> Vec<Value> {
    let mut reader = std::io::BufReader::new(bytes);
    let mut all = vec![];
    while let Some(message) = rpc::read(&mut reader) {
        all.push(message);
    }
    all
}

#[test]
fn initialize_announces_capabilities_and_ready_event() {
    let mut input = frame("initialize", "{}");
    input.extend(frame("setBreakpoints", "{\"source\":{\"path\":\"/tmp/none/a.gd\"},\"breakpoints\":[{\"line\":3}]}"));
    input.extend(frame("threads", "{}"));
    input.extend(frame("disconnect", "{}"));
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl Write for Sink {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    serve(std::io::Cursor::new(input), Sink(shared.clone()));
    let out = replies(&shared.lock().unwrap());
    assert_eq!(out[0]["body"]["supportsConfigurationDoneRequest"], true);
    assert_eq!(out[1]["event"], "initialized");
    assert_eq!(out[2]["body"]["breakpoints"][0]["line"], 3);
    assert_eq!(out[3]["body"]["threads"][0]["name"], "main");
}

#[test]
fn stack_frames_come_from_the_engine_dump() {
    let data = vec![
        Var::Int(6),
        Var::Str("res://a.gd".into()),
        Var::Int(4),
        Var::Str("f".into()),
        Var::Str("res://b.gd".into()),
        Var::Int(9),
        Var::Str("g".into()),
    ];
    let frames = frames_of(&data, None);
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1].at, ("res://b.gd".to_string(), 9, "g".to_string()));
    assert_eq!(frames[1].name.as_deref(), Some("g"));
}

#[test]
fn an_ember_game_is_debugged_in_its_own_words() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(crate::project::godot::GAME_FILE), "config_version=5\n").unwrap();
    let file = dir.path().join("enemy.ember");
    std::fs::write(&file, "class Enemy : Node2D\n\nint health = 100;\n\nvoid hit(int power) {\n    health -= power;\n}\n").unwrap();
    let mut session = Session::new(vec![]);
    session.project = dir.path().to_path_buf();
    // The head of the function goes to its first line that runs, and a line after the last one never stops the game.
    let asked = json!({"source": {"path": file.to_string_lossy()}, "breakpoints": [{"line": 5}, {"line": 40}]});
    let answer = session.set_breakpoints(&asked).unwrap();
    assert_eq!(answer["breakpoints"][0], json!({"verified": true, "line": 6}));
    assert_eq!(answer["breakpoints"][1]["verified"], false);

    let call = vec![Var::Int(3), Var::Str("res://enemy.ember".into()), Var::Int(6), Var::Str("hit".into())];
    session.frames = frames_of(&call, session.ember.as_ref());
    assert_eq!(session.stack_trace()["stackFrames"][0]["name"], "hit");
    let found = [("power".to_string(), LOCALS, Var::Int(3)), ("health".to_string(), MEMBERS, Var::Int(100))];
    let locals = session.in_words(0, &found, LOCALS);
    assert_eq!(locals.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["power"]);
}

#[test]
fn a_mistake_in_ember_is_told_before_the_game_starts() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(crate::project::godot::GAME_FILE), "config_version=5\n").unwrap();
    std::fs::write(dir.path().join("enemy.ember"), "class Enemy : Node2D\n\nint health = helth;\n").unwrap();
    let wrong = Session::new(vec![]).launch(&json!({"project": dir.path().to_string_lossy()})).unwrap_err();
    assert!(wrong.to_string().contains("enemy.ember:3"), "{wrong}");
}

#[test]
fn what_the_game_prints_is_shown() {
    let mut session = Session::new(vec![]);
    let texts = Var::Arr(vec![Var::Str("hello".into()), Var::Str("went wrong".into())]);
    session.take(Msg { name: "output".into(), data: vec![texts, Var::Arr(vec![Var::Int(0), Var::Int(1)])] });
    let shown = replies(&session.out);
    assert_eq!((&shown[0]["body"]["category"], &shown[0]["body"]["output"]), (&json!("stdout"), &json!("hello\n")));
    assert_eq!((&shown[1]["body"]["category"], &shown[1]["body"]["output"]), (&json!("stderr"), &json!("went wrong\n")));
}

/// The events of a session whose game stops with code 3 without a connection.
fn events_of_a_stop(was_connected: bool) -> Vec<Value> {
    let (shell, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
    let mut session = Session::new(vec![]);
    session.dbg = Dbg::listen(None);
    session.synced = was_connected;
    session.child = Some(crate::quiet_command::quiet_command(shell).args([flag, "exit 3"]).spawn().unwrap());
    let end = Instant::now() + Duration::from_secs(20);
    while session.child.is_some() && Instant::now() < end {
        session.poll();
        std::thread::sleep(Duration::from_millis(5));
    }
    replies(&session.out)
}
#[test]
fn a_game_that_stops_before_it_connects_ends_the_session() {
    let shown = events_of_a_stop(false);
    let names: Vec<&str> = shown.iter().filter_map(|m| m["event"].as_str()).collect();
    assert_eq!(names, ["output", "exited", "terminated"]);
    assert_eq!(shown[1]["body"]["exitCode"], 3);
}
#[test]
fn a_game_that_quits_after_closing_its_connection_still_tells_its_exit_code() {
    let shown = events_of_a_stop(true);
    let names: Vec<&str> = shown.iter().filter_map(|m| m["event"].as_str()).collect();
    assert_eq!(names, ["exited", "terminated"]);
    assert_eq!(shown[0]["body"]["exitCode"], 3);
}
