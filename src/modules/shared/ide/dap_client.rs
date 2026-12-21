use anyhow::Context as _;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{self, Receiver};

pub fn frame(v: &Value) -> Vec<u8> {
    let body = v.to_string();
    let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    out.extend_from_slice(body.as_bytes());
    out
}

pub fn read_message<R: BufRead>(r: &mut R) -> Option<Value> {
    let mut len: usize = 0;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let text = line.trim();
        if text.is_empty() {
            if len > 0 {
                break;
            }
            continue;
        }
        if let Some(v) = text.to_ascii_lowercase().strip_prefix("content-length:") {
            len = v.trim().parse().ok()?;
        }
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    Response { command: String, success: bool, message: String, body: Value, seq: i64 },
    Event { event: String, body: Value },
    Request { command: String, seq: i64, args: Value },
    Closed,
}

pub fn classify(v: &Value) -> Option<Msg> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    match v.get("type")?.as_str()? {
        "response" => Some(Msg::Response {
            command: s("command"),
            success: v.get("success").and_then(|x| x.as_bool()).unwrap_or(false),
            message: s("message"),
            body: v.get("body").cloned().unwrap_or(Value::Null),
            seq: v.get("request_seq").and_then(|x| x.as_i64()).unwrap_or(0),
        }),
        "event" => Some(Msg::Event { event: s("event"), body: v.get("body").cloned().unwrap_or(Value::Null) }),
        "request" => Some(Msg::Request {
            command: s("command"),
            seq: v.get("seq").and_then(|x| x.as_i64()).unwrap_or(0),
            args: v.get("arguments").cloned().unwrap_or(Value::Null),
        }),
        _ => None,
    }
}

pub struct DapClient {
    child: Option<Child>,
    input: Box<dyn Write + Send>,
    seq: i64,
    rx: Receiver<Msg>,
    pub sent: HashMap<i64, String>,
}

impl DapClient {
    pub fn spawn(
        program: PathBuf,
        args: &[String],
        env: Vec<(String, String)>,
        wake: impl Fn() + Send + 'static,
    ) -> anyhow::Result<DapClient> {
        let mut command = crate::quiet_command::quiet_command(&program);
        command.args(args).envs(env).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = command.spawn().map_err(|e| anyhow::anyhow!("{}: {e}", program.display()))?;
        let stdin: ChildStdin = child.stdin.take().context("no stdin")?;
        let stdout = child.stdout.take().context("no stdout")?;
        let mut client = DapClient::over(Box::new(stdin), Box::new(stdout), wake);
        client.child = Some(child);
        Ok(client)
    }

    pub fn over(input: Box<dyn Write + Send>, output: Box<dyn Read + Send>, wake: impl Fn() + Send + 'static) -> DapClient {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            while let Some(v) = read_message(&mut reader) {
                if let Some(m) = classify(&v) {
                    if tx.send(m).is_err() {
                        break;
                    }
                    wake();
                }
            }
            let _ = tx.send(Msg::Closed);
            wake();
        });
        DapClient { child: None, input, seq: 0, rx, sent: HashMap::new() }
    }

    pub fn request(&mut self, command: &str, arguments: Value) -> i64 {
        self.seq += 1;
        let v = json!({ "seq": self.seq, "type": "request", "command": command, "arguments": arguments });
        let _ = self.input.write_all(&frame(&v));
        let _ = self.input.flush();
        self.sent.insert(self.seq, command.to_string());
        self.seq
    }

    pub fn respond(&mut self, request_seq: i64, command: &str, body: Value) {
        self.seq += 1;
        let v =
            json!({ "seq": self.seq, "type": "response", "request_seq": request_seq, "success": true, "command": command, "body": body });
        let _ = self.input.write_all(&frame(&v));
        let _ = self.input.flush();
    }

    pub fn poll(&mut self) -> Vec<Msg> {
        let mut out = Vec::new();
        while let Ok(m) = self.rx.try_recv() {
            out.push(m);
        }
        out
    }

    pub fn kill(&mut self) {
        if let Some(c) = &mut self.child {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.child = None;
    }
}

impl Drop for DapClient {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/shared/ide/dap_client/tests.rs"]
mod tests;
