//! Tests of working out again what changed, and of the logic nodes.

mod common;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::thread::sleep;
use std::time::{Duration, Instant};

use common::{BLURRED, Made, Project, TALLIED, from_first};
use kiln_nodes::board::{Item, Place};
use kiln_nodes::follow::{Follow, State};
use kiln_nodes::form::{Number, Thing, YesNo, is};
use kiln_nodes::id::Id;
use kiln_nodes::wires::{Dot, From, To};
use kiln_undo::Step;
use serde_json::{Value, json};

/// The tests that count how often something was worked out run one after the other.
static ALONE: Mutex<()> = Mutex::new(());

/// Goes on until nothing is being worked out, as frames do.
fn settle(follow: &mut Follow, project: &mut Project, wanted: &[Place]) -> BTreeMap<Place, State> {
    let since = Instant::now();
    loop {
        let states = follow.refresh(&mut project.whole(), wanted, || {});
        if !states.values().any(|state| *state == State::Working) {
            return states;
        }
        assert!(since.elapsed() < Duration::from_secs(20), "it never ends");
        sleep(Duration::from_millis(1));
    }
}

/// What a canvas shows.
fn shown(project: &mut Project, canvas: Place) -> String {
    project.drawn(canvas).shown(true)
}

/// What a node gives.
fn words(follow: &Follow, place: Place) -> Option<String> {
    follow.passed(&from_first(place)).and_then(|passed| is::<Made>(&*passed.thing)).map(|made| made.0.clone())
}

#[test]
fn a_change_goes_on_to_what_uses_it_and_to_nothing_else() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, side, back) = (project.picture("Front"), project.picture("Side"), project.picture("Back"));
    let (blur, other) = (project.node("blur"), project.node("blur"));
    project.join(front, blur, "picture");
    project.join(side, other, "picture");
    project.join(blur, back, "layer");
    settle(&mut follow, &mut project, &[back, other]);
    assert_eq!(shown(&mut project, back), "Back+blur(Front,10)");
    let other_was = follow.passed(&from_first(other)).unwrap().version;
    let before = BLURRED.load(Ordering::SeqCst);
    project.drawn(front).draw("!");
    let states = follow.refresh(&mut project.whole(), &[back, other], || {});
    assert_eq!((&states[&blur], &states[&back], &states[&other]), (&State::Working, &State::Working, &State::Ready));
    assert_eq!(shown(&mut project, back), "Back+blur(Front,10)", "what was there stays until then");
    settle(&mut follow, &mut project, &[back, other]);
    assert_eq!(shown(&mut project, back), "Back+blur(Front!,10)");
    assert_eq!(BLURRED.load(Ordering::SeqCst), before + 1);
    assert_eq!(follow.passed(&from_first(other)).unwrap().version, other_was);
}

#[test]
fn a_result_that_stays_the_same_ends_there() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, first, second) = (project.picture("Front"), project.node("blur"), project.node("blur"));
    project.join(front, first, "picture");
    project.join(first, second, "picture");
    drop(project.whole().set(first, "size", json!(60)).unwrap());
    settle(&mut follow, &mut project, &[second]);
    let before = BLURRED.load(Ordering::SeqCst);
    drop(project.whole().set(first, "size", json!(70)).unwrap());
    settle(&mut follow, &mut project, &[second]);
    assert_eq!(BLURRED.load(Ordering::SeqCst), before + 1, "only the first one ran");
    drop(project.whole().put_at(&[(first, [500, 500])]));
    settle(&mut follow, &mut project, &[second]);
    assert_eq!(BLURRED.load(Ordering::SeqCst), before + 1, "moving a node changes nothing");
}

