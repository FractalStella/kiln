    use super::*;
    #[test] fn parses_all_event_kinds() {
        let v: Value = serde_json::from_str(r#"[{"frame":1,"event":{"type":"pointer_move","x":10,"y":20}},{"frame":2,"event":{"type":"pointer_down","button":"primary"}},{"frame":3,"event":{"type":"pointer_up"}},
            {"frame":4,"event":{"type":"scroll","dy":-30}},{"frame":5,"event":{"type":"key","key":"Z","modifiers":["ctrl"]}},{"frame":6,"event":{"type":"text","text":"hi"}},{"frame":7,"event":{"type":"drag","from":[1,2],"to":[11,12],"steps":5}},{"frame":30,"event":{"type":"shot","path":"/x.png"}}]"#).unwrap();
        let mut s = Script::parse(&v).unwrap(); assert_eq!(s.end_frame, 30);
        let mut raw = RawInput::default(); s.inject(2, &mut raw, Vec2::new(100.0, 100.0)); assert_eq!(raw.events.len(), 2); assert!(matches!(raw.events[1], Event::PointerButton { pressed: true, pos, .. } if pos == Pos2::new(10.0, 20.0)));
        let mut raw = RawInput::default(); s.inject(5, &mut raw, Vec2::new(100.0, 100.0)); assert!(raw.events.iter().any(|e| matches!(e, Event::ModifiersChanged(m) if m.ctrl && m.command))); assert!(raw.events.iter().any(|e| matches!(e, Event::Key { pressed: true, .. })));
        assert_eq!(s.shots_at(30).len(), 1);
    }
    #[test] fn double_click_is_two_clicks() {
        let s = Script::parse(&serde_json::json!([{"frame":10,"event":{"type":"double_click","x":5,"y":6}}])).unwrap();
        let presses = s.events.iter().filter(|e| matches!(e.1, Event::PointerButton { pressed: true, .. })).count(); assert_eq!(presses, 2); assert_eq!(s.end_frame, 14);
    }
    #[test] fn rejects_bad_input() { assert!(Script::parse(&serde_json::json!([{"frame":1,"event":{"type":"nope"}}])).is_err()); assert!(Script::parse(&serde_json::json!([{"frame":1,"event":{"type":"key","key":"NotAKey"}}])).is_err()); }
