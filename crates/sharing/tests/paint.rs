//! Tests of people who share real drawings, and the big canvas that they stand on.

mod common;

use kiln_git::merge::Merged;
use kiln_layers::{Area, Layers};
use kiln_nodes::board::{Board, Comment};
use kiln_nodes::grid::{self, Grid};
use kiln_nodes::id::Id;
use kiln_paint::Drawing;
use kiln_paint::file::{EXTENSION, KIND, Saved, open, save};
use kiln_paint::merge::merge_entries;
use kiln_sharing::shared::{Kind, Shared};
use semver::Version;
use serde_json::Map;

use common::{Mate, team};

/// The documents as Kiln has them.
const KINDS: &[Kind] = &[Kind { name: KIND, extension: EXTENSION, items: &[], merge: Some(merge_entries) }];
const NAME: &str = "hero.kpaint";
const VERSION: Version = Version::new(1, 0, 0);

fn shared(mate: &Mate) -> Shared<'_> {
    Shared { kinds: KINDS, ..mate.shared() }
}

fn saved(mate: &Mate, drawing: &Drawing) {
    save(&mate.at(NAME), drawing, &Saved::default(), &VERSION).unwrap();
}

fn opened(mate: &Mate) -> Drawing {
    let read = open(&mate.at(NAME), &Saved::default()).unwrap();
    assert!(read.wrongs.is_empty() && read.mended.is_empty(), "{:?} {:?}", read.wrongs, read.mended);
    read.drawing
}

/// Paints a block on a layer.
fn paint(drawing: &Drawing, canvas: Id, place: usize, colour: u8) -> Drawing {
    let mut drawing = drawing.clone();
    let layers = drawing.canvases.get_mut(&canvas).unwrap();
    let id = layers.list()[place].id;
    let pixels = layers.get_mut(id).unwrap().paint().unwrap();
    pixels.write(Area::new(10 * place as i32, 5, 20, 20), &[[colour, 20, 30, 255]; 400]);
    drawing
}

#[test]
fn different_layers_come_together_and_the_same_one_is_asked_about() {
    let (drawing, canvas) = Drawing::new("Hero", Layers::blank([300, 100], [255; 4]));
    let (_at, ben, ana) = team(|ben| saved(ben, &drawing));
    let (of_ben, of_ana) = (paint(&drawing, canvas, 0, 90), paint(&drawing, canvas, 1, 200));
    saved(&ben, &of_ben);
    ben.commit("Of Ben");
    shared(&ben).git().push().unwrap();
    saved(&ana, &of_ana);
    ana.commit("Of Ana");
    let pulled = shared(&ana).git().pull().unwrap();
    assert!(matches!(&pulled, Merged::Done { combined, .. } if *combined == [NAME]), "{pulled:?}");
    let both = opened(&ana);
    let list = both.canvases[&canvas].list();
    assert!(list[0].pixels() == of_ben.canvases[&canvas].list()[0].pixels());
    assert!(list[1].pixels() == of_ana.canvases[&canvas].list()[1].pixels());
    shared(&ana).git().push().unwrap();
    shared(&ben).git().pull().unwrap();
    assert!(opened(&ben) == both);

    saved(&ben, &paint(&both, canvas, 1, 1));
    ben.commit("Of Ben");
    shared(&ben).git().push().unwrap();
    let mine = paint(&both, canvas, 1, 2);
    saved(&ana, &mine);
    ana.commit("Of Ana");
    let kiln = shared(&ana);
    assert_eq!(kiln.git().pull(), Ok(Merged::Clashes(vec![NAME.into()])));
    assert!(opened(&ana) == mine, "mine, until it is answered");
    let clashes = kiln.git().clashes_in(NAME).unwrap();
    assert!(clashes.len() == 1 && clashes[0].contains("Layer 1"), "{clashes:?}");
}

#[test]
fn the_big_canvas_comes_together() {
    let (_at, ben, ana) = team(|_| ());
    let id: Id = ben.project.about.id.parse().unwrap();
    let with = |mut board: Board, text: &str| {
        board.comments.insert(Id::random(), Comment { text: text.into(), ..Comment::default() });
        board
    };
    let put = |mate: &Mate, board: &Board| {
        grid::write(&mate.project, board, &Map::new(), &VERSION).unwrap();
        mate.commit("The big canvas");
    };
    let base = with(Grid::empty(id).board, "First");
    put(&ben, &base);
    shared(&ben).git().push().unwrap();
    shared(&ana).git().pull().unwrap();
    put(&ben, &with(base.clone(), "Of Ben"));
    shared(&ben).git().push().unwrap();
    put(&ana, &with(base, "Of Ana"));
    let pulled = shared(&ana).git().pull().unwrap();
    assert!(matches!(pulled, Merged::Done { .. }), "{pulled:?}");
    let read = grid::read(&grid::file_of(&ana.project), id).unwrap();
    assert!(read.wrongs.is_empty());
    let mut texts: Vec<_> = read.board.comments.values().map(|comment| &*comment.text).collect();
    texts.sort();
    assert_eq!(texts, ["First", "Of Ana", "Of Ben"]);
}
