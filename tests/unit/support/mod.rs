pub(crate) mod gpu;

/// Every piece of text one frame drew, one per line: lets a test check what a page shows.
pub(crate) fn drawn_text(out: &egui::FullOutput) -> String {
    fn walk(shape: &egui::Shape, s: &mut String) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, s)),
            egui::Shape::Text(t) => {
                s.push_str(t.galley.text());
                s.push('\n');
            }
            _ => {}
        }
    }
    let mut s = String::new();
    out.shapes.iter().for_each(|c| walk(&c.shape, &mut s));
    if s.is_empty() {
        s = format!("(no text in {} shapes)", out.shapes.len());
    }
    s
}
