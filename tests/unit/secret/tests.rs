    use super::*;
    #[cfg(unix)] #[test] fn a_stuck_password_tool_is_given_up_on() {
        let mut slow = std::process::Command::new("sleep"); slow.arg("20").stdout(std::process::Stdio::piped());
        let started = Instant::now(); assert!(output_within(slow, Duration::from_millis(150)).is_none()); assert!(started.elapsed() < Duration::from_secs(3));
    }
    #[test] fn plain_values_pass_through_and_hex_round_trips() {
        assert_eq!(open("ghp_plain"), "ghp_plain"); assert_eq!(seal("t", "", ""), ""); assert_eq!(unhex(&hex(b"abc\x00\xff")).unwrap(), b"abc\x00\xff"); assert!(unhex("zz").is_none() && is_sealed("keyring:github") && !is_sealed("ghp_x"));
    }
