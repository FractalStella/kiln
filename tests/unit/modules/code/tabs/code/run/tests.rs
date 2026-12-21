use super::*;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kiln_code_run_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_csproj_folder_runs_the_project() {
    let dir = temp("csproj");
    std::fs::write(dir.join("Aoc.csproj"), "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>").unwrap();
    let plan = plan_for(&dir, Some(&dir.join("Day01.cs"))).unwrap();
    assert_eq!(plan.args[0], "run");
    assert_eq!(plan.args[1], "--project");
    assert!(plan.args[2].ends_with("Aoc.csproj"));
    assert!(plan.dotnet);
}

#[test]
fn a_loose_file_runs_by_its_kind() {
    let dir = temp("loose");
    let cs = plan_for(&dir, Some(&dir.join("hello.cs"))).unwrap();
    assert_eq!(cs.args[0], "run");
    assert!(cs.args[1].ends_with("hello.cs"));
    assert!(plan_for(&dir, Some(&dir.join("a.py"))).is_none());
    assert!(plan_for(&dir, Some(&dir.join("notes.txt"))).is_none());
    assert!(plan_for(&dir, None).is_none());
}

#[test]
fn build_errors_and_file_line_col_become_spots() {
    let dir = temp("spots");
    std::fs::write(dir.join("Program.cs"), "x").unwrap();
    let msbuild = format!("{}(3,5): error CS1002: ; expected [{}]", dir.join("Program.cs").display(), dir.join("A.csproj").display());
    assert_eq!(spot_in(&msbuild, &dir), Some((dir.join("Program.cs"), 2, 4)));
    let rust = "  --> Program.cs:10:2";
    assert_eq!(spot_in(rust, &dir), Some((dir.join("Program.cs"), 9, 1)));
    assert_eq!(spot_in("all good", &dir), None);
    assert_eq!(spot_in("missing.cs:1:1", &dir), None);
}

#[test]
fn solutions_and_nested_projects_are_found() {
    let dir = temp("nested");
    std::fs::create_dir_all(dir.join("Zirk").join("Controllers")).unwrap();
    std::fs::create_dir_all(dir.join("Tests")).unwrap();
    std::fs::write(dir.join("Zirk.sln"), "").unwrap();
    std::fs::write(dir.join("Zirk").join("Zirk.csproj"), "<Project><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>")
        .unwrap();
    std::fs::write(dir.join("Tests").join("Tests.csproj"), "<Project />").unwrap();
    assert_eq!(find_project(&dir), Some(dir.join("Zirk.sln")));
    let file = dir.join("Zirk").join("Controllers").join("Auth.cs");
    assert_eq!(find_csproj_for(&dir, Some(&file)), Some(dir.join("Zirk").join("Zirk.csproj")));
    assert_eq!(find_csproj_for(&dir, None), Some(dir.join("Zirk").join("Zirk.csproj")));
    let plan = plan_for(&dir, Some(&file)).unwrap();
    assert!(plan.args[2].ends_with("Zirk.csproj"));
    std::fs::remove_file(dir.join("Zirk.sln")).unwrap();
    assert_eq!(find_project(&dir), Some(dir.join("Tests").join("Tests.csproj")));
}

#[cfg(unix)]
#[test]
fn all_output_is_read_before_a_finished_program_is_reported() {
    for _ in 0..30 {
        let plan = Plan {
            program: PathBuf::from("sh"),
            args: vec!["-c".into(), "i=0; while [ $i -lt 200 ]; do echo line$i; i=$((i+1)); done".into()],
            dir: std::env::temp_dir(),
            dotnet: false,
            label: "sh".into(),
        };
        let mut run = Runner::start(&plan, None, || {}).expect("sh starts");
        let started = std::time::Instant::now();
        let mut lines: Vec<String> = vec![];
        loop {
            lines.extend(run.take_lines());
            if run.finished().is_some() {
                lines.extend(run.take_lines());
                break;
            }
            assert!(started.elapsed().as_secs() < 20, "the program never finished");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(lines.len(), 200, "lost lines: got {}", lines.len());
    }
}

#[cfg(unix)]
#[test]
fn an_interactive_run_shows_its_prompt_and_reads_what_is_typed() {
    let plan = Plan {
        program: PathBuf::from("sh"),
        args: vec!["-c".into(), "printf 'Name: '; read x; echo \"Hello $x\"".into()],
        dir: std::env::temp_dir(),
        dotnet: false,
        label: "ask".into(),
    };
    let mut run = Runner::start_interactive(&plan, || {}).unwrap();
    let waited = Instant::now();
    while !run.partial().contains("Name:") && waited.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(run.partial().contains("Name:"), "the prompt without a line end must show");
    assert!(run.accepts_input());
    run.send_line("Ada");
    let mut lines = vec![];
    let waited = Instant::now();
    while run.finished().is_none() && waited.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    lines.extend(run.take_lines());
    assert!(lines.iter().any(|l| l.contains("Hello Ada")), "{lines:?}");
}

#[cfg(unix)]
#[test]
fn a_run_in_a_console_shows_the_output_and_the_exit_line_and_waits() {
    let plan = Plan {
        program: PathBuf::from("sh"),
        args: vec!["-c".into(), "echo Total: 42; exit 3".into()],
        dir: std::env::temp_dir(),
        dotnet: false,
        label: "tally".into(),
    };
    let mut term = crate::ui::code::terminal::Terminal::start_with(&plan.dir, terminal_command(&plan), || {}).unwrap();
    let waited = Instant::now();
    while !term.text().contains("exited with code") && waited.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let text = term.text();
    assert!(text.contains("Total: 42") && text.contains("tally exited with code 3."), "{text}");
    assert!(term.alive(), "the console waits for a key");
    term.send(b"\n");
    let waited = Instant::now();
    while term.alive() && waited.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!term.alive());
}
