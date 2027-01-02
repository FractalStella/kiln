use super::*;

const SIDE: i32 = 11;
const RED: [u8; 4] = [255, 0, 0, 255];

#[test]
fn channels_split_and_join_to_the_same_picture() {
    let img = Img { w: 2, h: 1, d: vec![10, 20, 30, 40, 50, 60, 70, 80] };
    assert_eq!(joined(channels(&img).map(Some)).unwrap().d, img.d);
    let [_, green, ..] = channels(&img);
    assert_eq!(joined([None, Some(green), None, None]).unwrap().d, [0, 20, 0, 255, 0, 60, 0, 255]);
    assert!(joined([None, None, None, None]).is_none());
}
