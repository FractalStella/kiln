//! PDF files made of pictures: pages of any size, each with pictures placed on it. Present's slides and Paint's booklets
//! are written here.
use std::fmt::Write as _;

/// A picture as a PDF holds it.
pub struct Picture {
    w: u32,
    h: u32,
    data: Vec<u8>,
    jpeg: bool,
}

impl Picture {
    /// Every pixel kept; `rgb` has three bytes a pixel.
    pub fn lossless(w: u32, h: u32, rgb: &[u8]) -> anyhow::Result<Picture> {
        use anyhow::Context as _;
        let png = crate::imgfmt::png(w, h, rgb, image::ExtendedColorType::Rgb8).context("packing a page")?;
        Ok(Picture { w, h, data: png_data(&png), jpeg: false })
    }
    /// A small file, over white where `rgba` is clear; `quality` is 1 to 100.
    pub fn jpeg(w: u32, h: u32, rgba: &[u8], quality: u8, dpi: u32) -> anyhow::Result<Picture> {
        let data = crate::imgfmt::jpeg(w, h, rgba, quality, dpi, crate::util::colour_space::Space::Srgb)?;
        Ok(Picture { w, h, data, jpeg: true })
    }
}

/// A picture on a page, in points (72 an inch) from the page's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Its place in the list of pictures.
    pub picture: usize,
    pub at: [f32; 2],
    pub size: [f32; 2],
    /// Only this part of the page shows it: left, top, width and height.
    pub window: Option<[f32; 4]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub size: [f32; 2],
    pub placed: Vec<Placed>,
}

/// How a reader opens the file.
#[derive(Clone, Copy, Default)]
pub struct Reading {
    /// Two pages side by side, the first alone like a cover.
    pub facing: bool,
    pub right_to_left: bool,
}

/// The compressed pixel rows of a PNG, which PDF readers unpack as they are.
fn png_data(png: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    let mut i = 8;
    while i + 8 <= png.len() {
        let n = u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]) as usize;
        if &png[i + 4..i + 8] == b"IDAT" && i + 8 + n <= png.len() {
            out.extend_from_slice(&png[i + 8..i + 8 + n]);
        }
        i += 12 + n;
    }
    out
}

fn stream(head: &str, data: &[u8]) -> Vec<u8> {
    let mut o = format!("<< {head}/Length {} >>\nstream\n", data.len()).into_bytes();
    o.extend_from_slice(data);
    o.extend_from_slice(b"\nendstream");
    o
}

fn contents(page: &Page) -> String {
    let mut c = String::new();
    // A PDF measures from the bottom.
    let up = |top: f32, h: f32| page.size[1] - top - h;
    for (n, p) in page.placed.iter().enumerate() {
        c.push_str("q ");
        if let Some([x, y, w, h]) = p.window {
            let _ = write!(c, "{x} {} {w} {h} re W n ", up(y, h));
        }
        let _ = write!(c, "{} 0 0 {} {} {} cm /Im{n} Do Q ", p.size[0], p.size[1], p.at[0], up(p.at[1], p.size[1]));
    }
    c
}

/// The file. The pictures are let go of one by one as they are written: a long booklet does not fit in memory twice.
pub fn write(pages: &[Page], pictures: Vec<Picture>, reading: Reading) -> Vec<u8> {
    let (page_at, picture_at) = (|k: usize| 3 + k * 2, |k: usize| 3 + pages.len() * 2 + k);
    let mut objects: Vec<Vec<u8>> = vec![];
    let mut catalogue = "<< /Type /Catalog /Pages 2 0 R".to_string();
    if reading.facing {
        catalogue.push_str(" /PageLayout /TwoPageRight");
    }
    if reading.right_to_left {
        catalogue.push_str(" /ViewerPreferences << /Direction /R2L >>");
    }
    objects.push(format!("{catalogue} >>").into_bytes());
    let kids: String = (0..pages.len()).map(|k| format!("{} 0 R ", page_at(k))).collect();
    objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).into_bytes());
    for (k, page) in pages.iter().enumerate() {
        let used: String = page.placed.iter().enumerate().map(|(n, p)| format!("/Im{n} {} 0 R ", picture_at(p.picture))).collect();
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /XObject << {used}>> >> /Contents {} 0 R >>",
                page.size[0],
                page.size[1],
                page_at(k) + 1
            )
            .into_bytes(),
        );
        objects.push(stream("", contents(page).as_bytes()));
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut places = vec![];
    let mut put = |object: &[u8]| {
        places.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", places.len()).as_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    };
    objects.iter().for_each(|o| put(o));
    for p in pictures {
        let packed = if p.jpeg {
            "/Filter /DCTDecode ".to_string()
        } else {
            format!("/Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {} >> ", p.w)
        };
        let head =
            format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 {packed}", p.w, p.h);
        put(&stream(&head, &p.data));
    }
    let (table, count) = (out.len(), places.len() + 1);
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", count).as_bytes());
    for o in places {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n", count).as_bytes());
    out
}

#[cfg(test)]
#[path = "../../tests/unit/formats/pdf.rs"]
mod tests;
