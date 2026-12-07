use super::doc::*;
use anyhow::Context as _;
use std::io::{Read, Write};

use crate::util::text::xml_attr as esc;
fn tw(pt: f32) -> i32 {
    (pt * 20.0).round() as i32
}
// Office files write colours as six upper-case hex digits with no '#'.
pub(crate) fn ooxml_hex(c: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}
fn style_id(k: Kind) -> &'static str {
    match k {
        Kind::Title => "Title",
        Kind::Subtitle => "Subtitle",
        Kind::H1 => "Heading1",
        Kind::H2 => "Heading2",
        Kind::H3 => "Heading3",
        Kind::Quote => "Quote",
        Kind::Code => "Code",
        Kind::Body => "Normal",
    }
}

struct W {
    rels: Vec<String>,
    media: Vec<(String, Vec<u8>)>,
    links: usize,
}
impl W {
    fn runs(&mut self, p: &Para) -> String {
        let mut o = String::new();
        for r in &p.runs {
            let s = &r.style;
            let mut pr = String::new();
            if let Some(n) = s.face.clone().or_else(|| s.font.map(|f| f.office_name().to_string())) {
                let n = esc(&n);
                pr += &format!("<w:rFonts w:ascii=\"{n}\" w:hAnsi=\"{n}\" w:cs=\"{n}\"/>");
            }
            if s.bold {
                pr += "<w:b/>";
            }
            if s.italic {
                pr += "<w:i/>";
            }
            if s.strike {
                pr += "<w:strike/>";
            }
            if let Some(c) = s.color {
                pr += &format!("<w:color w:val=\"{}\"/>", ooxml_hex(c));
            } else if s.link.is_some() {
                pr += "<w:color w:val=\"1F5FBF\"/>";
            }
            if let Some(z) = s.size {
                pr += &format!("<w:sz w:val=\"{}\"/>", (z * 2.0).round() as i32);
            }
            if let Some(h) = s.highlight {
                pr += &format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", ooxml_hex(h));
            }
            if s.underline || s.link.is_some() {
                pr += "<w:u w:val=\"single\"/>";
            }
            if s.script != 0 {
                pr += &format!("<w:vertAlign w:val=\"{}\"/>", if s.script > 0 { "superscript" } else { "subscript" });
            }
            let mut body = String::new();
            for (i, part) in r.text.split('\n').enumerate() {
                if i > 0 {
                    body += "<w:br/>";
                }
                body += &format!("<w:t xml:space=\"preserve\">{}</w:t>", esc(part));
            }
            let run = format!("<w:r><w:rPr>{pr}</w:rPr>{body}</w:r>");
            if let Some(url) = &s.link {
                self.links += 1;
                let id = format!("rLink{}", self.links);
                self.rels.push(format!("<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", esc(url)));
                o += &format!("<w:hyperlink r:id=\"{id}\">{run}</w:hyperlink>");
            } else {
                o += &run;
            }
        }
        o
    }
    fn para(&mut self, p: &Para) -> String {
        let mut pr = format!("<w:pStyle w:val=\"{}\"/>", style_id(p.kind));
        if let Some(l) = p.list {
            pr += &format!(
                "<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{}\"/></w:numPr>",
                p.level,
                match l {
                    ListKind::Bullet => 1,
                    ListKind::Number => 2,
                    ListKind::Check => 3,
                }
            );
        }
        if p.page_break {
            pr += "<w:pageBreakBefore/>";
        }
        if p.before.is_some() || p.after.is_some() || p.spacing > 0.0 {
            pr += &format!(
                "<w:spacing{}{}{}/>",
                p.before.map_or(String::new(), |b| format!(" w:before=\"{}\"", tw(b))),
                p.after.map_or(String::new(), |a| format!(" w:after=\"{}\"", tw(a))),
                if p.spacing > 0.0 { format!(" w:line=\"{}\" w:lineRule=\"auto\"", (p.spacing * 240.0) as i32) } else { String::new() }
            );
        }
        if p.indent > 0.0 || p.first != 0.0 {
            pr += &format!("<w:ind w:left=\"{}\" w:firstLine=\"{}\"/>", tw(p.indent), tw(p.first));
        }
        let a = match p.align {
            Align::Left => "",
            Align::Center => "center",
            Align::Right => "right",
            Align::Justify => "both",
        };
        if !a.is_empty() {
            pr += &format!("<w:jc w:val=\"{a}\"/>");
        }
        let check = if p.list == Some(ListKind::Check) {
            format!("<w:r><w:t xml:space=\"preserve\">{} </w:t></w:r>", if p.checked { "☒" } else { "☐" })
        } else {
            String::new()
        };
        format!("<w:p><w:pPr>{pr}</w:pPr>{check}{}</w:p>", self.runs(p))
    }
    fn image(&mut self, im: &Image) -> String {
        let n = self.media.len() + 1;
        let ext = if im.data.starts_with(&[0x89, b'P']) { "png" } else { "jpeg" };
        let rid = format!("rImg{n}");
        self.media.push((format!("image{n}.{ext}"), im.data.to_vec()));
        self.rels.push(format!("<Relationship Id=\"{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/image{n}.{ext}\"/>"));
        let (cx, cy) = ((im.w * 12700.0) as i64, (im.h * 12700.0) as i64);
        let jc = match im.align {
            Align::Center => "center",
            Align::Right => "right",
            _ => "left",
        };
        format!(
            "<w:p><w:pPr><w:jc w:val=\"{jc}\"/></w:pPr><w:r><w:drawing><wp:inline><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{n}\" name=\"Picture {n}\" descr=\"{alt}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"image{n}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>",
            alt = esc(&im.alt)
        )
    }
}

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Inter" w:hAnsi="Inter" w:cs="Inter"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:rPr><w:b/><w:sz w:val="52"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Subtitle"><w:name w:val="Subtitle"/><w:basedOn w:val="Normal"/><w:rPr><w:color w:val="666666"/><w:sz w:val="30"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="360" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="36"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="280" w:after="100"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="30"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:sz w:val="26"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:left="360"/></w:pPr><w:rPr><w:i/><w:color w:val="555555"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="F0EFEC"/><w:spacing w:after="0"/></w:pPr><w:rPr><w:rFonts w:ascii="JetBrains Mono" w:hAnsi="JetBrains Mono"/><w:sz w:val="19"/></w:rPr></w:style>
<w:style w:type="table" w:styleId="Grid"><w:name w:val="Table Grid"/><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="4" w:color="999999"/><w:left w:val="single" w:sz="4" w:color="999999"/><w:bottom w:val="single" w:sz="4" w:color="999999"/><w:right w:val="single" w:sz="4" w:color="999999"/><w:insideH w:val="single" w:sz="4" w:color="999999"/><w:insideV w:val="single" w:sz="4" w:color="999999"/></w:tblBorders></w:tblPr></w:style></w:styles>"#;

