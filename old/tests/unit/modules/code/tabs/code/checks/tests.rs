use super::*;

#[test]
fn trx_results_are_read() {
    let xml = r#"<TestRun><Results>
<UnitTestResult executionId="1" testName="Calc.Tests.Adds" outcome="Passed" />
<UnitTestResult executionId="2" testName="Calc.Tests.Divides(by: 0)" outcome="Failed"><Output><ErrorInfo><Message>Expected &lt;1&gt; got 2</Message></ErrorInfo></Output></UnitTestResult>
<UnitTestResult executionId="3" testName="Later" outcome="NotExecuted"></UnitTestResult>
</Results></TestRun>"#;
    let r = parse_trx(xml);
    assert_eq!(r.len(), 3);
    assert!(r[0].passed);
    assert!(!r[1].passed);
    assert_eq!(r[1].message, "Expected <1> got 2");
    assert!(r[2].skipped);
    assert_eq!(method_of(&r[1].name), "Divides");
}

#[test]
fn test_methods_are_found_by_name() {
    let text = "public class T\n{\n    [Fact]\n    public void Adds()\n    {\n        Adds2();\n    }\n}\n";
    assert_eq!(find_method(text, "Adds"), Some(3));
    assert_eq!(find_method(text, "Missing"), None);
}

#[test]
fn another_folder_drops_what_was_asked_about_the_old_one() {
    let mut code = Code::new();
    code.checks.blame_on = true;
    code.checks.problems.push("old".into());
    code.checks.scripts_job = Some(background::start(|| vec!["res://test_old.gd".to_string()]));
    assert!(code.tests_running());
    code.forget_checks();
    assert!(!code.tests_running() && code.checks.problems.is_empty() && code.checks.blame_on);
}

#[test]
fn a_second_problem_does_not_hide_the_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut code = Code::new();
    code.root = Some(dir.path().to_path_buf());
    code.checks.problems.push("Could not run the tests: no dotnet".into());
    code.run_scripts(vec!["res://test_a.gd".into()]);
    assert_eq!(code.checks.problems.len(), 2, "{:?}", code.checks.problems);
    assert!(code.checks.no_tests.is_none());
}

#[test]
fn finding_no_tests_is_no_problem() {
    let dir = tempfile::tempdir().unwrap();
    let mut code = Code::new();
    code.root = Some(dir.path().to_path_buf());
    code.run_scripts(vec![]);
    assert!(code.checks.problems.is_empty() && code.checks.no_tests == Some(NO_TESTS));
}
