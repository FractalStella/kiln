#[test]
fn versions() {
    assert!(super::newer("v0.2.0", "0.1.9"));
    assert!(super::newer("1.0.10", "1.0.9"));
    assert!(!super::newer("v0.1.0", "0.1.0"));
    assert!(!super::newer("0.0.9", "0.1.0"));
}
