use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const N: usize = 8 * 8;

fn first(px: &[u8]) -> [u8; 4] {
    px[..4].try_into().unwrap()
}
/// A white backdrop with a red and a blue layer in a folder over it.
fn canvas() -> (Stack, PixBuf, [u32; 3]) {
    let (mut s, mut b) = Stack::with_background(8, 8, vec![255; N * 4]);
    s.add(&mut b, Some(RED.repeat(N)), Some("Red".into()));
    s.add(&mut b, Some(BLUE.repeat(N)), Some("Blue".into()));
    let uids = [s.list[2].uid, s.list[3].uid];
    s.group(&mut b, &uids);
    let folder = s.list.iter().find(|l| l.folder).unwrap().uid;
    (s, b, [folder, uids[0], uids[1]])
}

#[test]
fn a_layer_alone_is_only_itself_and_a_folder_what_is_in_it() {
    let (mut s, b, [folder, red, blue]) = canvas();
    let seen = |s: &Stack, uid: u32| first(&s.alone(&b, uid).unwrap());
    assert_eq!([seen(&s, red), seen(&s, blue), seen(&s, folder)], [RED, BLUE, BLUE]);
    let key = s.alone_key(&b, red);
    let k = s.index_of(blue).unwrap();
    s.list[k].shown = false;
    assert_eq!([seen(&s, blue), seen(&s, folder)], [[0; 4], RED], "a hidden layer gives nothing");
    assert_eq!(s.alone_key(&b, red), key, "another layer's change is not its own");
    assert_eq!(s.alone(&b, 999), None);
}

#[test]
fn a_clipped_layer_is_cut_to_its_base() {
    let (mut s, mut b) = Stack::with_background(8, 8, vec![0; N * 4]);
    s.add(&mut b, Some([RED.repeat(4), vec![0; N * 4 - 16]].concat()), None);
    s.add(&mut b, Some(BLUE.repeat(N)), None);
    s.list[3].clipped = true;
    let px = s.alone(&b, s.list[3].uid).unwrap();
    assert_eq!((first(&px), first(&px[16..])), (BLUE, [0; 4]));
}

#[test]
fn rows_follow_the_layers_and_a_file_keeps_their_numbers() {
    let (mut s, mut b, [folder, red, blue]) = canvas();
    let mut rows = vec![];
    s.list_rows(&mut rows);
    let seen: Vec<(u32, usize)> = rows.iter().map(|r| (r.uid, r.depth)).collect();
    let [paper, empty] = [0, 1].map(|k| s.list[k].uid);
    assert_eq!(seen, [(folder, 0), (blue, 1), (red, 1), (empty, 0), (paper, 0)]);
    s.add(&mut b, None, None);
    s.remove(&mut b);
    let (meta, pictures) = s.save(&b).unwrap().unwrap();
    let (read, live) = Stack::load(&meta, &pictures, &s.flat(&b), 8, 8).unwrap();
    let mut again = vec![];
    read.list_rows(&mut again);
    assert_eq!(again, rows);
    assert_eq!(first(&read.alone(&live, red).unwrap()), RED);
}
