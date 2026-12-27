use super::pur;

fn qstring(s: &str) -> Vec<u8> {
    let units: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
    let mut out = (units.len() as u32).to_be_bytes().to_vec();
    out.extend(units);
    out
}

fn variant_transform(m: [f64; 9]) -> String {
    let mut b = 80u32.to_be_bytes().to_vec();
    b.push(0);
    for v in m {
        b.extend(v.to_be_bytes());
    }
    b.iter().map(|c| *c as char).collect()
}

fn variant_size(w: f64, h: f64) -> String {
    let mut b = 22u32.to_be_bytes().to_vec();
    b.push(0);
    b.extend(w.to_be_bytes());
    b.extend(h.to_be_bytes());
    b.iter().map(|c| *c as char).collect()
}

fn variant_rect_path(l: f64, t: f64, r: f64, b: f64) -> String {
    let name = b"QPainterPath\0";
    let mut v = 1024u32.to_be_bytes().to_vec();
    v.push(0);
    v.extend((name.len() as u32).to_be_bytes());
    v.extend(name);
    v.extend(5u32.to_be_bytes());
    for (k, (x, y)) in [(l, t), (r, t), (r, b), (l, b), (l, t)].into_iter().enumerate() {
        v.extend((if k == 0 { 0i32 } else { 1 }).to_be_bytes());
        v.extend(x.to_be_bytes());
        v.extend(y.to_be_bytes());
    }
    v.iter().map(|c| *c as char).collect()
}

fn wrap(db: &[u8]) -> Vec<u8> {
    let mut head = qstring("2.1");
    head.extend(0u32.to_be_bytes());
    head.extend((db.len() as u64).to_be_bytes());
    head.extend(qstring("2.1.3"));
    head.extend(qstring(&"0".repeat(32)));
    head.extend(0u32.to_be_bytes());
    let h = head.len();
    let mut file = head;
    file.extend_from_slice(&db[h..]);
    file.extend_from_slice(&db[..h]);
    file
}

