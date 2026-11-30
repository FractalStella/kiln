use super::*;

#[test]
fn b64_matches_the_standard_vectors() {
    for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("foobar", "Zm9vYmFy")] {
        assert_eq!(b64(plain.as_bytes()), coded);
        assert_eq!(unb64_lossy(coded), plain.as_bytes());
    }
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(unb64_lossy(&b64(&all)), all);
    assert_eq!(unb64_lossy("Zm9v\n YmFy"), b"foobar");
}

#[test]
fn xml_escapes() {
    assert_eq!(xml_text("a<b>&\"c"), "a&lt;b&gt;&amp;\"c");
    assert_eq!(xml_attr("a<b>&\"c"), "a&lt;b&gt;&amp;&quot;c");
}

#[test]
fn crc32_matches_the_check_value() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32(b""), 0);
}
