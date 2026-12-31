use super::*;

#[test]
fn a_style_keeps_font_and_size() {
    let mut b = Block::new([0.0; 2], Look { font: "kiln/Inter".into(), size: 30.0, ..Look::default() });
    b.rewrite("abc");
    for s in ready() {
        s.put(&mut b);
        assert_eq!((b.look().font.as_str(), b.look().size, b.look().ink), ("kiln/Inter", 30.0, s.look.ink), "{}", s.name);
        assert_eq!(b.effects, s.effects);
    }
    let mine = Style::of(&b, "Mine");
    let mut other = Block::new([0.0; 2], Look::default());
    mine.put(&mut other);
    assert_eq!(other.look().font, "kiln/Inter", "a kept style brings its font");
}
