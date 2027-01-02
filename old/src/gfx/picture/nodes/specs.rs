//! What is left of the kinds of nodes: those for a booklet and for the files that the board saves. The rest is in
//! `crates/paint_nodes/`.

pub static SPECS: &[Spec] = &[
    Spec {
        kind: Kind::Print,
        label: "Print check",
        glyph: "measure",
        used_for: NodeUse::Check,
        tip: "What to put right before the booklet is printed",
        wants: "Join a canvas",
        takes: PICTURE_IN,
        gives: &[],
        sets: &[],
    },
    Spec {
        kind: Kind::File,
        label: "Export file",
        glyph: "export",
        used_for: NodeUse::Export,
        tip: "A picture that Export saves, in one size or several",
        wants: "Join a picture to this node first",
        takes: PICTURE_IN,
        gives: &[],
        sets: &[
            tick("1×", true),
            tick("2×", false),
            tick("4×", false),
            tick("A file for each variation", false),
            Set::Words { name: "File name" },
        ],
    },
    Spec {
        kind: Kind::Booklet,
        label: "Export booklet",
        glyph: "booklet",
        used_for: NodeUse::Export,
        tip: "The pages a canvas is joined with, as one file that Export saves",
        wants: "Join a page to this node first",
        takes: &[one("Pages", &[Carries::Page])],
        gives: &[],
        sets: &[
            choice("The kind of file", &["PDF", "PDF to print", "CBZ", "PNG pages"]),
            tick("Keep every pixel", true),
            Set::Words { name: "File name" },
            tick("One ZIP file", false),
        ],
    },
];
