use super::*;
use crate::gfx::picture::layers::png_of;
use std::collections::HashMap;

const SIZE: i32 = 12;

fn grey(v: u8) -> PixBuf {
    PixBuf::new(SIZE, SIZE, [v, v, v, 255].repeat((SIZE * SIZE) as usize))
}
fn files_of(p: &Painting) -> HashMap<String, Vec<u8>> {
    let flat = png_of(&PixBuf::new(SIZE, SIZE, p.flat())).unwrap();
    p.save(flat, &mut png_of).unwrap().into_iter().collect()
}
fn again(p: &Painting) -> Painting {
    let files: HashMap<String, Vec<u8>> = files_of(&p);
    Painting::load(|name| files.get(name).map(Vec::as_slice)).unwrap()
}

#[test]
fn layers_and_their_maps_come_back() {
    let (stack, live) = Stack::with_background(SIZE, SIZE, [10, 20, 30, 255].repeat((SIZE * SIZE) as usize));
    let mut p = Painting::new(stack, live);
    let uids: Vec<u32> = p.stack.list.iter().map(|l| l.uid).collect();
    p.put_picture(Map::Rough, uids[0], grey(40));
    p.put_picture(Map::Bumps, uids[1], grey(200));
    p.stack.list[1].opacity = 0.5;
    let q = again(&p);
    assert_eq!(q.stack.list.len(), 2);
    assert_eq!((q.stack.list[1].opacity, q.at()), (0.5, 0));
    let map = |p: &Painting, map: Map| {
        let mut out = vec![0; (SIZE * SIZE * 4) as usize];
        p.compose_map(map, &mut out, p.live.full());
        out
    };
    for m in Map::ALL {
        assert_eq!(map(&p, m), map(&q, m), "{m:?}");
    }
    assert!(q.has(Map::Rough) && q.has(Map::Bumps) && !q.has(Map::Metal));
}

#[test]
fn a_single_layer_is_its_flat_picture_and_a_damaged_map_is_left_out() {
    let mut p = Painting::new(Stack::default(), grey(90));
    let uid = p.stack.list[0].uid;
    p.put_picture(Map::Metal, uid, grey(255));
    let mut files: HashMap<String, Vec<u8>> = files_of(&p);
    assert_eq!(files.len(), 2);
    assert!(again(&p).has(Map::Metal));
    files.insert("metal_0.png".into(), vec![1, 2, 3]);
    let q = Painting::load(|name| files.get(name).map(Vec::as_slice)).unwrap();
    assert!(!q.has(Map::Metal));
    assert_eq!(q.live.get(3, 3), [90, 90, 90, 255]);
    assert!(Painting::load(|_| None).is_none());
}