fn numbering() -> String {
    let lvls = |fmt: &dyn Fn(usize) -> (String, String)| {
        (0..9).map(|l| { let (f, t) = fmt(l); format!("<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{f}\"/><w:lvlText w:val=\"{t}\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>", 720 + 360 * l) }).collect::<String>()
    };
    let bullet = lvls(&|l| ("bullet".into(), ["•", "◦", "▪"][l % 3].into()));
    let number = lvls(&|l| ([("decimal"), ("lowerLetter"), ("lowerRoman")][l % 3].into(), format!("%{}.", l + 1)));
    let check = lvls(&|_| ("none".into(), String::new()));
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:abstractNum w:abstractNumId=\"1\">{bullet}</w:abstractNum><w:abstractNum w:abstractNumId=\"2\">{number}</w:abstractNum><w:abstractNum w:abstractNumId=\"3\">{check}</w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"1\"/></w:num><w:num w:numId=\"2\"><w:abstractNumId w:val=\"2\"/></w:num><w:num w:numId=\"3\"><w:abstractNumId w:val=\"3\"/></w:num></w:numbering>"
    )
}

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"";

pub fn write(d: &Doc) -> Vec<u8> {
    let mut w = W { rels: vec![], media: vec![], links: 0 };
    let mut body = String::new();
    for b in &d.blocks {
        body += &match b {
            Block::Para(p) => w.para(p),
            Block::Rule => {
                "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"999999\"/></w:pBdr></w:pPr></w:p>".into()
            }
            Block::Image(im) => w.image(im),
            Block::Table(t) => {
                let total: f32 = t.widths.iter().sum::<f32>().max(0.01);
                let cw = d.page.content_w();
                let grid: String = t.widths.iter().map(|x| format!("<w:gridCol w:w=\"{}\"/>", tw(cw * x / total))).collect();
                let rows: String = t
                    .rows
                    .iter()
                    .enumerate()
                    .map(|(ri, r)| {
                        format!(
                            "<w:tr>{}{}</w:tr>",
                            if ri == 0 && t.header { "<w:trPr><w:tblHeader/></w:trPr>" } else { "" },
                            r.iter()
                                .enumerate()
                                .map(|(ci, c)| {
                                    let mut c = c.clone();
                                    if ri == 0 && t.header {
                                        for run in &mut c.runs {
                                            run.style.bold = true;
                                        }
                                    }
                                    format!(
                                        "<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/></w:tcPr>{}</w:tc>",
                                        tw(cw * t.widths.get(ci).copied().unwrap_or(1.0) / total),
                                        w.para(&c)
                                    )
                                })
                                .collect::<String>()
                        )
                    })
                    .collect();
                format!(
                    "<w:tbl><w:tblPr><w:tblStyle w:val=\"Grid\"/><w:tblW w:w=\"0\" w:type=\"auto\"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl><w:p/>"
                )
            }
        };
    }
    let (pw, ph) = d.page.size();
    let m = d.page.margins;
    let hf = |kind: &str, text: &str, num: bool| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:{kind} {NS}><w:p><w:pPr><w:tabs><w:tab w:val=\"right\" w:pos=\"{}\"/></w:tabs></w:pPr><w:r><w:rPr><w:color w:val=\"888888\"/><w:sz w:val=\"18\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>{}</w:p></w:{kind}>",
            tw(d.page.content_w()),
            esc(text),
            if num {
                "<w:r><w:tab/></w:r><w:r><w:rPr><w:color w:val=\"888888\"/><w:sz w:val=\"18\"/></w:rPr><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r>"
            } else {
                ""
            }
        )
    };
    let (has_h, has_f) = (!d.header.trim().is_empty(), !d.footer.trim().is_empty() || d.page_numbers);
    let mut refs = String::new();
    if has_h {
        w.rels.push("<Relationship Id=\"rHead\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/header\" Target=\"header1.xml\"/>".into());
        refs += "<w:headerReference w:type=\"default\" r:id=\"rHead\"/>";
    }
    if has_f {
        w.rels.push("<Relationship Id=\"rFoot\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/>".into());
        refs += "<w:footerReference w:type=\"default\" r:id=\"rFoot\"/>";
    }
    let sect = format!(
        "<w:sectPr>{refs}<w:pgSz w:w=\"{}\" w:h=\"{}\"{}/><w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"500\" w:footer=\"500\" w:gutter=\"0\"/></w:sectPr>",
        tw(pw),
        tw(ph),
        if d.page.landscape { " w:orient=\"landscape\"" } else { "" },
        tw(m[0]),
        tw(m[1]),
        tw(m[2]),
        tw(m[3])
    );
    let document =
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document {NS}><w:body>{body}{sect}</w:body></w:document>");
    let rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/><Relationship Id=\"rNum\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>{}</Relationships>",
        w.rels.join("")
    );
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/><Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/><Override PartName=\"/word/header1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml\"/><Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>";
    let root = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"r1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"r2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>";
    let core = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>Kiln Scribe</dc:creator></cp:coreProperties>",
        esc(&d.title)
    );
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut out);
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut put = |n: &str, b: &[u8]| {
            let _ = z.start_file(n, o);
            let _ = z.write_all(b);
        };
        put("[Content_Types].xml", types.as_bytes());
        put("_rels/.rels", root.as_bytes());
        put("docProps/core.xml", core.as_bytes());
        put("word/document.xml", document.as_bytes());
        put("word/styles.xml", STYLES.as_bytes());
        put("word/numbering.xml", numbering().as_bytes());
        put("word/_rels/document.xml.rels", rels.as_bytes());
        if has_h {
            put("word/header1.xml", hf("hdr", d.header.trim(), false).as_bytes());
        }
        if has_f {
            put("word/footer1.xml", hf("ftr", d.footer.trim(), d.page_numbers).as_bytes());
        }
        for (n, b) in &w.media {
            put(&format!("word/media/{n}"), b);
        }
        let _ = z.finish();
    }
    out.into_inner()
}

