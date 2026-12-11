use super::*;
#[test]
fn instances_get_tags_args_and_the_debugger() {
    let o = RunOpts { keep_server: true, tags: "demo, hard".into(), args: "--lvl 3".into(), ..Default::default() };
    let a = instance_args(Path::new("/p"), "res://m.tscn", &o, Some(6007), 1);
    assert!(a.windows(2).any(|w| w[0] == "--remote-debug" && w[1] == "tcp://127.0.0.1:6007"));
    let dash = a.iter().position(|x| x == "--").unwrap();
    assert_eq!(&a[dash + 1..], ["--kiln-feature=demo", "--kiln-feature=hard", "--lvl", "3"]);
    assert!(a.contains(&"140,120".to_string()));
}
#[test]
fn only_errors_stop_the_run() {
    assert!(is_error_stop("Invalid get index"));
    assert!(!is_error_stop("Breakpoint"));
    assert!(!is_error_stop(""));
}
#[test]
fn the_host_gets_the_debug_draw_switch() {
    let o = RunOpts { debug_draw: true, collisions: true, ..Default::default() };
    let j = host_json(&o);
    assert_eq!(j["debug_draw"], true);
    assert_eq!(j["collisions"], true);
    assert_eq!(j["paths"], false);
}
