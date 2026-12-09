use super::*;
use crate::modules::forge::tabs::forge::host::Host;
#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_breakpoint_roundtrip() {
    let (Ok(bin), Ok(proj)) = (std::env::var("KILN_GODOT"), std::env::var("KILN_TEST_PROJECT")) else { return };
    let (bin, proj) = (std::path::PathBuf::from(bin), std::path::PathBuf::from(proj));
    let script = proj.join("kiln_host.gd");
    std::fs::write(&script, include_str!("../../../../../../../../godot/host/kiln_host.gd")).unwrap();
    crate::modules::forge::tabs::forge::host::import_project(&bin, &proj, false).unwrap();
    let d = Dbg::listen(None).unwrap();
    let mut h = Host::start(&bin, &proj, &script, None, Some(d.port)).unwrap();
    let t0 = std::time::Instant::now();
    while !h.is_ready() {
        assert!(t0.elapsed().as_secs() < 40, "host not ready");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    while !d.is_connected() {
        assert!(t0.elapsed().as_secs() < 40, "debugger not connected");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    d.send("breakpoint", vec![Var::Str("res://hello.gd".into()), Var::Int(5), Var::Bool(true)]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let play = h.api("play", "[\"res://hello_scene.tscn\"]");
    let mut entered = false;
    let mut frames = vec![];
    let mut vars: Vec<(String, String)> = vec![];
    let mut want = 0usize;
    let mut asked = false;
    let mut done = false;
    let t1 = std::time::Instant::now();
    while t1.elapsed().as_secs() < 30 && !done {
        if let Ok(m) = d.rx.recv_timeout(std::time::Duration::from_millis(100)) {
            match m.name.as_str() {
                "debug_enter" => {
                    entered = true;
                    d.send("get_stack_dump", vec![]);
                }
                "stack_dump" => {
                    let n = m.data.first().map(|x| x.int()).unwrap_or(0) as usize;
                    for i in 0..n / 3 {
                        frames.push((m.data[1 + i * 3].text(), m.data[2 + i * 3].int(), m.data[3 + i * 3].text()));
                    }
                    if !asked {
                        asked = true;
                        d.send("get_stack_frame_vars", vec![Var::Int(0)]);
                    }
                }
                "stack_frame_vars" => {
                    want = m.data.first().map(|x| x.int()).unwrap_or(0) as usize;
                    if want == 0 {
                        done = true;
                    }
                }
                "stack_frame_var" => {
                    vars.push((m.data[0].text(), m.data[3].show()));
                    if vars.len() >= want {
                        done = true;
                    }
                }
                _ => {}
            }
        }
    }
    assert!(entered, "no debug_enter");
    assert!(frames.iter().any(|f| f.0 == "res://hello.gd" && f.1 == 5), "frames {frames:?}");
    assert!(vars.iter().any(|v| v.0 == "a" && v.1 == "5"), "vars {vars:?}");
    d.send("continue", vec![]);
    let r = play.recv_timeout(std::time::Duration::from_secs(10)).expect("play reply after continue");
    assert!(r.contains("true"), "{r}");
}
