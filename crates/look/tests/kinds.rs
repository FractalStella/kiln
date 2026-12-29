//! One colour for each kind of thing.
use kiln_look::colours::{ACCENT, DANGER, WARNING};
use kiln_look::kinds::{Change, Port, TOOL, Thing, Track};

#[test]
fn a_file_has_the_kind_of_its_extension() {
    for (extension, thing) in [
        ("png", Thing::Picture),
        ("psd", Thing::Picture),
        ("glb", Thing::Model),
        ("ogg", Thing::Sound),
        ("mp4", Thing::Film),
        ("gdshader", Thing::Effect),
        ("tscn", Thing::Scene),
        ("gd", Thing::Script),
        ("md", Thing::Text),
        ("json", Thing::Data),
        ("nothing", Thing::Other),
        ("", Thing::Other),
    ] {
        assert_eq!(Thing::of_extension(extension), thing, "{extension}");
    }
}

#[test]
fn coloured_kinds_differ_and_never_look_current() {
    use Thing::*;
    let coloured = [Picture, Model, Material, Light, Sound, Zone, Effect, Film];
    for (i, a) in coloured.iter().enumerate() {
        assert_ne!(a.colour(), ACCENT, "{a:?}");
        assert!(coloured[i + 1..].iter().all(|b| a.colour() != b.colour()), "{a:?} shares its colour");
    }
    for quiet in [Scene, Script, Text, Data, Folder, Other] {
        assert_eq!(quiet.colour(), TOOL, "{quiet:?}");
    }
}

#[test]
fn a_kind_never_looks_like_a_warning() {
    use {Port as P, Track as T};
    let tracks = [T::Value, T::Animation, T::Line, T::Sound, T::Event, T::Call, T::Camera, T::Shape].map(Track::colour);
    let ports = [P::Number, P::Whole, P::Count, P::Pair, P::Vector, P::Quad, P::Switch, P::Shape, P::Picture, P::Colour].map(Port::colour);
    assert!(tracks.iter().chain(&ports).all(|colour| ![WARNING, DANGER, ACCENT].contains(colour)));
    assert!(ports.iter().enumerate().all(|(i, colour)| !ports[..i].contains(colour)), "two wires have one colour");
}

#[test]
fn a_change_reads_the_letters_of_git() {
    for (letter, change) in [
        ('A', Change::Added),
        ('?', Change::Added),
        ('M', Change::Changed),
        ('D', Change::Removed),
        ('R', Change::Renamed),
        ('U', Change::Conflict),
        ('!', Change::Conflict),
    ] {
        assert_eq!(Change::of_letter(letter), change, "{letter}");
    }
}