#[test]
fn only_what_is_wanted_is_worked_out() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, blur, other) = (project.picture("Front"), project.node("blur"), project.node("blur"));
    project.join(front, blur, "picture");
    project.join(front, other, "picture");
    let states = settle(&mut follow, &mut project, &[blur]);
    assert_eq!(states.keys().copied().collect::<Vec<_>>(), {
        let mut all = vec![front, blur];
        all.sort();
        all
    });
    assert!(follow.passed(&from_first(other)).is_none());
}

#[test]
fn a_node_says_why_it_gives_nothing() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, blur, unknown) = (project.picture("Front"), project.node("blur"), project.node("of_a_newer_kiln"));
    assert_eq!(settle(&mut follow, &mut project, &[blur])[&blur], State::Waits);
    project.join(front, blur, "picture");
    assert_eq!(settle(&mut follow, &mut project, &[blur])[&blur], State::Ready);
    drop(project.whole().set(blur, "size", json!(13)).unwrap());
    assert_eq!(settle(&mut follow, &mut project, &[blur])[&blur], State::Failed("13 is not a good size".into()));
    assert!(matches!(settle(&mut follow, &mut project, &[unknown])[&unknown], State::Failed(_)));
    let wire = project.whole().wires_into(blur)[0].clone();
    drop(project.whole().cut(&wire.to));
    assert_eq!(settle(&mut follow, &mut project, &[blur])[&blur], State::Waits);
    drop(project.whole().remove(&[front]));
    follow.forget_gone(&project.whole());
    assert!(follow.passed(&from_first(front)).is_none());
}

#[test]
fn a_change_goes_through_documents() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (hero, house) = (project.shape("Hero"), project.picture("House"));
    project.join(hero, house, "layer");
    settle(&mut follow, &mut project, &[house]);
    project.drawn(hero).draw(" with a hat");
    settle(&mut follow, &mut project, &[house]);
    assert_eq!(shown(&mut project, house), "House+Hero with a hat");
}

#[test]
fn guides_follow_each_other_and_come_to_rest() {
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (first, second) = (project.picture("First"), project.picture("Second"));
    project.join(first, second, "layer");
    project.join(second, first, "layer");
    settle(&mut follow, &mut project, &[first, second]);
    assert_eq!(shown(&mut project, second), "Second+First");
    assert_eq!(shown(&mut project, first), "First+Second+First", "it is shown there and goes no further");
    let versions = [first, second].map(|canvas| project.drawn(canvas).version);
    settle(&mut follow, &mut project, &[first, second]);
    assert_eq!([first, second].map(|canvas| project.drawn(canvas).version), versions, "nothing changed, so nothing is made again");
    project.drawn(second).draw("!");
    settle(&mut follow, &mut project, &[first, second]);
    assert_eq!(shown(&mut project, first), "First+Second!+First");
}

#[test]
fn a_canvas_that_is_not_read_yet_gives_nothing_and_gets_nothing() {
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (first, second, third) = (project.picture("First"), project.picture("Second"), project.picture("Third"));
    project.join(first, second, "layer");
    project.join(second, third, "layer");
    project.drawn(second).is_closed = true;
    let since = Instant::now();
    while since.elapsed() < Duration::from_millis(100) {
        follow.refresh(&mut project.whole(), &[third], || {});
        sleep(Duration::from_millis(5));
    }
    assert!(project.drawn(second).got.is_empty() && project.drawn(third).got.is_empty(), "nobody is told that nothing comes");
    project.drawn(second).is_closed = false;
    settle(&mut follow, &mut project, &[third]);
    assert_eq!(shown(&mut project, third), "Third+Second+First");
}

#[test]
fn a_source_that_is_gone_is_told_and_comes_back() {
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (first, second) = (project.picture("First"), project.picture("Second"));
    project.join(first, second, "layer");
    settle(&mut follow, &mut project, &[second]);
    let away = project.contents.0.remove(&first).unwrap();
    let canvas = project.boards.get_mut(&first.document).unwrap().canvases.remove(&id_of(first)).unwrap();
    settle(&mut follow, &mut project, &[second]);
    assert_eq!(project.drawn(second).got.values().next(), Some(&(0, None)));
    project.contents.0.insert(first, away);
    project.boards.get_mut(&first.document).unwrap().canvases.insert(id_of(first), canvas);
    settle(&mut follow, &mut project, &[second]);
    assert_eq!(shown(&mut project, second), "Second+First");
}

