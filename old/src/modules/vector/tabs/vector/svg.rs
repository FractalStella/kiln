use super::model::*;
use eframe::egui::vec2;

fn colour(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}
fn n(x: f32) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
use crate::util::text::xml_attr as escape;

pub fn path_data(shape: &Shape) -> String {
    let mut d = String::new();
    for s in &shape.subs {
        let Some(first) = s.anchors.first() else { continue };
        d += &format!("M{} {}", n(first.p[0]), n(first.p[1]));
        for k in 0..segments(s) {
            let (x, y) = (&s.anchors[k], &s.anchors[(k + 1) % s.anchors.len()]);
            if x.o == x.p && y.i == y.p {
                if !(s.closed && k == segments(s) - 1) {
                    d += &format!(" L{} {}", n(y.p[0]), n(y.p[1]));
                }
            } else {
                d += &format!(" C{} {} {} {} {} {}", n(x.o[0]), n(x.o[1]), n(y.i[0]), n(y.i[1]), n(y.p[0]), n(y.p[1]));
            }
        }
        if s.closed {
            d += " Z";
        }
        d.push(' ');
    }
    d.trim_end().to_string()
}

pub fn write(art: &Art) -> String {
    let mut out =
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">\n", n(art.w), n(art.h));
    if let Some(b) = art.background {
        out += &format!("  <rect width=\"{}\" height=\"{}\" fill=\"{}\"/>\n", n(art.w), n(art.h), colour([b[0], b[1], b[2], 255]));
    }
    for s in art.shapes.iter().filter(|s| s.shown) {
        let paint = |what: &str, c: Option<[u8; 4]>| match c {
            None => format!(" {what}=\"none\""),
            Some(c) => format!(
                " {what}=\"{}\"{}",
                colour(c),
                if c[3] < 255 { format!(" {what}-opacity=\"{}\"", n(c[3] as f32 / 255.0)) } else { String::new() }
            ),
        };
        let mut style = paint("fill", s.fill) + &paint("stroke", s.stroke);
        if let (Some(fade), Some(first)) = (s.fade, s.fill) {
            let b = s.bounds();
            let stops: String = [(0, first), (1, fade.to)]
                .iter()
                .map(|(at, c)| format!("<stop offset=\"{at}\" stop-color=\"{}\" stop-opacity=\"{}\"/>", colour(*c), n(c[3] as f32 / 255.0)))
                .collect();
            let def = if fade.radial {
                format!("<radialGradient id=\"fade{}\">{stops}</radialGradient>", s.id)
            } else {
                let (from, to) = fade.ends(b);
                format!(
                    "<linearGradient id=\"fade{}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">{stops}</linearGradient>",
                    s.id,
                    n(from.x),
                    n(from.y),
                    n(to.x),
                    n(to.y)
                )
            };
            out += &format!("  <defs>{def}</defs>\n");
            style = format!(" fill=\"url(#fade{})\"", s.id) + &paint("stroke", s.stroke);
        }
        if s.subs.len() > 1 {
            style += " fill-rule=\"evenodd\"";
        }
        if s.stroke.is_some() {
            style += &format!(" stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"", n(s.width));
        }
        let curved = s.text.as_ref().filter(|t| t.path != 0).and_then(|t| art.letters_on_path(t, |_| t.size * 0.55).map(|l| (t, l)));
        if let Some((t, letters)) = curved {
            for (letter, at, turn) in letters {
                out += &format!(
                    "  <text x=\"{0}\" y=\"{1}\" transform=\"rotate({2} {0} {1})\" font-family=\"Inter, sans-serif\" font-size=\"{3}\"{style}>{4}</text>\n",
                    n(at.x),
                    n(at.y),
                    n(turn.to_degrees()),
                    n(t.size),
                    escape(&letter.to_string())
                );
            }
            continue;
        }
        match &s.text {
            Some(t) => {
                out += &format!(
                    "  <text x=\"{}\" y=\"{}\" font-family=\"Inter, sans-serif\" font-size=\"{}\"{style}>",
                    n(t.at[0]),
                    n(t.at[1]),
                    n(t.size)
                );
                for (k, line) in t.words.lines().enumerate() {
                    if k == 0 {
                        out += &escape(line);
                    } else {
                        out += &format!("<tspan x=\"{}\" dy=\"{}\">{}</tspan>", n(t.at[0]), n(t.size * 1.2), escape(line));
                    }
                }
                out += "</text>\n";
            }
            None => out += &format!("  <path id=\"{}-{}\" d=\"{}\"{style}/>\n", escape(&s.name.replace(' ', "_")), s.id, path_data(s)),
        }
    }
    out + "</svg>\n"
}

