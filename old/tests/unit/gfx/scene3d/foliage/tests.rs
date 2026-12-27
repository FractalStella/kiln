use super::*;
#[test]
fn textures_have_content() {
    for t in ["grass", "leaves", "fern", "flowers", "vine", "bark"] {
        let (px, a) = generate(t, 64);
        let opaque = px.chunks(4).filter(|p| p[3] > 0).count();
        assert!(opaque > 100, "{t}");
        if a {
            assert!(opaque < 64 * 64, "{t} should have holes");
        }
    }
}
