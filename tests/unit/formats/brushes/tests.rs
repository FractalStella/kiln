use super::*;
use crate::gfx::brush::settings::{DIR, FADE};
use std::io::Write;

// Photoshop files, laid out by hand as the format describes.

fn sized(body: &[u8]) -> Vec<u8> {
    let mut o = (body.len() as u32).to_be_bytes().to_vec();
    o.extend(body);
    o.resize(o.len().next_multiple_of(4), 0);
    o
}
fn section(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    [b"8BIM".as_slice(), kind, &sized(body)].concat()
}
fn text(t: &str) -> Vec<u8> {
    let units: Vec<u16> = t.encode_utf16().chain([0]).collect();
    [(units.len() as u32).to_be_bytes().to_vec(), units.iter().flat_map(|u| u.to_be_bytes()).collect()].concat()
}
fn id(t: &str) -> Vec<u8> {
    let n = if t.len() == 4 { 0 } else { t.len() as u32 };
    [&n.to_be_bytes(), t.as_bytes()].concat()
}
fn object(class: &str, fields: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut o = [text(""), id(class), (fields.len() as u32).to_be_bytes().to_vec()].concat();
    fields.iter().for_each(|(k, v)| o.extend([id(k), v.clone()].concat()));
    o
}
fn inside(class: &str, fields: &[(&str, Vec<u8>)]) -> Vec<u8> {
    [b"Objc".to_vec(), object(class, fields)].concat()
}
fn unit(u: &[u8; 4], v: f64) -> Vec<u8> {
    [b"UntF".as_slice(), u, &v.to_be_bytes()].concat()
}
fn percent(v: f64) -> Vec<u8> {
    unit(b"#Prc", v)
}
fn words(t: &str) -> Vec<u8> {
    [b"TEXT".to_vec(), text(t)].concat()
}
fn yes() -> Vec<u8> {
    b"bool\x01".to_vec()
}
fn long(v: i32) -> Vec<u8> {
    [b"long".as_slice(), &v.to_be_bytes()].concat()
}
fn controlled(by: i32, jitter: f64) -> Vec<u8> {
    inside("brVr", &[("bVTy", long(by)), ("fStp", long(40)), ("jitter", percent(jitter)), ("Mnm ", percent(0.0))])
}
/// Bounds, depth, packed or not, and the bytes.
fn picture(w: i32, h: i32, depth: u16, packed: u8, px: &[u8]) -> Vec<u8> {
    let mut o: Vec<u8> = [0, 0, h, w].iter().flat_map(|v| v.to_be_bytes()).collect();
    o.extend(depth.to_be_bytes());
    o.push(packed);
    o.extend(px);
    o
}
fn sample(name: &str, picture: &[u8]) -> Vec<u8> {
    sized(&[&[name.len() as u8], name.as_bytes(), &[0; 264], picture].concat())
}
fn abr(sections: &[Vec<u8>]) -> Vec<u8> {
    [vec![0, 6, 0, 2], sections.concat()].concat()
}
fn settings(presets: &[Vec<u8>]) -> Vec<u8> {
    let list = [b"VlLs".to_vec(), (presets.len() as u32).to_be_bytes().to_vec(), presets.concat()].concat();
    section(b"desc", &[16u32.to_be_bytes().to_vec(), object("null", &[("Brsh", list)])].concat())
}
fn sampled(tip: &str, more: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let brush = inside(
        "sampledBrush",
        &[
            ("Dmtr", unit(b"#Pxl", 60.0)),
            ("Angl", unit(b"#Ang", 30.0)),
            ("Rndn", percent(50.0)),
            ("Spcn", percent(12.0)),
            ("Intr", yes()),
            ("sampledData", words(tip)),
        ],
    );
    let mut fields = vec![("Nm  ", words("$$$/Brushes/Chalk=Chalky")), ("Brsh", brush)];
    fields.extend(more.iter().cloned());
    inside("brushPreset", &fields)
}