// Reading SVG goes through usvg (resvg's parser): it resolves styles, CSS, <use>, transforms, gradients and every
// path command. Text stays editable text (usvg reads it with Kiln's bundled Inter font).
static INTER: &[u8] = include_bytes!("../../../../../assets/fonts/Inter-Regular.ttf");

pub fn read(text: &str) -> anyhow::Result<Art> {
    if !text.contains("<svg") {
        return Err(anyhow::anyhow!("That file is not an SVG drawing"));
    }
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_font_data(INTER.to_vec());
    // Only Inter is loaded, so any font the file asks for (Arial, serif...) falls back to it: the text is kept.
    opt.font_resolver.select_font =
        Box::new(|font, db| resvg::usvg::FontResolver::default_font_selector()(font, db).or_else(|| db.faces().next().map(|f| f.id)));
    // Hand-written SVGs often leave out (or misspell) the SVG namespace, which usvg needs: put it in and try again.
    let tree = resvg::usvg::Tree::from_str(text, &opt)
        .or_else(|_| resvg::usvg::Tree::from_str(&with_svg_namespace(text), &opt))
        .map_err(|_| anyhow::anyhow!("That file is not an SVG drawing Kiln can read"))?;
    let mut art = Art::default();
    let size = tree.size();
    art.w = size.width().min(20_000.0);
    art.h = size.height().min(20_000.0);
    let mut groups = 0u32;
    add_group(tree.root(), 0, 1.0, &mut art, &mut groups)?;
    if art.shapes.is_empty() {
        return Err(anyhow::anyhow!("No shapes Kiln can edit were found in that file"));
    }
    Ok(art)
}

fn with_svg_namespace(text: &str) -> String {
    let Some(start) = text.find("<svg") else { return text.to_string() };
    let end = text[start..].find('>').map_or(text.len(), |e| start + e);
    let tag = &text[start..end];
    let mut fixed = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"");
    let mut rest = &tag[4..];
    // Drop any default namespace already there; prefixed ones (xmlns:xlink=...) stay.
    while let Some(i) = rest.find("xmlns=") {
        fixed += &rest[..i];
        let after = &rest[i + 6..];
        let Some(quote) = after.chars().next() else {
            rest = "";
            break;
        };
        let value = &after[quote.len_utf8()..];
        rest = value.find(quote).map_or("", |j| &value[j + quote.len_utf8()..]);
    }
    format!("{}{fixed}{rest}{}", &text[..start], &text[end..])
}

fn add_group(g: &resvg::usvg::Group, group: u32, opacity: f32, art: &mut Art, groups: &mut u32) -> anyhow::Result<()> {
    use resvg::usvg::Node;
    for node in g.children() {
        match node {
            Node::Group(c) => {
                // usvg also wraps a single transformed element in a group; only groups of two or more are kept.
                let drawn = c.children().iter().filter(|n| !matches!(n, Node::Image(_))).count();
                let id = if group == 0 && drawn > 1 {
                    *groups += 1;
                    1_000_000 + *groups
                } else {
                    group
                };
                add_group(c, id, opacity * c.opacity().get(), art, groups)?;
            }
            Node::Path(p) if p.is_visible() => {
                let ts = p.abs_transform();
                let subs: Vec<Sub> = subs_of(p.data(), ts).into_iter().filter(|s| s.anchors.len() > 1).collect();
                if subs.is_empty() {
                    continue;
                }
                let fill = p.fill().and_then(|f| colour_of(f.paint(), f.opacity().get() * opacity));
                let stroke = p.stroke().and_then(|s| colour_of(s.paint(), s.opacity().get() * opacity));
                art.add(Shape {
                    name: label(p.id(), "Shape"),
                    subs,
                    fill,
                    stroke,
                    width: p.stroke().map_or(1.0, |s| s.width().get()) * ts.sx.hypot(ts.ky),
                    group,
                    ..Shape::default()
                });
            }
            Node::Text(t) => {
                let ts = t.abs_transform();
                let words: Vec<&str> = t.chunks().iter().map(|c| c.text().trim()).filter(|w| !w.is_empty()).collect();
                let Some(first) = t.chunks().first() else { continue };
                if words.is_empty() {
                    continue;
                }
                let mut at = resvg::tiny_skia::Point::from_xy(first.x().unwrap_or(0.0), first.y().unwrap_or(0.0));
                ts.map_point(&mut at);
                let span = first.spans().first();
                art.add(Shape {
                    name: label(t.id(), "Text"),
                    fill: span.and_then(|s| s.fill()).and_then(|f| colour_of(f.paint(), f.opacity().get() * opacity)),
                    group,
                    text: Some(Words {
                        at: [at.x, at.y],
                        words: words.join("\n"),
                        size: span.map_or(16.0, |s| s.font_size().get()) * ts.sx.hypot(ts.ky),
                        ..Default::default()
                    }),
                    ..Shape::default()
                });
            }
            _ => {}
        }
        if art.shapes.len() > 5000 {
            return Err(anyhow::anyhow!("That drawing has too many shapes to edit here"));
        }
    }
    Ok(())
}

