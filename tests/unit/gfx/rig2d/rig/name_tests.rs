#[test]
fn display_names() {
    use super::display_name as d;
    assert_eq!(d("L|Hand Back__0007"), "Hand Back");
    assert_eq!(d("B|B56"), "B56");
    assert_eq!(d("G|CG_witch_psd__0001"), "CG_witch_psd");
    assert_eq!(d("InvBG|Hand Back__0007"), "Hand Back");
    assert_eq!(d("DianeCum"), "DianeCum");
    assert_eq!(d("a|b|c"), "b|c");
    assert_eq!(d("name__v2"), "name__v2");
    assert_eq!(d("__0003"), "__0003");
    assert_eq!(d("Speech: hi|there"), "Speech: hi|there");
}
#[test]
fn a_loop_exported_as_pictures_leaves_its_first_pose_out_at_the_end() {
    let mut a = super::Anim::new(1, "walk");
    assert_eq!((a.frames(), a.picture_frames(30.0), a.picture_frames(15.0)), (61, 60, 30));
    a.looping = false;
    assert_eq!(a.picture_frames(30.0), 61);
    (a.looping, a.length) = (true, 0.0);
    assert_eq!(a.picture_frames(30.0), 1);
}
