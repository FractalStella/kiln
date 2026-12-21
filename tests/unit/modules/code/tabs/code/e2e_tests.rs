use super::*;

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kiln_code_e2e_{name}_{}", std::process::id())).join("Tally");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Parsing")).unwrap();
    std::fs::write(dir.join("Tally.csproj"), sample::CSPROJ).unwrap();
    std::fs::write(dir.join("Program.cs"), sample::PROGRAM).unwrap();
    std::fs::write(dir.join("Parsing").join("Lexer.cs"), sample::LEXER).unwrap();
    dir
}

fn have_dotnet() -> bool {
    crate::csharp::setup().is_some_and(|s| s.dotnet_binary().is_file())
}

fn spin(code: &mut Code, ctx: &egui::Context, seconds: u64, done: impl Fn(&Code) -> bool) -> bool {
    let end = std::time::Instant::now() + Duration::from_secs(seconds);
    while std::time::Instant::now() < end {
        code.pump_runner();
        code.pump_debug(ctx);
        code.pump_cs(ctx);
        if done(code) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

#[test]
#[ignore = "needs the .NET SDK (KILN_CSHARP_DATA)"]
fn e2e_code_runs_a_console_project() {
    if !have_dotnet() {
        return;
    }
    let dir = project("run");
    let ctx = egui::Context::default();
    let mut c = Code::new();
    c.open_folder(dir.clone());
    c.open_file(&dir.join("Program.cs"), None);
    c.run(&ctx);
    assert!(spin(&mut c, &ctx, 240, |c| !c.running()), "{:?}", c.output);
    let text = c.term.as_ref().map(|t| t.text()).unwrap_or_default();
    assert!(text.contains("Total: 43 42"), "{text}");
    assert!(text.contains("exited with code 0"), "{text}");
}

#[test]
#[ignore = "needs the .NET SDK and downloads netcoredbg"]
fn e2e_code_debugs_to_a_breakpoint_and_reads_a_variable() {
    if !have_dotnet() {
        return;
    }
    let dir = project("debug");
    let ctx = egui::Context::default();
    let mut c = Code::new();
    c.open_folder(dir.clone());
    c.open_file(&dir.join("Program.cs"), None);
    c.dbg.bps.insert(dir.join("Program.cs"), vec![crate::modules::shared::ide::debug::Breakpoint::at(9)]);
    c.debug_start(&ctx);
    let paused = spin(&mut c, &ctx, 400, |c| {
        c.dbg.session.as_ref().is_some_and(|s| s.state == crate::modules::shared::ide::debug::State::Paused && !s.vars.is_empty())
    });
    assert!(paused, "{:?}", c.output);
    let s = c.dbg.session.as_ref().unwrap();
    assert_eq!(s.top().unwrap().line, 9);
    let all: Vec<&crate::modules::shared::ide::debug::Var> = s.vars.values().flatten().collect();
    assert!(all.iter().any(|v| v.name == "total" && v.value == "43"), "{all:?}");
    c.dbg.session.as_mut().unwrap().step_over();
    assert!(spin(&mut c, &ctx, 60, |c| c
        .dbg
        .session
        .as_ref()
        .is_some_and(|s| s.state == crate::modules::shared::ide::debug::State::Paused && s.top().is_some_and(|f| f.line == 10))));
    c.debug_stop();
}

#[test]
#[ignore = "needs the .NET SDK and the C# language server (KILN_CSHARP_DATA)"]
fn e2e_code_shows_csharp_errors_and_completes() {
    if !crate::csharp::setup().is_some_and(|s| s.dotnet_binary().is_file() && s.language_server().is_file()) {
        return;
    }
    let dir = project("lsp");
    let ctx = egui::Context::default();
    let mut c = Code::new();
    c.open_folder(dir.clone());
    c.open_file(&dir.join("Program.cs"), None);
    c.docs[c.cur].text = c.docs[c.cur].text.replace("var x = total - 1;", "var x = tota - 1;");
    assert!(spin(&mut c, &ctx, 300, |c| c.docs[c.cur].diags.iter().any(|d| d.msg.contains("CS0103"))), "{:?}", c.cs_status());
    assert!(c.problems().iter().any(|p| p.text.contains("CS0103")));
}
