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