fn id_of(canvas: Place) -> Id {
    match canvas.item {
        Item::Canvas(id) => id,
        _ => panic!("it is a canvas"),
    }
}

#[test]
fn a_wire_sets_a_setting_between_its_limits() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, blur, number) = (project.picture("Front"), project.node("blur"), project.node("number"));
    project.join(front, blur, "picture");
    drop(project.whole().set(number, "number", json!(-5)).unwrap());
    let from = From { place: number, dot: Dot::new("number") };
    drop(project.whole().join(from, To { place: blur, dot: Dot::new("size") }).unwrap());
    settle(&mut follow, &mut project, &[blur]);
    assert_eq!(words(&follow, blur).as_deref(), Some("blur(Front,0)"));
}

#[test]
fn what_comes_after_follows_while_a_slider_is_dragged() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, first, second) = (project.picture("Front"), project.node("blur"), project.node("blur"));
    project.join(front, first, "picture");
    project.join(first, second, "picture");
    let (since, mut seen) = (Instant::now(), std::collections::BTreeSet::new());
    let mut size = 20.0;
    while seen.len() < 3 {
        assert!(since.elapsed() < Duration::from_secs(20), "the second one never gets a turn");
        size = if size > 40.0 { 20.0 } else { size + 0.01 };
        drop(project.whole().set(first, "size", json!(size)).unwrap());
        follow.refresh(&mut project.whole(), &[second], || {});
        seen.extend(words(&follow, second));
        sleep(Duration::from_millis(1));
    }
}

/// What a logic node gives with these settings.
fn answer(kind: &str, settings: &[(&str, Value)]) -> Value {
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let node = project.node(kind);
    for (key, value) in settings {
        drop(project.whole().set(node, key, value.clone()).unwrap());
    }
    settle(&mut follow, &mut project, &[node]);
    given(&follow, node)
}

/// The number or the yes or no that a node gives.
fn given(follow: &Follow, node: Place) -> Value {
    let passed = |key: &str| follow.passed(&From { place: node, dot: Dot::new(key) }).map(|passed| passed.thing.clone());
    match (passed("number"), passed("yes")) {
        (Some(number), _) => is::<Number>(&*number).unwrap().0.into(),
        (_, Some(yes)) => is::<YesNo>(&*yes).unwrap().0.into(),
        _ => Value::Null,
    }
}

#[test]
fn maths_works_out_each_sum() {
    let sums = [
        ("add", 9.5),
        ("subtract", 5.5),
        ("multiply", 15.0),
        ("divide", 3.75),
        ("remainder", 1.5),
        ("power", 56.25),
        ("smaller", 2.0),
        ("larger", 7.5),
        ("halfway", 4.75),
        ("round", 8.0),
    ];
    for (sum, right) in sums {
        assert_eq!(answer("maths", &[("sum", json!(sum)), ("a", json!(7.5)), ("b", json!(2.0))]), json!(right), "{sum}");
    }
    assert_eq!(answer("maths", &[("sum", json!("divide")), ("b", json!(0))]), json!(0.0), "nothing divides by zero");
}

#[test]
fn numbers_are_compared_without_the_loss_of_fractions() {
    let ask =
        |question: &str, a: f64, b: f64| answer("compare_numbers", &[("question", json!(question)), ("a", json!(a)), ("b", json!(b))]);
    assert_eq!(ask("is", 0.1 + 0.2, 0.3), json!(true));
    for (question, right) in [("is", false), ("is_not", true), ("more", true), ("less", false), ("at_least", true), ("at_most", false)] {
        assert_eq!(ask(question, 3.0, 2.0), json!(right), "{question}");
    }
}

