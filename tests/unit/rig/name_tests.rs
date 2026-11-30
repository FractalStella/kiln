#[test]
fn display_names() {
    use super::display_name as d;
    assert_eq!(d("L|Hand Back__0007"), "Hand Back");
    assert_eq!(d("B|B56"), "B56");
    assert_eq!(d("G|CG_witch_psd__0001"), "CG_witch_psd");
    assert_eq!(d("InvBG|Hand Back__0007"), "Hand Back");
    assert_eq!(d("DianeCum"), "DianeCum");
    assert_eq!(d("a|b|c"), "b|c");
    assert_eq!(d("name__v2"), "name__v2");
    assert_eq!(d("__0003"), "__0003");
    assert_eq!(d("Speech: hi|there"), "Speech: hi|there");
}