// Reading: Word's XML goes through roxmltree. Names are matched by their local part ("pPr" for "w:pPr"), which
// is enough here: the parts Kiln reads never use the same local name for two different things.
type Node<'a, 'i> = roxmltree::Node<'a, 'i>;

fn named(n: Node, name: &str) -> bool {
    n.is_element() && n.tag_name().name() == name
}
// The first element called `name` below `n` (at any depth).
fn find<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.descendants().skip(1).find(|d| named(*d, name))
}
// Every element called `name` below `n`, in document order, leaving out those nested in another one of the same name.
fn outer<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Vec<Node<'a, 'i>> {
    n.descendants().skip(1).filter(|d| named(*d, name) && !d.ancestors().skip(1).take_while(|a| *a != n).any(|a| named(a, name))).collect()
}
fn attr(n: Node, name: &str) -> Option<String> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value().to_string())
}
fn val(n: Node, child: &str) -> Option<String> {
    find(n, child).and_then(|c| attr(c, "val"))
}
fn on(rpr: Option<Node>, tag: &str) -> bool {
    rpr.and_then(|r| find(r, tag)).is_some_and(|t| !matches!(attr(t, "val").as_deref(), Some("0" | "false" | "none")))
}
fn read_para(p: Node, nums: &std::collections::HashMap<String, ListKind>) -> Para {
    let mut q = Para::default();
    let ppr = find(p, "pPr");
    if let Some(st) = ppr.and_then(|n| val(n, "pStyle")) {
        let s = st.to_ascii_lowercase();
        q.kind = if s == "title" {
            Kind::Title
        } else if s == "subtitle" {
            Kind::Subtitle
        } else if s.contains("heading1") || s == "heading 1" {
            Kind::H1
        } else if s.contains("heading2") {
            Kind::H2
        } else if s.contains("heading") {
            Kind::H3
        } else if s.contains("quote") {
            Kind::Quote
        } else if s.contains("code") {
            Kind::Code
        } else {
            Kind::Body
        };
    }
    if let Some(np) = ppr.and_then(|n| find(n, "numPr")) {
        q.level = val(np, "ilvl").and_then(|v| v.parse().ok()).unwrap_or(0);
        let id = val(np, "numId").unwrap_or_default();
        q.list = Some(nums.get(&id).copied().unwrap_or(ListKind::Bullet));
        q.kind = Kind::Body;
    }
    q.align = match ppr.and_then(|n| val(n, "jc")).as_deref() {
        Some("center") => Align::Center,
        Some("right" | "end") => Align::Right,
        Some("both" | "distribute") => Align::Justify,
        _ => Align::Left,
    };
    q.page_break = ppr.and_then(|n| find(n, "pageBreakBefore")).is_some();
    for r in outer(p, "r") {
        let link = r.ancestors().find(|a| named(*a, "hyperlink")).and_then(|h| attr(h, "id"));
        let rpr = find(r, "rPr");
        let mut s =
            Style { bold: on(rpr, "b"), italic: on(rpr, "i"), underline: on(rpr, "u"), strike: on(rpr, "strike"), ..Default::default() };
        if let Some(v) = rpr.and_then(|n| val(n, "vertAlign")) {
            s.script = if v == "superscript" {
                1
            } else if v == "subscript" {
                -1
            } else {
                0
            };
        }
        if let Some(z) = rpr.and_then(|n| val(n, "sz")).and_then(|v| v.parse::<f32>().ok()) {
            s.size = Some(z / 2.0);
        }
        if let Some(c) = rpr.and_then(|n| val(n, "color")).filter(|c| c.len() == 6) {
            if let Ok(v) = u32::from_str_radix(&c, 16) {
                s.color = Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
            }
        }
        if let Some(f) = rpr.and_then(|n| find(n, "rFonts")).and_then(|t| attr(t, "ascii")) {
            let known = Font::from_name(&f);
            if known != Font::Sans {
                s.font = Some(known);
            }
            if f != "Inter" && f != known.office_name() {
                s.face = Some(f);
            }
        }
        if link.is_some() {
            s.link = link;
        }
        let mut text = String::new();
        for d in r.descendants() {
            if named(d, "t") {
                text += d.text().unwrap_or("");
            } else if named(d, "tab") {
                text.push('\t');
            } else if named(d, "br") {
                text.push('\n');
            }
        }
        if !text.is_empty() {
            q.runs.push(Run::new(text, s));
        }
    }
    q.normalize();
    q
}

