use super::*;
fn classes(s: &str) -> Vec<(Tok, &str)> {
    tokenize(s).into_iter().filter(|(t, _)| *t != Tok::Plain).map(|(t, r)| (t, &s[r])).collect()
}
#[test]
fn tokens() {
    let c = classes("uniform vec4 albedo : source_color = vec4(1.0); // hi\nfloat x = floor(2) + 3;");
    assert!(c.contains(&(Tok::Keyword, "uniform")) && c.contains(&(Tok::Type, "vec4")) && c.contains(&(Tok::Hint, "source_color")));
    assert!(
        c.contains(&(Tok::Number, "1.0"))
            && c.contains(&(Tok::Comment, "// hi"))
            && c.contains(&(Tok::Func, "floor"))
            && c.contains(&(Tok::Number, "3"))
    );
    assert!(!c.iter().any(|(_, s)| *s == "albedo" || *s == "x"));
}
#[test]
fn covers_text() {
    let s = "void vertex() {\n\tVERTEX.y += 1.5;\n}\n";
    let t = tokenize(s);
    assert_eq!(t.iter().map(|(_, r)| r.len()).sum::<usize>(), s.len());
}
