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
    let py = plan_for(&dir, Some(&dir.join("a.py"))).unwrap();
    assert!(py.program.to_string_lossy().starts_with("python"));
    assert!(plan_for(&dir, Some(&dir.join("notes.txt"))).is_none());
    assert!(plan_for(&dir, None).is_none());
}

#[test]
fn a_cargo_folder_runs_cargo() {
    let dir = temp("cargo");
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    let plan = plan_for(&dir, None).unwrap();
    assert_eq!(plan.program, PathBuf::from("cargo"));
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
fn short_compiler_lines_become_problems() {
    let root = PathBuf::from("/w");
    let r = short_problem("src/main.rs:3:9: error[E0425]: cannot find value `x`", &root).unwrap();
    assert_eq!((r.line, r.col, r.warn), (2, 8, false));
    assert_eq!(r.file, PathBuf::from("/w/src/main.rs"));
    assert!(r.text.contains("cannot find"));
    let w = short_problem("src/lib.rs:1:1: warning: unused import", &root).unwrap();
    assert!(w.warn);
    assert!(short_problem("Compiling x v0.1.0", &root).is_none());
}
