//! Tests of a picture whose squares are missing. It is alone in this file, because Kiln remembers the squares that it saw,
//! and the other tests run in the same program.

use std::fs;
use std::path::Path;

use kiln_base::files::copy_folder;
use kiln_documents::document::{Missing, open, save, save_single};
use kiln_documents::entries::Entries;

#[test]
fn a_missing_square_comes_back_when_it_is_found() {
    let at = tempfile::tempdir().unwrap();
    let old = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kiln-0.33");
    let game = at.path().join("game");
    copy_folder(&old, &game, |path| path.ends_with("project-data")).unwrap();
    let missing = |entry: &str, pieces| Missing { entry: entry.into(), pieces };

    let mut document = open(&game.join("hero.kpaint")).unwrap();
    assert_eq!(document.missing, [missing("layer/1.png", 2), missing("sound.wav", 1)]);
    assert_eq!(document.document.entries.bytes("sound.wav"), None);
    // The user draws one pixel in the second square, and gives the layer another name.
    let (w, h, mut rgba) = document.document.entries.picture("layer/1.png").unwrap();
    assert_eq!((w, h, rgba[0] & !1, rgba[8 * 4] & !1), (300, 40, 96, 160), "a checkerboard");
    rgba[290 * 4..291 * 4].copy_from_slice(&[1, 2, 3, 4]);
    document.document.entries = Entries::default();
    document.document.entries.add_picture("layer/2.png", w, h, &rgba).unwrap();
    let (new, single) = (game.join("new.kpaint"), at.path().join("single.kpaint"));
    save(&new, &document.document).unwrap();
    save_single(&single, &document.document).unwrap();
    for path in [&new, &single] {
        assert_eq!(open(path).unwrap().missing, [missing("layer/2.png", 1)]);
    }

    copy_folder(&old.join("project-data"), &game.join("project-data"), |_| false).unwrap();
    let found = open(&new).unwrap();
    assert_eq!(found.missing, []);
    let (_, _, found) = found.document.entries.picture("layer/2.png").unwrap();
    for (n, pixel) in found.chunks(4).enumerate().filter(|(n, _)| n % 300 < 256) {
        assert_eq!(pixel, [200, (n % 300 / 64) as u8 * 60, 90, 255]);
    }
    assert_eq!(found[290 * 4..291 * 4], [1, 2, 3, 4]);
    // Now it is known, so the copy gets it too.
    save_single(&single, &open(&single).unwrap().document).unwrap();
    fs::remove_dir_all(&game).unwrap();
    assert_eq!(open(&single).unwrap().missing, []);
}
