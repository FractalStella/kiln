//! Tests of selecting, of what is done to the pixels of a layer that is no stroke, and of their steps for undo.

mod common;

use common::{BLUE, RED, SIZE, simple, stroke};
use kiln_layers::{Area, Pixels, Reshape};
use kiln_paint::{Job, On, Painting, Step};
use kiln_selections::{Selection, fill};

fn steps_of(painting: &mut Painting) -> Vec<Step> {
    std::iter::from_fn(|| painting.take_step()).collect()
}

fn top(painting: &Painting) -> On {
    On { layer: painting.layers().list()[1].id, mask: false }
}

fn drawn(painting: &Painting) -> Pixels {
    painting.layers().list()[1].pixels().unwrap().clone()
}

fn rectangle(x: i32, y: i32, w: i32, h: i32) -> Option<Selection> {
    Selection::rectangle(Area::new(x, y, w, h))
}

fn job(on: On, moves: bool) -> Job {
    if moves { Job::moves(on, "Job") } else { Job::new(on, "Job") }
}

#[test]
fn selecting_is_a_step_that_changes_nothing_of_the_drawing() {
    let mut painting = Painting::new(simple());
    let version = painting.version();
    painting.select(rectangle(0, 0, 10, 10));
    assert!(steps_of(&mut painting).is_empty(), "it is not over yet");
    painting.end_select("Select");
    let mut steps = steps_of(&mut painting);
    assert_eq!((steps.len(), &*steps[0].name, painting.version()), (1, "Select", version));
    painting.turn(&mut steps[0].before);
    assert!(painting.selection().is_none() && painting.version() == version);
    painting.turn(&mut steps[0].before);
    assert!(painting.selection() == rectangle(0, 0, 10, 10).as_ref());
}

#[test]
fn a_stroke_and_a_job_stay_in_the_selection() {
    let mut painting = Painting::new(simple());
    let (on, before) = (top(&painting), drawn(&painting));
    let inside = Area::new(40, 20, 20, 30);
    painting.select(Selection::rectangle(inside));
    stroke(&mut painting, on, BLUE, 30.0).unwrap();
    painting.work(job(on, false), |pixels| *pixels = pixels.map(|[_, g, b, _]| [7, g, b, 255])).unwrap();
    let after = drawn(&painting);
    assert!(after.read(inside).iter().all(|pixel| pixel[0] == 7));
    let out = |pixels: &Pixels| -> Vec<[u8; 4]> {
        pixels
            .read(Area::whole(SIZE))
            .into_iter()
            .zip(0..)
            .filter(|(_, n)| !inside.contains([n % SIZE[0] as i32, n / SIZE[0] as i32]))
            .map(|(pixel, _)| pixel)
            .collect()
    };
    assert!(out(&after) == out(&before));
    painting.work(job(on, true), |pixels| *pixels = Pixels::new(SIZE)).unwrap();
    assert!(drawn(&painting).drawn().is_empty(), "pixels that are moved are not kept in");
}

#[test]
fn a_job_is_one_step_however_often_it_is_drawn() {
    let mut painting = Painting::new(simple());
    let (on, before) = (top(&painting), drawn(&painting));
    painting.begin_job(job(on, false)).unwrap();
    for x in [0, 20, 60] {
        painting.draw_job(|pixels| fill(pixels, &rectangle(x, 0, 10, 10).unwrap(), [RED[0], RED[1], RED[2], 255], false));
    }
    painting.lift(0.0);
    let after = drawn(&painting);
    assert_eq!((after.get([25, 5]), after.get([65, 5])), (before.get([25, 5]), [RED[0], RED[1], RED[2], 255]), "each from the start");
    let mut steps = steps_of(&mut painting);
    assert_eq!((steps.len(), &*steps[0].name), (1, "Job"));
    painting.turn(&mut steps[0].before);
    assert!(drawn(&painting) == before);
}

#[test]
fn a_job_that_is_dropped_leaves_nothing() {
    let mut painting = Painting::new(simple());
    let (on, before) = (top(&painting), painting.layers().clone());
    painting.select(rectangle(0, 0, 10, 10));
    painting.end_select("Select");
    painting.begin_job(job(on, true)).unwrap();
    painting.draw_job(|pixels| *pixels = Pixels::new(SIZE));
    painting.select(rectangle(5, 5, 10, 10));
    painting.cancel();
    assert!(*painting.layers() == before && painting.selection() == rectangle(0, 0, 10, 10).as_ref());
    assert_eq!(steps_of(&mut painting).len(), 1);
}

#[test]
fn a_locked_layer_says_why_not() {
    let mut painting = Painting::new(simple());
    let on = top(&painting);
    painting.change(true, |layers| layers.get_mut(on.layer).unwrap().lock_pixels = true);
    assert!(painting.begin_job(job(on, false)).is_err() && painting.begin_job(job(on, true)).is_err());
}

#[test]
fn another_size_is_one_step_and_nothing_is_selected_then() {
    let mut painting = Painting::new(simple());
    let before = painting.layers().clone();
    painting.select(rectangle(0, 0, 10, 10));
    painting.reshape(&Reshape::Frame(Area::new(0, 0, 50, 40)), "Crop");
    assert!(painting.layers().size() == [50, 40] && painting.selection().is_none());
    let mut steps = steps_of(&mut painting);
    assert_eq!((steps.len(), &*steps[0].name), (1, "Crop"));
    painting.turn(&mut steps[0].before);
    assert!(*painting.layers() == before);
}
