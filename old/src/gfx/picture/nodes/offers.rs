//! What is left of the menu that adds nodes. The rest is in `crates/paint_nodes/`.

pub static GROUPS: &[Group] = &[
    Group { name: "Check", offers: &[node(Kind::Print, "What to fix before printing", "booklet dpi bleed")] },
    Group {
        name: "Export",
        icon: "export",
        what: "A picture or booklet as a file",
        offers: &[
            node(Kind::File, "Save as a file, in several sizes", "save output png icon 2x"),
            node(Kind::Booklet, "All pages in one file", "save output pdf cbz book comic"),
        ],
    },
];