#[test]
fn a_photoshop_brush_brings_its_tip_and_settings() {
    // Two rows of two, packed: 255 255, then 0 128.
    let tip = sample("tip-1", &picture(2, 2, 8, 1, &[0, 2, 0, 3, 0xFF, 255, 1, 0, 128]));
    let more = [
        ("useTipDynamics", yes()),
        ("minimumDiameter", percent(25.0)),
        ("szVr", controlled(2, 0.0)),
        ("angleDynamics", controlled(6, 10.0)),
        ("usePaintDynamics", yes()),
        ("opVr", controlled(1, 0.0)),
        ("useScatter", yes()),
        ("Cnt ", [b"doub".as_slice(), &3f64.to_be_bytes()].concat()),
        ("scatterDynamics", controlled(0, 80.0)),
        ("Wtdg", yes()),
        (
            "toolOptions",
            inside("PbTl", &[("Opct", long(70)), ("flow", long(40)), ("Md  ", [b"enum".to_vec(), id("BlnM"), id("Mltp")].concat())]),
        ),
    ];
    let got = read(&abr(&[section(b"samp", &tip), settings(&[sampled("tip-1", &more)])]));
    assert_eq!((got.brushes.len(), got.unread), (1, 0));
    let b = &got.brushes[0];
    assert_eq!(b.name, "Chalky");
    assert_eq!(b.mask(0), Mask { w: 2, h: 2, a: vec![255, 255, 0, 128] });
    let n = |k| b.vals.num(k);
    assert_eq!((n(key::SIZE), n(key::SPACING), n(key::ROUNDNESS), n(key::ANGLE)), (60.0, 12.0, 50.0, -30.0));
    assert_eq!((n(key::OPACITY), n(key::FLOW), n(key::BLEND)), (70.0, 40.0, 2.0));
    assert_eq!((n(key::SCATTER), n(key::COUNT), n(key::FADE_STEPS)), (80.0, 3.0, 40.0));
    assert!(b.vals.on(key::WC_ON) && !b.vals.on(key::BUILD_UP));
    let d = |k| b.vals.dynm(k);
    assert_eq!((d(key::SIZE_DYN).src, d(key::SIZE_DYN).min), (PRESS, 0.25));
    assert_eq!((d(key::ANGLE_DYN).src, d(key::ANGLE_DYN).jitter), (DIR | RAND, 0.1));
    assert_eq!((d(key::OPACITY_DYN).src, d(key::FLOW_DYN).src), (FADE, 0));
}

#[test]
fn a_photoshop_texture_becomes_the_grain() {
    let channel = [8u32.to_be_bytes().to_vec(), picture(2, 1, 8, 0, &[200, 10])].concat();
    let mut body: Vec<u8> = [1u32, 1].iter().flat_map(|v| v.to_be_bytes()).collect();
    body.extend([0, 1, 0, 2]);
    body.extend([text("Paper"), vec![3], b"pat".to_vec()].concat());
    // The list: version, length, bounds, channels, then one that is missing and one that is there.
    body.extend([3u32, 0, 0, 0, 1, 2, 24, 0, 1, channel.len() as u32].iter().flat_map(|v| v.to_be_bytes()));
    body.extend(channel);
    let more = [
        ("useTexture", yes()),
        ("Txtr", inside("Ptrn", &[("Idnt", words("pat"))])),
        ("textureScale", percent(150.0)),
        ("textureBlendMode", [b"enum".to_vec(), id("BlnM"), id("Sbtr")].concat()),
    ];
    let tip = sample("t", &picture(1, 1, 8, 0, &[255]));
    let got = read(&abr(&[section(b"samp", &tip), section(b"patt", &sized(&body)), settings(&[sampled("t", &more)])]));
    let b = &got.brushes[0];
    assert_eq!(b.mask(1), Mask { w: 2, h: 1, a: vec![200, 10] });
    assert!(b.vals.on(key::GRAIN_ON));
    assert_eq!((b.vals.num(key::GRAIN_SCALE), b.vals.num(key::GRAIN_BLEND)), (150.0, 1.0));
}

#[test]
fn a_brush_without_its_tip_is_counted_and_the_rest_come_in() {
    // 16 bits: 32768 is Photoshop's full.
    let tip = sample("t", &picture(1, 2, 16, 0, &[128, 0, 64, 0]));
    let got = read(&abr(&[section(b"samp", &tip), settings(&[sampled("gone", &[]), sampled("t", &[])])]));
    assert_eq!((got.brushes.len(), got.unread), (1, 1));
    // One wide and two high: put in the middle of a square, so it is not stretched.
    assert_eq!(got.brushes[0].mask(0), Mask { w: 2, h: 2, a: vec![255, 0, 128, 0] });
    // Tips without settings still make brushes.
    let bare = read(&abr(&[section(b"samp", &tip)]));
    assert_eq!((bare.brushes[0].name.as_str(), bare.brushes[0].vals.num(key::SIZE)), ("Brush 1", 2.0));
}

