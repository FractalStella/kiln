use super::*;

const BAD: [u8; 3] = [1, 2, 3];

/// A grey layer under a red one with a mask that shows half of it, as saved with its mark, and the flat picture.
fn saved() -> (Kept, Vec<u8>) {
    let mut b = PixBuf::new(4, 4, [200u8, 200, 200, 255].repeat(16));
    let mut s = Stack::default();
    s.add(&mut b, Some([255u8, 0, 0, 255].repeat(16)), None);
    s.add_mask(&mut b, Some(vec![128; 16]));
    let flat = s.flat(&b);
    let (mut meta, pictures) = s.save(&b).unwrap().unwrap();
    put_mark(&mut meta, picture_mark(&flat));
    ((meta, pictures), flat)
}

/// One damaged layer picture used to lose every layer of its canvas at the next save.
#[test]
fn a_picture_that_cannot_be_read_loses_only_its_own_layer() {
    let ((meta, good), flat) = saved();
    for (bad, what) in [(0, "Layer 1".to_string()), (2, format!("the mask of {}", meta["layers"][1]["name"].as_str().unwrap()))] {
        let mut pics = good.clone();
        pics[bad] = BAD.to_vec();
        let (back, buf) = Stack::load(&meta, &pics, &flat, 4, 4).unwrap();
        assert_eq!((back.list.len(), back.unread()), (2, vec![what]));
        let (again, kept) = back.save(&buf).unwrap().unwrap();
        assert_eq!(kept[bad], BAD, "the data that could not be read is saved as it was");
        assert!(Stack::load(&again, &kept, &flat, 4, 4).is_some(), "and opens again beside the same picture");
    }
    let none = vec![vec![]; good.len()];
    assert!(Stack::load(&meta, &none, &flat, 4, 4).is_none(), "with nothing to read the flat picture stays");
}

/// With a layer missing nothing was compared, so the old layers replaced a picture another module had changed.
#[test]
fn a_picture_changed_elsewhere_wins_over_layers_that_cannot_all_be_read() {
    let ((meta, mut pics), mut flat) = saved();
    pics[0] = BAD.to_vec();
    flat[0] ^= 0x40;
    assert!(Stack::load(&meta, &pics, &flat, 4, 4).is_none());
}

/// What Paint shares once a readable layer was drawn on is the picture without the unread one.
#[test]
fn a_picture_shared_without_the_unread_layer_still_fits() {
    let ((meta, mut pics), flat) = saved();
    pics[0] = BAD.to_vec();
    let (back, buf) = Stack::load(&meta, &pics, &flat, 4, 4).unwrap();
    let shared = back.flat(&buf);
    let (meta, pics) = back.save(&buf).unwrap().unwrap();
    assert!(Stack::load(&meta, &pics, &shared, 4, 4).is_some());
}

/// Files saved before the mark are compared where the unread layer cannot show.
#[test]
fn an_older_file_is_compared_where_the_unread_layer_is_covered() {
    let mut b = PixBuf::new(4, 4, [200u8, 200, 200, 255].repeat(16));
    let mut s = Stack::default();
    // The top layer covers the first pixel only.
    let mut top = vec![0u8; 64];
    top[..4].copy_from_slice(&[255, 0, 0, 255]);
    s.add(&mut b, Some(top), None);
    let flat = s.flat(&b);
    let (meta, mut pics) = s.save(&b).unwrap().unwrap();
    pics[0] = BAD.to_vec();
    assert!(Stack::load(&meta, &pics, &flat, 4, 4).is_some());
    let mut covered = flat.clone();
    covered[1] = 90;
    assert!(Stack::load(&meta, &pics, &covered, 4, 4).is_none(), "the covered pixel was changed elsewhere");
}

/// A cleared layer looks like one never drawn on: the old unreadable data came back in its place.
#[test]
fn drawing_on_an_unread_layer_and_clearing_it_lets_its_old_data_go() {
    let ((meta, mut pics), flat) = saved();
    pics[0] = BAD.to_vec();
    let open = || {
        let (mut s, mut b) = Stack::load(&meta, &pics, &flat, 4, 4).unwrap();
        s.switch(&mut b, 0);
        b.put(1, 1, [9, 9, 9, 255]);
        assert!(b.end());
        (s, b)
    };
    let first = |s: &Stack, b: &PixBuf| s.save(b).unwrap().unwrap().1[0].clone();
    let (s, mut b) = open();
    assert!(b.undo());
    assert_eq!(first(&s, &b), BAD, "undone, the layer was not drawn on");
    let (s, mut b) = open();
    b.put(1, 1, [0; 4]);
    assert!(b.end());
    assert_ne!(first(&s, &b), BAD);
    b.forget();
    assert_ne!(first(&s, &b), BAD, "also when its undo steps are gone");
}
