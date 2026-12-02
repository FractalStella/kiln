use super::*;

#[test]
fn frames_round_trip() {
    let v = json!({ "seq": 1, "type": "event", "event": "output", "body": { "output": "héllo\n" } });
    let bytes = frame(&v);
    let mut r = std::io::BufReader::new(&bytes[..]);
    assert_eq!(read_message(&mut r), Some(v));
    assert_eq!(read_message(&mut r), None);
}

#[test]
fn messages_are_classified() {
    let r = classify(&json!({ "type": "response", "request_seq": 4, "command": "threads", "success": true, "body": { "threads": [] } }))
        .unwrap();
    assert!(matches!(r, Msg::Response { seq: 4, success: true, .. }));
    let e = classify(&json!({ "type": "event", "event": "stopped", "body": { "threadId": 1 } })).unwrap();
    assert!(matches!(e, Msg::Event { ref event, .. } if event == "stopped"));
    assert!(classify(&json!({ "type": "other" })).is_none());
}