#[test]
fn logic_makes_one_answer_of_several() {
    for (rule, right) in [("all", false), ("any", true), ("none", false), ("one", true)] {
        let (mut project, mut follow) = (Project::new(), Follow::new());
        let (yes, no, logic) = (project.node("yes_no"), project.node("yes_no"), project.node("logic"));
        drop(project.whole().set(no, "yes", json!(false)).unwrap());
        drop(project.whole().set(logic, "rule", json!(rule)));
        for place in [yes, no] {
            let from = From { place, dot: Dot::new("yes") };
            drop(project.whole().join(from, To { place: logic, dot: Dot::new("each") }).unwrap());
        }
        settle(&mut follow, &mut project, &[logic]);
        assert_eq!(given(&follow, logic), json!(right), "{rule}");
    }
}

#[test]
fn chance_stays_between_its_ends_and_is_the_same_again() {
    for seed in 1..40 {
        let number = answer("random", &[("from", json!(6)), ("to", json!(2)), ("seed", json!(seed))]).as_f64().unwrap();
        assert!((2.0..=6.0).contains(&number) && number.fract() == 0.0, "{number}");
    }
    let between = answer("random", &[("from", json!(1.2)), ("to", json!(1.8))]).as_f64().unwrap();
    assert!((1.2..=1.8).contains(&between), "there is no whole number there");
    assert_eq!(answer("random", &[]), answer("random", &[]));
}

#[test]
fn if_gives_one_of_two_numbers() {
    let ask = |yes: bool| answer("if_number", &[("yes", json!(yes)), ("then", json!(4)), ("otherwise", json!(5))]);
    assert_eq!((ask(true), ask(false)), (json!(4.0), json!(5.0)));
}

#[test]
fn variations_say_which_one_shows() {
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let node = project.node("variations");
    let mut ask = |settings: &[(&str, Value)]| {
        for (key, value) in settings {
            drop(project.whole().set(node, key, value.clone()).unwrap());
        }
        settle(&mut follow, &mut project, &[node]);
        let is = |n: usize| follow.passed(&From { place: node, dot: Dot::new(format!("is_{n}")) }).map(|passed| passed.thing.clone());
        let all: Vec<bool> = (1..=12).map_while(is).map(|thing| is_yes(&*thing)).collect();
        (given(&follow, node), all)
    };
    assert_eq!(ask(&[]), (json!(1.0), vec![true, false]), "without names there are two");
    assert_eq!(ask(&[("names", json!(" Day, Night ,, Rain")), ("shown", json!(2))]), (json!(2.0), vec![false, true, false]));
    assert_eq!(ask(&[("names", json!("Day"))]), (json!(1.0), vec![true]), "the last one when there are fewer");
}

fn is_yes(thing: &dyn Thing) -> bool {
    is::<YesNo>(thing).unwrap().0
}

/// What a tally has counted.
fn counted(project: &mut Project, node: Place) -> Value {
    project.whole().node(node).unwrap().settings.get("counted").cloned().unwrap_or_default()
}

#[test]
fn a_node_fills_in_what_it_learns_and_is_not_worked_out_again_for_it() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, tally, blur) = (project.picture("Front"), project.node("tally"), project.node("blur"));
    project.join(front, tally, "picture");
    let mut change = project.whole().join(from_first(tally), To { place: blur, dot: Dot::new("picture") }).unwrap();
    let before = TALLIED.load(Ordering::SeqCst);
    for _ in 0..3 {
        settle(&mut follow, &mut project, &[blur]);
    }
    assert_eq!(counted(&mut project, tally), json!(["Front"]));
    assert_eq!(words(&follow, tally).as_deref(), Some("nothing then Front for picture"), "it knows which dots are used");
    assert_eq!(TALLIED.load(Ordering::SeqCst), before + 1, "what it learned changes nothing of what it gives");
    assert_eq!(follow.take_set(), [project.pictures], "its file has to be saved");
    project.drawn(front).draw("!");
    settle(&mut follow, &mut project, &[blur]);
    settle(&mut follow, &mut project, &[blur]);
    assert_eq!(words(&follow, tally).as_deref(), Some("Front then Front! for picture"), "it goes on from the last time");
    change.undo(&mut project.whole());
    for _ in 0..2 {
        settle(&mut follow, &mut project, &[tally]);
    }
    assert_eq!(words(&follow, tally).as_deref(), Some("Front! then Front! for "));
}

