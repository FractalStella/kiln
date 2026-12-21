use super::*;

fn colours(path: &str, text: &str) -> Vec<(String, Color32)> {
    let syn = syntax_for(Path::new(path)).unwrap();
    let job = highlight_syntax(text, FontId::monospace(13.0), syn);
    assert_eq!(job.text, text, "{path}: text must not change");
    job.sections.iter().map(|s| (job.text[s.byte_range.start.0..s.byte_range.end.0].to_string(), s.format.color)).collect()
}

fn colour_of(list: &[(String, Color32)], word: &str) -> Option<Color32> {
    list.iter().find(|(t, _)| t == word).map(|(_, c)| *c)
}

#[test]
fn formats_are_recognised_by_name_or_extension() {
    for f in ["a.csproj", ".gitignore", "x.toml", "a.json", "m.md", "a.xml", "p.sln"] {
        assert!(syntax_for(Path::new(f)).is_some(), "{f}");
    }
    for f in ["notes.txt", "a.rs", "a.py", "Dockerfile"] {
        assert!(syntax_for(Path::new(f)).is_none(), "{f}");
    }
}

#[test]
fn csproj_gets_tag_and_attribute_colours() {
    let c = colours("a.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <!-- hi -->\n</Project>");
    let tag = colour_of(&c, "Project").unwrap();
    let attr = colour_of(&c, "Sdk").unwrap();
    let value = colour_of(&c, "\"Microsoft.NET.Sdk\"").unwrap();
    let comment = colour_of(&c, "<!-- hi -->").unwrap();
    assert!(tag != attr && attr != value && value != comment);
}

#[test]
fn json_keys_differ_from_values_and_ignore_files_have_comments() {
    let c = colours("a.json", "{\"name\": \"kiln\", \"on\": true}");
    assert!(colour_of(&c, "\"name\"") != colour_of(&c, "\"kiln\""));
    let g = colours(".gitignore", "# build\nbin/\nobj/");
    assert!(colour_of(&g, "# build") != colour_of(&g, "bin"));
}

#[test]
fn markdown_headings_and_code() {
    let c = colours("a.md", "# Title\n\ntext `code` here\n```\nfn x()\n```\n");
    assert!(colour_of(&c, "# Title\n").is_some());
    assert!(colour_of(&c, "`code`").is_some());
}