#[test]
fn an_old_photoshop_file_gives_round_and_picture_brushes() {
    let round: Vec<u8> = [0u16, 0, 25, 40, 100, 45, 80].iter().flat_map(|v| v.to_be_bytes()).collect();
    let mut pic = [vec![0; 4], 30u16.to_be_bytes().to_vec(), text("Leaf"), vec![0; 9]].concat();
    pic.extend(picture(1, 1, 8, 0, &[9]));
    let mut f = vec![0, 2, 0, 2];
    for (kind, body) in [(1u16, round), (2, pic)] {
        f.extend(kind.to_be_bytes());
        f.extend((body.len() as u32).to_be_bytes());
        f.extend(body);
    }
    let got = read(&f).brushes;
    let of = |b: &Brush, k| b.vals.num(k);
    assert_eq!((of(&got[0], key::SIZE), of(&got[0], key::HARDNESS), of(&got[0], key::ANGLE)), (40.0, 80.0, -45.0));
    assert_eq!((got[1].name.as_str(), of(&got[1], key::SPACING), got[1].mask(0).a[0]), ("Leaf", 30.0, 9));
}

// Procreate files.

enum P {
    Real(f64),
    Text(&'static str),
    Uid(u8),
    List(Vec<P>),
    Dict(Vec<(&'static str, P)>),
}
/// A small binary property list: every value an object of its own, numbered in one byte.
fn bplist(top: &P) -> Vec<u8> {
    fn head(kind: u8, n: usize) -> Vec<u8> {
        if n < 15 { vec![kind << 4 | n as u8] } else { vec![kind << 4 | 15, 0x10, n as u8] }
    }
    fn put(v: &P, all: &mut Vec<Vec<u8>>) -> u8 {
        let at = all.len();
        all.push(vec![]);
        all[at] = match v {
            P::Real(r) => [vec![0x23], r.to_be_bytes().to_vec()].concat(),
            P::Text(t) => [head(5, t.len()), t.as_bytes().to_vec()].concat(),
            P::Uid(u) => vec![0x80, *u],
            P::List(l) => {
                let refs: Vec<u8> = l.iter().map(|v| put(v, all)).collect();
                [head(10, l.len()), refs].concat()
            }
            P::Dict(d) => {
                let keys: Vec<u8> = d.iter().map(|(k, _)| put(&P::Text(k), all)).collect();
                let values: Vec<u8> = d.iter().map(|(_, v)| put(v, all)).collect();
                [head(13, d.len()), keys, values].concat()
            }
        };
        at as u8
    }
    let mut all = vec![];
    put(top, &mut all);
    let mut o = b"bplist00".to_vec();
    let mut places = vec![];
    for b in &all {
        places.extend((o.len() as u16).to_be_bytes());
        o.extend(b);
    }
    let table = o.len() as u64;
    o.extend(places);
    o.extend([0, 0, 0, 0, 0, 0, 2, 1]);
    o.extend([all.len() as u64, 0, table].iter().flat_map(|v| v.to_be_bytes()));
    o
}
fn archive(name: &'static str, numbers: &[(&'static str, f64)]) -> Vec<u8> {
    let mut brush = vec![("name", P::Uid(2)), ("dynamicsPressureSizeCurve", P::Uid(3))];
    brush.extend(numbers.iter().map(|(k, v)| (*k, P::Real(*v))));
    let points = ["{0.000000, 0.000000}", "{0.500000, 0.250000}", "{1.000000, 1.000000}"];
    let mut objects = vec![
        P::Text("$null"),
        P::Dict(brush),
        P::Text(name),
        P::Dict(vec![("points", P::Uid(4))]),
        P::Dict(vec![("NS.objects", P::List(vec![P::Uid(5), P::Uid(6), P::Uid(7)]))]),
    ];
    objects.extend(points.map(P::Text));
    bplist(&P::Dict(vec![("$top", P::Dict(vec![("root", P::Uid(1))])), ("$objects", P::List(objects))]))
}
fn zipped(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap().into_inner()
}
fn grey(w: usize, h: usize, a: &[u8]) -> Vec<u8> {
    Mask { w, h, a: a.to_vec() }.png(false)
}

#[test]
fn a_procreate_brush_brings_its_pictures_and_settings() {
    let numbers = [
        ("plotSpacing", 0.2),
        ("paintSize", 0.5),
        ("maxSize", 0.1),
        ("dynamicsPressureSize", 0.75),
        ("shapeRotation", 1.0),
        ("shapeCount", 0.2),
        ("grainDepth", 0.6),
        ("textureScale", 0.4),
        ("extendedBlend", 1.0),
    ];
    let got = read(&zipped(&[
        ("Brush.archive", archive("Rough ink", &numbers)),
        ("Shape.png", grey(2, 1, &[255, 40])),
        ("Grain.png", grey(2, 1, &[90, 210])),
    ]));
    assert_eq!((got.brushes.len(), got.unread), (1, 0));
    let b = &got.brushes[0];
    assert_eq!((b.name.as_str(), b.group.as_str()), ("Rough ink", "Imported"));
    // White paints in both pictures.
    assert_eq!(b.mask(0).a[..2], [255, 40]);
    assert_eq!(b.mask(1).a, [90, 210]);
    let n = |k| b.vals.num(k).round();
    assert_eq!((n(key::SIZE), n(key::SPACING), n(key::COUNT), n(key::BLEND)), (50.0, 20.0, 4.0, 2.0));
    assert_eq!((n(key::GRAIN_ON), n(key::GRAIN_DEPTH), n(key::GRAIN_SCALE)), (1.0, 60.0, 40.0));
    let size = b.vals.dynm(key::SIZE_DYN);
    // The curve passes through a quarter at the middle: x squared.
    assert_eq!((size.src, size.min, size.curve), (PRESS, 0.25, 2.0));
    assert_eq!(b.vals.dynm(key::ANGLE_DYN).src, DIR);
}

#[test]
fn a_procreate_set_keeps_its_order_and_counts_what_it_cannot_read() {
    let order = "<?xml version=\"1.0\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"x.dtd\"><plist><dict><key>brushes</key>\
                 <array><string>BB</string><string>AA</string></array></dict></plist>";
    let got = read(&zipped(&[
        ("brushset.plist", order.into()),
        ("AA/Brush.archive", archive("Second", &[])),
        ("BB/Brush.archive", archive("First", &[])),
        ("BB/Sub01/Brush.archive", archive("Its other half", &[])),
        ("CC/Brush.archive", b"not a list".to_vec()),
    ]));
    let names: Vec<&str> = got.brushes.iter().map(|b| b.name.as_str()).collect();
    assert_eq!((names, got.unread), (vec!["First", "Second"], 1));
    // Without its picture a brush gets a round tip and says so.
    assert_eq!(got.brushes[0].vals.pick(key::TIP_KIND), 1);
    assert!(got.brushes[0].note.contains("the tip is round"));
}

#[test]
fn a_file_read_twice_gives_the_same_ids_and_other_brushes_others() {
    let one = |spacing| read(&zipped(&[("Brush.archive", archive("A", &[("plotSpacing", spacing)]))])).brushes.remove(0).uuid;
    assert_eq!(one(0.5), one(0.5));
    assert_ne!(one(0.5), one(0.6));
}

#[test]
fn a_very_long_tip_stays_small_and_one_beyond_reason_is_left_out() {
    let tip = |w: usize| {
        let files = [("Brush.archive", archive("A", &[])), ("Shape.png", grey(w, 1, &vec![255; w]))];
        read(&zipped(&files)).brushes.remove(0)
    };
    assert_eq!(tip(9000).mask(0).w, TIP_MAX);
    assert_eq!(tip(200_000).vals.pick(key::TIP_KIND), 1);
}

#[test]
fn a_kiln_brush_still_opens_and_other_files_give_nothing() {
    let b = crate::gfx::brush::model::preset("Pencil");
    assert_eq!(read(&b.to_zip()).brushes, vec![b]);
    for file in [&b""[..], b"hello", b"PK", &[0, 1, 0, 9], &[0, 6, 0, 2], b"\x89PNG\r\n\x1a\n"] {
        let got = read(file);
        assert_eq!((got.brushes.len(), got.unread), (0, 0), "{file:?}");
    }
}

#[test]
fn a_file_cut_short_or_changed_anywhere_never_panics() {
    let tip = sample("t", &picture(2, 2, 8, 1, &[0, 2, 0, 3, 0xFF, 255, 1, 0, 128]));
    let photoshop = abr(&[section(b"samp", &tip), settings(&[sampled("t", &[("useTipDynamics", yes()), ("szVr", controlled(2, 5.0))])])]);
    let list = archive("A", &[("plotSpacing", 0.5)]);
    for at in 0..photoshop.len() {
        read(&photoshop[..at]);
        for v in [0, 1, 127, 255] {
            let mut f = photoshop.clone();
            f[at] = v;
            read(&f);
        }
    }
    for at in 0..list.len() {
        let mut cut = list.clone();
        cut.truncate(at);
        read(&zipped(&[("Brush.archive", cut)]));
        for v in [0, 1, 127, 255] {
            let mut f = list.clone();
            f[at] = v;
            read(&zipped(&[("Brush.archive", f)]));
        }
    }
}