#[test]
fn a_pureref_two_board_gives_its_pictures_notes_and_places() {
    let path = std::env::temp_dir().join(format!("kiln-pur-test-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "PRAGMA page_size=4096;
CREATE TABLE images (id INTEGER PRIMARY KEY,source_type INTEGER,origin TEXT,source TEXT,format TEXT,checksum TEXT,data BLOB,width INTEGER,height INTEGER);
CREATE TABLE items (parent INTEGER,id INTEGER PRIMARY KEY,name TEXT,transform BLOB,sort_order BLOB,z REAL,opacity REAL,locked INTEGER,comment INTEGER);
CREATE TABLE items_images (image INTEGER,playback_speed REAL,id INTEGER PRIMARY KEY,playback_state INTEGER,image_transform BLOB,image_bounds BLOB,playback_frame INTEGER,flags INTEGER);
CREATE TABLE items_notes (text_color TEXT,id INTEGER PRIMARY KEY,fixed_size TEXT,background_color TEXT,text TEXT,style INTEGER);
CREATE TABLE items_drawings (id INTEGER PRIMARY KEY,strokes BLOB);",
    )
    .unwrap();
    let png = crate::imgfmt::png(40, 20, &vec![200u8; 40 * 20 * 4], image::ExtendedColorType::Rgba8).unwrap();
    conn.execute("INSERT INTO images VALUES (0,1,'a.png','a.png','PNG','x',?1,40,20)", [&png]).unwrap();
    let to_centre = variant_transform([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, -20.0, -10.0, 1.0]);
    let place = |scale: f64, quarter: bool, x: f64, y: f64| {
        if quarter {
            variant_transform([0.0, scale, 0.0, -scale, 0.0, 0.0, x, y, 1.0])
        } else {
            variant_transform([scale, 0.0, 0.0, 0.0, scale, 0.0, x, y, 1.0])
        }
    };
    conn.execute("INSERT INTO items VALUES (-1,0,'plain',?1,NULL,1.0,0.5,1,'hello')", [place(2.0, false, 100.0, 50.0)]).unwrap();
    conn.execute("INSERT INTO items VALUES (-1,1,'turned',?1,NULL,2.0,1.0,0,NULL)", [place(1.0, true, 300.0, 50.0)]).unwrap();
    conn.execute("INSERT INTO items VALUES (-1,2,'cropped',?1,NULL,3.0,1.0,0,NULL)", [place(1.0, false, 0.0, 200.0)]).unwrap();
    conn.execute("INSERT INTO items VALUES (-1,3,NULL,?1,NULL,4.0,1.0,0,NULL)", [place(1.0, false, 10.0, 10.0)]).unwrap();
    let full = variant_rect_path(-20.0, -10.0, 20.0, 10.0);
    for id in 0..2 {
        conn.execute("INSERT INTO items_images VALUES (0,1.0,?1,0,?2,?3,0,1)", rusqlite::params![id, to_centre, full]).unwrap();
    }
    conn.execute(
        "INSERT INTO items_images VALUES (0,1.0,2,0,?1,?2,0,3)",
        rusqlite::params![to_centre, variant_rect_path(0.0, -10.0, 20.0, 10.0)],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO items_notes VALUES (NULL,3,?1,'','<html><head><style>p{margin:0}</style></head><body><p>Line &amp; one</p><p>Two</p></body></html>',0)",
        [variant_size(-1.0, -1.0)],
    )
    .unwrap();
    drop(conn);
    let db = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let board = pur::read(&wrap(&db), None, false).unwrap();
    assert_eq!(board.pictures.len(), 1);
    assert_eq!(board.placed.len(), 4);
    let plain = &board.placed[0];
    assert_eq!(plain.centre_for_test(), ([100.0, 50.0], [80.0, 40.0]));
    assert!(plain.angle.abs() < 1e-6 && !plain.flip && plain.locked && plain.grey == false);
    assert!((plain.opacity - 0.5).abs() < 1e-9 && plain.comment == "hello");
    let turned = &board.placed[1];
    assert!((turned.angle - 90.0).abs() < 1e-6, "{}", turned.angle);
    let cropped = &board.placed[2];
    assert!((cropped.crop[0] - 0.5).abs() < 1e-9 && (cropped.size[0] - 20.0).abs() < 1e-9 && cropped.grey);
    assert!((cropped.center[0] - 10.0).abs() < 1e-9, "{:?}", cropped.center);
    assert_eq!(board.placed[3].note.as_deref(), Some("Line & one\nTwo"));
}

impl pur::Placed {
    fn centre_for_test(&self) -> ([f64; 2], [f64; 2]) {
        (self.center, self.size)
    }
}

#[test]
fn boards_from_pureref_one_or_other_programs_are_refused_with_a_reason() {
    let mut old = qstring("1.11.1");
    old.extend([0u8; 64]);
    assert!(format!("{:#}", pur::read(&old, None, false).unwrap_err()).contains("PureRef 1.11.1"));
    assert!(pur::read(b"not a board", None, false).is_err());
}

#[test]
fn note_html_becomes_plain_text() {
    assert_eq!(pur::html_text("<p>A &lt;b&gt;</p><p>B<br>C</p>"), "A <b>\nB\nC");
    assert_eq!(pur::html_text("<p>İİİ</p><STYLE>p{}</STYLE><p>B</p>"), "İİİ\nB");
}

#[test]
fn linked_pictures_are_read_beside_the_board_and_elsewhere_only_when_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let (home, away) = (dir.path().join("home"), dir.path().join("away"));
    for (folder, name) in [(&home, "near.png"), (&away, "far.png")] {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join(name), b"bytes").unwrap();
    }
    let file = dir.path().join("board.sqlite");
    let conn = rusqlite::Connection::open(&file).unwrap();
    conn.execute_batch(
        "CREATE TABLE images (id INTEGER PRIMARY KEY,source TEXT,data BLOB,width INTEGER,height INTEGER);
CREATE TABLE items (parent INTEGER,id INTEGER PRIMARY KEY,name TEXT,transform BLOB,z REAL,opacity REAL,locked INTEGER,comment TEXT);
CREATE TABLE items_images (image INTEGER,id INTEGER PRIMARY KEY,image_transform BLOB,image_bounds BLOB,flags INTEGER);
CREATE TABLE items_notes (id INTEGER PRIMARY KEY,fixed_size TEXT,text TEXT);",
    )
    .unwrap();
    let far = away.join("far.png");
    for (id, source) in ["C:\\old\\place\\near.png", far.to_str().unwrap(), "../away/far.png", "gone.png"].iter().enumerate() {
        conn.execute("INSERT INTO images VALUES (?1,?2,NULL,4,4)", rusqlite::params![id as i64, source]).unwrap();
    }
    drop(conn);
    let board = wrap(&std::fs::read(&file).unwrap());
    let asked = pur::read(&board, Some(&home), false).unwrap();
    assert_eq!((asked.pictures.len(), asked.outside), (1, vec![far]));
    let allowed = pur::read(&board, Some(&home), true).unwrap();
    assert_eq!((allowed.pictures.len(), allowed.outside.len()), (2, 0));
}

#[test]
#[ignore = "reads a real PureRef board from the Downloads folder when there is one"]
fn the_downloads_board_opens() {
    let Some(home) = std::env::var_os("HOME") else { return };
    let Ok(bytes) = std::fs::read(std::path::Path::new(&home).join("Downloads/sabu.pur")) else { return };
    let board = pur::read(&bytes, None, false).unwrap();
    println!("pictures {} placed {} missing {} drawings {}", board.pictures.len(), board.placed.len(), board.missing, board.drawings);
    for p in board.placed.iter().take(5) {
        println!("{:?} {:?} {:.1} flip {} crop {:?}", p.center, p.size, p.angle, p.flip, p.crop);
    }
    assert_eq!(board.placed.len(), 26);
    for pic in &board.pictures {
        assert!(crate::imgfmt::decode_rgba(pic.bytes()).is_some());
    }
}