// A shape's name from its SVG id: "big_box-12" becomes "big box"; no id gives `fallback`.
// usvg turns rect, circle and ellipse into paths and keeps no tag name, so an unnamed one is "Shape", like a shape drawn in Vector.
fn label(id: &str, fallback: &str) -> String {
    if id.is_empty() {
        return fallback.to_string();
    }
    id.rsplit_once('-').filter(|x| x.1.chars().all(|c| c.is_ascii_digit())).map_or(id, |x| x.0).replace('_', " ")
}

// One colour for a paint: a gradient gives its first stop (Vector shapes hold a single colour).
fn colour_of(paint: &resvg::usvg::Paint, alpha: f32) -> Option<[u8; 4]> {
    use resvg::usvg::Paint;
    let (c, stop) = match paint {
        Paint::Color(c) => (*c, 1.0),
        Paint::LinearGradient(g) => g.stops().first().map(|s| (s.color(), s.opacity().get()))?,
        Paint::RadialGradient(g) => g.stops().first().map(|s| (s.color(), s.opacity().get()))?,
        Paint::Pattern(_) => return None,
    };
    Some([c.red, c.green, c.blue, ((alpha * stop).clamp(0.0, 1.0) * 255.0).round() as u8])
}

// usvg's path segments into Vector's anchors (each with its in and out handle); quadratic curves become cubic.
fn subs_of(path: &resvg::tiny_skia::Path, ts: resvg::tiny_skia::Transform) -> Vec<Sub> {
    use resvg::tiny_skia::{PathSegment, Point};
    let at = |mut p: Point| {
        ts.map_point(&mut p);
        vec2(p.x, p.y)
    };
    let mut subs: Vec<Sub> = vec![];
    let close = |sub: &mut Sub| {
        sub.closed = true;
        // A closing segment back onto the first point: merge the two anchors.
        if sub.anchors.len() > 2 {
            let (first, last) = (sub.anchors[0], sub.anchors[sub.anchors.len() - 1]);
            if (v(first.p) - v(last.p)).length() < 1e-3 {
                sub.anchors[0].i = last.i;
                sub.anchors.pop();
            }
        }
    };
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(p) => subs.push(Sub { anchors: vec![Anchor::corner(at(p))], closed: false }),
            PathSegment::LineTo(p) => {
                if let Some(s) = subs.last_mut() {
                    s.anchors.push(Anchor::corner(at(p)));
                }
            }
            PathSegment::QuadTo(c, p) => {
                if let Some(s) = subs.last_mut() {
                    let (p0, c, p) = (s.anchors.last().map_or(at(c), |l| v(l.p)), at(c), at(p));
                    s.anchors.last_mut().unwrap().o = a(p0 + (c - p0) * (2.0 / 3.0));
                    s.anchors.push(Anchor { p: a(p), i: a(p + (c - p) * (2.0 / 3.0)), o: a(p) });
                }
            }
            PathSegment::CubicTo(c1, c2, p) => {
                if let Some(s) = subs.last_mut() {
                    if let Some(l) = s.anchors.last_mut() {
                        l.o = a(at(c1));
                    }
                    let p = at(p);
                    s.anchors.push(Anchor { p: a(p), i: a(at(c2)), o: a(p) });
                }
            }
            PathSegment::Close => {
                if let Some(s) = subs.last_mut() {
                    close(s);
                }
            }
        }
    }
    subs
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/vector/tabs/vector/svg/tests.rs"]
mod tests;
