#[test]
fn versions() {
    assert!(super::newer("v0.2.0", "0.1.9"));
    assert!(super::newer("1.0.10", "1.0.9"));
    assert!(!super::newer("v0.1.0", "0.1.0"));
    assert!(!super::newer("0.0.9", "0.1.0"));
}

#[test]
fn beta_versions() {
    assert!(super::newer("0.32.0-beta.2", "0.32.0-beta.1"));
    assert!(super::newer("0.32.0-beta.10", "0.32.0-beta.9"));
    assert!(super::newer("0.32.0", "0.32.0-beta.5"));
    assert!(super::newer("0.32.0-beta.1", "0.31.3"));
    assert!(!super::newer("0.32.0-beta.1", "0.32.0"));
    assert!(!super::newer("0.32.0-beta.1", "0.32.0-beta.1"));
}
