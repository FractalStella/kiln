    use super::*;
    #[test] fn links_and_times() {
        assert_eq!(jam_url("https://itch.io/jam/godot-wild-jam-99/entries").as_deref(), Some("https://itch.io/jam/godot-wild-jam-99")); assert_eq!(jam_url("itch.io/jam/gmtk-2026?x=1").as_deref(), Some("https://itch.io/jam/gmtk-2026"));
        assert_eq!(jam_url("my-jam").as_deref(), Some("https://itch.io/jam/my-jam")); assert_eq!(jam_url("https://example.com/x"), None);
        assert_eq!(parse_dt("2026-11-13 21:00:00"), Some(20770 * 86400 + 21 * 3600)); assert_eq!(parse_dt("2026-11-13"), Some(20770 * 86400)); assert_eq!(parse_dt("2026-11-13 25:00"), None);
        assert_eq!(span(2 * 86400 + 5 * 3600 + 60), "2d 5h"); assert_eq!(span(3700), "1h 1m"); assert!(ics_time(20770 * 86400 + 21 * 3600) == "20261113T210000Z");
    }
    #[test] fn reads_a_jam_page() {
        let html = r#"<html><head><meta content="Godot Wild Jam #99" property="og:title"/><meta content="https://img.itch.zone/x.png" property="og:image"/><title>Godot Wild Jam #99 - itch.io</title></head><body>
            <div class="jam_host_header">Hosted by <a href="https://g.itch.io">Godot Wild Jam</a> · <a href="x">#gwj</a></div><div class="stat_box"><div class="stat_value">1,187</div><div class="stat_label">Joined</div></div>
            <div class="jam_content user_formatted"><h2>Rules</h2><p>The theme is <strong>Roots</strong>!</p><ul><li>Use Godot</li><li>No NSFW content, please keep it family friendly.</li></ul></div>
            <script>I.ViewJam('#view_jam_1', {"start_date":"2026-11-13 21:00:00","voting_end_date":"2026-11-29 21:00:00","id":413704,"end_date":"2026-11-22 21:00:00"})</script></body></html>"#;
        let p = parse_page(html); assert_eq!((p.title.as_str(), p.host.as_str(), p.joined), ("Godot Wild Jam #99", "Godot Wild Jam", 1187));
        assert_eq!((p.start, p.end), (parse_dt("2026-11-13 21:00").unwrap(), parse_dt("2026-11-22 21:00").unwrap())); assert_eq!(p.theme.as_deref(), Some("Roots"));
        let (v, s) = p.nsfw.unwrap(); assert_eq!(v, 3); assert!(s.contains("No NSFW"), "{s}"); assert!(p.rules.contains("• Use Godot"));
        assert_eq!(guess_nsfw("NSFW games are allowed but must be tagged.").unwrap().0, 2); assert_eq!(guess_nsfw("This is an adult jam. Go wild").unwrap().0, 1);
        assert_eq!(guess_theme("Theme: will be announced at the start"), None); assert_eq!(guess_theme("Optional theme: Bones"), Some("Bones".into())); assert_eq!(guess_theme("Theme (optional): Rain"), Some("Rain".into())); assert!(optional_theme("The theme is optional, have fun") && !optional_theme("Theme: Roots")); assert_eq!(guess_theme("Theme: Roots"), Some("Roots".into()));
    }
    #[test] fn focus_picks_priority_then_deadline() {
        let t = 1_000_000; let j = |id, pr, end| Jam { id, priority: pr, start: t - 10, end, status: 1, ..Jam::default() };
        let v = vec![j(1, 2, t + 100), j(2, 3, t + 900), j(3, 3, t + 500), Jam { submitted: t, ..j(4, 4, t + 50) }]; assert_eq!(focus(&v, t).map(|x| x.id), Some(3));
    }
