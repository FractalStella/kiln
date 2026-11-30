#[test]
fn slug_collapses_runs() {
    assert_eq!(super::slug("Clouds / fbm"), "clouds_fbm");
    assert_eq!(super::slug("  "), "texture");
    assert_eq!(super::slug("Leaf cluster (bush / canopy)"), "leaf_cluster_bush_canopy");
}