#[test]
fn what_a_node_learned_is_back_after_undo() {
    let _alone = ALONE.lock();
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, tally) = (project.picture("Front"), project.node("tally"));
    project.join(front, tally, "picture");
    let mut change = project.whole().edit_node(tally, |node| node.folded = true);
    for _ in 0..2 {
        settle(&mut follow, &mut project, &[tally]);
    }
    change.undo(&mut project.whole());
    assert_eq!(counted(&mut project, tally), Value::Null, "the step knew nothing of it");
    settle(&mut follow, &mut project, &[tally]);
    settle(&mut follow, &mut project, &[tally]);
    assert_eq!(counted(&mut project, tally), json!(["Front"]));
}

/// What a print keeps.
fn kept(project: &mut Project, node: Place) -> Value {
    project.whole().node(node).unwrap().settings.get("kept").cloned().unwrap_or_default()
}

#[test]
fn a_node_keeps_what_a_canvas_takes_of_it() {
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, print, other, back) = (project.picture("Front"), project.node("print"), project.node("print"), project.picture("Back"));
    project.join(front, print, "picture");
    project.join(front, other, "picture");
    project.join(print, back, "layer");
    let all = [back, other];
    settle(&mut follow, &mut project, &all);
    settle(&mut follow, &mut project, &all);
    assert_eq!((kept(&mut project, print), kept(&mut project, other)), (json!(["Front"]), Value::Null));
    assert_eq!(follow.take_set(), [project.pictures], "its file has to be saved");
    assert!(follow.take_set().is_empty());
    project.drawn(front).draw("!");
    settle(&mut follow, &mut project, &all);
    assert_eq!(shown(&mut project, back), "Back+Front", "the canvas changes only when the user changes the node");
    assert_eq!(words(&follow, other).as_deref(), Some("Front!"));
    let shows = follow.shown(other).and_then(|shown| is::<Made>(&*shown.thing)).map(|made| made.0.clone());
    assert_eq!(shows.as_deref(), Some("6 letters"), "what it shows is none of its dots");
}

#[test]
fn a_node_keeps_what_a_canvas_takes_through_a_reroute() {
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (front, print, knot, back) = (project.picture("Front"), project.node("print"), project.node("reroute"), project.picture("Back"));
    project.join(front, print, "picture");
    project.join(print, knot, "in");
    project.join(knot, back, "layer");
    for _ in 0..2 {
        settle(&mut follow, &mut project, &[back]);
    }
    assert_eq!(kept(&mut project, print), json!(["Front"]));
    assert!(follow.is_taken(print) && !follow.is_taken(front));
}

#[test]
fn a_node_that_gives_nothing_yet_begins_with_the_canvas() {
    let (mut project, mut follow) = (Project::new(), Follow::new());
    let (print, blur, back) = (project.node("print"), project.node("blur"), project.picture("Back"));
    project.join(print, back, "layer");
    project.join(blur, back, "layer");
    settle(&mut follow, &mut project, &[back]);
    let states = settle(&mut follow, &mut project, &[back]);
    assert_eq!(kept(&mut project, print), json!(["Back"]));
    assert_eq!((&states[&print], &states[&blur]), (&State::Ready, &State::Waits), "only one that can keep it");
    assert_eq!(shown(&mut project, back), "Back+Back");
}