fn parse(xml: &str) -> Option<roxmltree::Document<'_>> {
    roxmltree::Document::parse_with_options(xml, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).ok()
}

pub fn read(bytes: &[u8]) -> anyhow::Result<Doc> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| anyhow::anyhow!("not a .docx file ({e})"))?;
    fn get(z: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, n: &str) -> Option<String> {
        let mut f = z.by_name(n).ok()?;
        let mut s = String::new();
        f.read_to_string(&mut s).ok()?;
        Some(s)
    }
    let xml = get(&mut z, "word/document.xml").context("the file has no word/document.xml")?;
    let xml = parse(&xml).context("word/document.xml is not valid XML")?;
    let rels_text = get(&mut z, "word/_rels/document.xml.rels").unwrap_or_default();
    let rels = parse(&rels_text);
    let numbering_text = get(&mut z, "word/numbering.xml").unwrap_or_default();
    let numbering = parse(&numbering_text);
    let mut abs = std::collections::HashMap::new();
    let mut nums = std::collections::HashMap::new();
    if let Some(n) = &numbering {
        for a in outer(n.root(), "abstractNum") {
            let id = attr(a, "abstractNumId").unwrap_or_default();
            let f = val(a, "numFmt").unwrap_or_default();
            abs.insert(
                id,
                if f == "bullet" {
                    ListKind::Bullet
                } else if f == "none" {
                    ListKind::Check
                } else {
                    ListKind::Number
                },
            );
        }
        for num in outer(n.root(), "num") {
            let id = attr(num, "numId").unwrap_or_default();
            let a = val(num, "abstractNumId").unwrap_or_default();
            nums.insert(id, abs.get(&a).copied().unwrap_or(ListKind::Bullet));
        }
    }
    let target = |rid: &str| {
        let r = rels.as_ref()?;
        outer(r.root(), "Relationship").into_iter().find(|n| attr(*n, "Id").as_deref() == Some(rid)).and_then(|n| attr(n, "Target"))
    };
    let body = find(xml.root(), "body").unwrap_or(xml.root());
    let mut d = Doc { blocks: vec![], ..Doc::default() };
    // Paragraphs and tables of the body in document order; paragraphs inside a table are read with the table.
    let items: Vec<Node> = body
        .descendants()
        .skip(1)
        .filter(|n| {
            (named(*n, "p") || named(*n, "tbl"))
                && !n.ancestors().skip(1).take_while(|a| *a != body).any(|a| named(a, "p") || named(a, "tbl"))
        })
        .collect();
    for el in items {
        if named(el, "tbl") {
            let rows: Vec<Vec<Para>> = outer(el, "tr")
                .iter()
                .map(|tr| {
                    outer(*tr, "tc")
                        .iter()
                        .map(|tc| {
                            let ps = outer(*tc, "p");
                            let mut p = ps.first().map(|p| read_para(*p, &nums)).unwrap_or_default();
                            for more in ps.iter().skip(1) {
                                let q = read_para(*more, &nums);
                                if !q.runs.is_empty() {
                                    p.runs.push(Run::plain("\n"));
                                    p.runs.extend(q.runs);
                                }
                            }
                            p.list = None;
                            p
                        })
                        .collect()
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
            d.blocks.push(Block::Table(Table { rows, widths: vec![1.0; cols], header: find(el, "tblHeader").is_some() }));
            continue;
        }
        for blip in outer(el, "blip") {
            if let Some(t) = attr(blip, "embed").and_then(|id| target(&id)) {
                let path = format!("word/{}", t.trim_start_matches('/').trim_start_matches("word/"));
                if let Ok(mut f) = z.by_name(&path) {
                    let mut b = vec![];
                    if f.read_to_end(&mut b).is_ok() {
                        let (w, h) = find(el, "extent")
                            .map(|e| {
                                (
                                    attr(e, "cx").and_then(|v| v.parse::<f32>().ok()).unwrap_or(2.4e6) / 12700.0,
                                    attr(e, "cy").and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.8e6) / 12700.0,
                                )
                            })
                            .unwrap_or((190.0, 140.0));
                        d.blocks.push(Block::Image(Image { data: std::sync::Arc::new(b), w, h, align: Align::Center, alt: String::new() }));
                    }
                }
            }
        }
        let mut p = read_para(el, &nums);
        for r in &mut p.runs {
            if let Some(id) = r.style.link.clone() {
                r.style.link = target(&id).or(Some(id));
            }
        }
        if find(el, "pBdr").is_some() && p.runs.is_empty() {
            d.blocks.push(Block::Rule);
            continue;
        }
        if el.descendants().any(|n| attr(n, "type").as_deref() == Some("page")) {
            p.page_break = true;
        }
        d.blocks.push(Block::Para(p));
    }
    if let Some(sp) = body.descendants().filter(|n| named(*n, "sectPr")).last() {
        if let Some(sz) = find(sp, "pgSz") {
            let w = attr(sz, "w").and_then(|v| v.parse::<f32>().ok()).unwrap_or(11906.0) / 20.0;
            let h = attr(sz, "h").and_then(|v| v.parse::<f32>().ok()).unwrap_or(16838.0) / 20.0;
            d.page.landscape = w > h;
            let (a, b) = (w.min(h), w.max(h));
            d.page.paper = if (a - 612.0).abs() < 8.0 {
                if (b - 1008.0).abs() < 8.0 { Paper::Legal } else { Paper::Letter }
            } else if (a - 419.5).abs() < 8.0 {
                Paper::A5
            } else {
                Paper::A4
            };
        }
        if let Some(m) = find(sp, "pgMar") {
            let g = |k: &str| attr(m, k).and_then(|v| v.parse::<f32>().ok()).map(|v| v / 20.0);
            d.page.margins = [g("top").unwrap_or(72.0), g("right").unwrap_or(72.0), g("bottom").unwrap_or(72.0), g("left").unwrap_or(72.0)];
        }
    }
    let text_of = |x: &str| parse(x).map_or(String::new(), |doc| outer(doc.root(), "t").iter().map(|t| t.text().unwrap_or("")).collect());
    if let Some(h) = get(&mut z, "word/header1.xml") {
        d.header = text_of(&h);
    }
    if let Some(f) = get(&mut z, "word/footer1.xml") {
        d.footer = text_of(&f);
        d.page_numbers = f.contains("PAGE");
    }
    d.normalize();
    Ok(d)
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/office/rich/docx/tests.rs"]
mod tests;
