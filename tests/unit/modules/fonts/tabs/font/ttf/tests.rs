use super::*;
use ab_glyph::Font;
#[test]
fn written_font_parses_and_maps_characters() {
    let sq = |x: i16, w: i16| {
        vec![Pt { x, y: 0, on: true }, Pt { x, y: 700, on: true }, Pt { x: x + w, y: 700, on: true }, Pt { x: x + w, y: 0, on: true }]
    };
    let curvy = vec![
        Pt { x: 50, y: 0, on: true },
        Pt { x: 50, y: 500, on: false },
        Pt { x: 450, y: 500, on: false },
        Pt { x: 450, y: 0, on: true },
    ];
    let glyphs = vec![
        Glyph { ch: 'B', advance: 600, contours: vec![sq(50, 400)] },
        Glyph { ch: 'A', advance: 620, contours: vec![sq(40, 500), vec![Pt { x: 0, y: 0, on: true }]] },
        Glyph { ch: ' ', advance: 280, contours: vec![] },
        Glyph { ch: 'é', advance: 500, contours: vec![curvy] },
        Glyph { ch: 'Ω', advance: 700, contours: vec![sq(60, 560)] },
        Glyph { ch: '\u{1F600}', advance: 900, contours: vec![sq(60, 700)] },
    ];
    let bytes = build(
        &Info {
            family: "Kiln Test",
            author: "Someone",
            notice: "",
            ascender: 800,
            descender: -250,
            line_gap: 100,
            cap_height: 700,
            x_height: 480,
        },
        glyphs,
        &[(vec!['A', 'B'], 'Ω'), (vec!['A', 'Z'], 'Ω')],
        // Z is not in the font, so its pair is left out.
        &[('B', 'A', 30), ('A', 'Ω', -45), ('A', 'Z', -10), ('A', 'B', -80)],
    );
    assert_eq!(checksum(&bytes), 0xB1B0_AFBA);
    let nt = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    let rec = (0..nt).map(|i| &bytes[12 + 16 * i..28 + 16 * i]).find(|r| &r[..4] == b"GSUB").expect("GSUB");
    let at = u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]) as usize;
    let u = |o: usize| u16::from_be_bytes([bytes[at + o], bytes[at + o + 1]]) as usize;
    let sub = u(8) + u(u(8) + 2) + 8;
    assert_eq!((u(sub), u(sub + 4)), (1, 1));
    let (cov, set) = (sub + u(sub + 2), sub + u(sub + 6));
    assert_eq!((u(cov), u(cov + 2), u(cov + 4)), (1, 1, 2));
    let lig = set + u(set + 2);
    assert_eq!((u(set), u(lig), u(lig + 2), u(lig + 4)), (1, 5, 2, 3));
    if let Ok(p) = std::env::var("KILN_FONT_OUT") {
        std::fs::write(p, &bytes).unwrap();
    }
    let font = ab_glyph::FontRef::try_from_slice(&bytes).expect("parses");
    assert_eq!(font.units_per_em(), Some(1000.0));
    assert_eq!(font.glyph_count(), 7);
    for (c, adv) in [('A', 620.0), ('B', 600.0), (' ', 280.0), ('é', 500.0), ('Ω', 700.0), ('\u{1F600}', 900.0)] {
        let id = font.glyph_id(c);
        assert_ne!(id.0, 0, "{c}");
        assert_eq!(font.h_advance_unscaled(id), adv, "{c}");
    }
    assert_eq!(font.glyph_id('Z').0, 0);
    for (a, b, by) in [('A', 'B', -80.0), ('B', 'A', 30.0), ('A', 'Ω', -45.0), ('B', 'Ω', 0.0)] {
        assert_eq!(font.kern_unscaled(font.glyph_id(a), font.glyph_id(b)), by, "{a}{b}");
    }
    let names: Vec<&[u8]> = (0..nt).map(|i| &bytes[12 + 16 * i..16 + 16 * i]).collect();
    assert!(names.is_sorted(), "a reader searches the tables by halves");
    let o = font.outline(font.glyph_id('A')).expect("outline");
    assert_eq!((o.bounds.min.x, o.bounds.max.x), (40.0, 540.0));
    assert!(font.outline(font.glyph_id('é')).is_some());
    assert!(font.outline(font.glyph_id(' ')).is_none());
    assert_eq!(font.ascent_unscaled(), 800.0);
    assert_eq!(font.descent_unscaled(), -250.0);
}
/// The line height is the one that was set; only what Windows cuts at follows the drawings. The name for PostScript is
/// plain and short, and the longest ligature is known.
#[test]
fn the_heights_the_name_and_the_context_are_right() {
    let tall = |ch| Glyph {
        ch,
        advance: 600,
        contours: vec![vec![Pt { x: 0, y: -400, on: true }, Pt { x: 0, y: 1100, on: true }, Pt { x: 300, y: 0, on: true }]],
    };
    let info =
        Info { family: "春", author: "", notice: "Borrowed", ascender: 800, descender: -250, line_gap: 0, cap_height: 700, x_height: 480 };
    let bytes = build(&info, "abcd".chars().map(tall).collect(), &[(vec!['a', 'b', 'c'], 'd')], &[('a', 'b', 5)]);
    let font = ab_glyph::FontRef::try_from_slice(&bytes).unwrap();
    assert_eq!((font.ascent_unscaled(), font.descent_unscaled()), (800.0, -250.0));
    let nt = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    let at = (0..nt).map(|i| &bytes[12 + 16 * i..28 + 16 * i]).find(|r| &r[..4] == b"OS/2").unwrap();
    let at = u32::from_be_bytes([at[8], at[9], at[10], at[11]]) as usize;
    let u = |o: usize| u16::from_be_bytes([bytes[at + o], bytes[at + o + 1]]);
    assert_eq!((u(68), u(74), u(76), u(94)), (800, 1100, 400, 3));
    assert!(bytes.windows(16).any(|w| w == utf16("Borrowed")));
    assert_eq!((ps_name("My Font 2").as_str(), ps_name("春 夏").as_str()), ("MyFont2-Regular", "u6625u590F-Regular"));
    assert_eq!(ps_name(&"Long".repeat(40)).len(), PS_NAME);
}
