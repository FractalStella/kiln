use super::*;

#[test]
fn every_old_tab_belongs_to_one_of_six() {
    let all = [
        Bottom::Library,
        Bottom::States,
        Bottom::Profiler,
        Bottom::Output,
        Bottom::Problems,
        Bottom::Anim,
        Bottom::Tiles,
        Bottom::Frames,
        Bottom::Audio,
        Bottom::Debug,
        Bottom::Git,
    ];
    for tab in all {
        let family = family_of(tab);
        let list = members(family);
        assert!(list.is_empty() || list.iter().any(|(member, _, _)| *member == tab));
        assert!(open(family, tab, &[Bottom::Anim, Bottom::Output]) == tab);
    }
    assert!(open(Family::Output, Bottom::Library, &[Bottom::Anim, Bottom::Debug]) == Bottom::Debug);
}
