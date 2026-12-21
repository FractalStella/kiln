use super::*;
use crate::modules::shared::ide::dap_client::frame;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);
impl std::io::Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Then(std::io::Cursor<Vec<u8>>);
impl std::io::Read for Then {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(b)?;
        if n == 0 {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        Ok(n)
    }
}

fn sent(sink: &Sink) -> Vec<Value> {
    let bytes = sink.0.lock().unwrap().clone();
    let mut r = std::io::BufReader::new(&bytes[..]);
    let mut out = Vec::new();
    while let Some(v) = crate::modules::shared::ide::dap_client::read_message(&mut r) {
        out.push(v);
    }
    out
}

fn wait(s: &mut Session, until: impl Fn(&Session) -> bool) {
    for _ in 0..200 {
        s.pump();
        if until(s) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("timed out");
}

#[test]
fn launch_sends_breakpoints_then_reads_a_stop() {
    let script: Vec<Value> = vec![
        json!({ "type": "response", "request_seq": 1, "command": "initialize", "success": true, "body": {} }),
        json!({ "type": "event", "event": "initialized" }),
        json!({ "type": "event", "event": "output", "body": { "category": "stdout", "output": "a\nb\n" } }),
        json!({ "type": "event", "event": "stopped", "body": { "reason": "breakpoint", "threadId": 7 } }),
        json!({ "type": "response", "request_seq": 6, "command": "stackTrace", "success": true, "body": { "stackFrames": [ { "id": 11, "name": "Main", "line": 5, "column": 3, "source": { "path": "/p/Program.cs" } } ] } }),
        json!({ "type": "response", "request_seq": 8, "command": "scopes", "success": true, "body": { "scopes": [ { "name": "Locals", "variablesReference": 21 } ] } }),
        json!({ "type": "response", "request_seq": 9, "command": "variables", "success": true, "body": { "variables": [ { "name": "x", "value": "3", "type": "int", "variablesReference": 0 } ] } }),
    ];
    let bytes: Vec<u8> = script.iter().flat_map(frame).collect();
    let sink = Sink::default();
    let client = DapClient::over(Box::new(sink.clone()), Box::new(Then(std::io::Cursor::new(bytes))), || {});
    let mut bps = Breakpoints::new();
    bps.insert(
        PathBuf::from("/p/Program.cs"),
        vec![Breakpoint::at(4), Breakpoint { line: 9, condition: "x > 2".into(), ..Default::default() }],
    );
    let mut s = Session::start(client, "coreclr", json!({ "program": "/p/bin/a.dll" }), bps, vec![]);
    wait(&mut s, |s| s.vars.contains_key(&21));
    assert_eq!(s.state, State::Paused);
    assert_eq!(s.thread, 7);
    assert_eq!(s.top().unwrap().line, 4);
    assert_eq!(s.top().unwrap().file, Some(PathBuf::from("/p/Program.cs")));
    assert_eq!(s.vars[&21][0].value, "3");
    assert_eq!(s.output.len(), 2);
    let out = sent(&sink);
    let commands: Vec<&str> = out.iter().map(|v| v["command"].as_str().unwrap()).collect();
    assert_eq!(&commands[..5], &["initialize", "launch", "setBreakpoints", "setExceptionBreakpoints", "configurationDone"]);
    assert_eq!(out[2]["arguments"]["breakpoints"][1]["condition"], json!("x > 2"));
    assert_eq!(out[2]["arguments"]["breakpoints"][0]["line"], json!(5));
    s.step_over();
    assert_eq!(s.state, State::Running);
    assert_eq!(sent(&sink).last().unwrap()["command"], json!("next"));
}

#[test]
fn breakpoint_options_map_to_dap() {
    let b = Breakpoint { line: 0, condition: String::new(), hit: "3".into(), log: "x is {x}".into() };
    assert!(b.special());
    assert_eq!(b.to_dap(), json!({ "line": 1, "hitCondition": "3", "logMessage": "x is {x}" }));
    assert!(!Breakpoint::at(2).special());
}
