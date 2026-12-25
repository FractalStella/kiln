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
    let frames = frames_of(&data);
    assert_eq!(frames.len(), 2);
    assert_eq!((frames[1].res.as_str(), frames[1].line), ("res://b.gd", 9));
}
