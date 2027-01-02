//! The kinds of nodes that every module has: those that count and decide, and the reroute. Wired into the settings of other
//! nodes, they keep the variations of a design on one board.

use std::sync::Arc;

use kiln_base::chance::scatter;

use crate::board::Node;
use crate::fields::Choice;
use crate::form::{Form, NUMBER, Number, Thing, YES_NO, YesNo, is};
use crate::kind::{Asked, Called, Gives, GivesBy, Kind, MenuGroup, Offer, Setting, Takes, amount, choice, number, tick, whole, words};

/// The key of the reroute. What goes out of it is whatever goes in.
pub const REROUTE: &str = "reroute";

/// The name of this part of the menu. What a module adds to it under the same name stands with it.
pub const LOGIC: &str = "Variations and logic";

/// The setting of a Variations node for their names.
const NAMES: &str = "names";
/// Those of one that has none.
const UNNAMED: [&str; 2] = ["First", "Second"];
/// The most variations a node can have: each has a dot.
const VARIATIONS: usize = 12;

/// What a node works out, for `Kind::run`.
type Made = Result<Vec<Option<Arc<dyn Thing>>>, String>;

/// One of the sums, comparisons or rules below.
const fn one(key: &'static str, name: &'static str) -> Choice {
    Choice { key, name }
}

const SUMS: &[Choice] = &[
    one("add", "A + B"),
    one("subtract", "A − B"),
    one("multiply", "A × B"),
    one("divide", "A ÷ B"),
    one("remainder", "Remainder of A ÷ B"),
    one("power", "A to the power B"),
    one("smaller", "The smaller one"),
    one("larger", "The larger one"),
    one("halfway", "Halfway between"),
    one("round", "Round A to steps of B"),
];

const QUESTIONS: &[Choice] = &[
    one("is", "A is B"),
    one("is_not", "A is not B"),
    one("more", "A is more than B"),
    one("less", "A is less than B"),
    one("at_least", "A is at least B"),
    one("at_most", "A is at most B"),
];

const RULES: &[Choice] =
    &[one("all", "Yes when all are"), one("any", "Yes when any is"), one("none", "Yes when none is"), one("one", "Yes when just one is")];

const GIVES_NUMBER: &[Gives] = &[Gives { key: "number", name: "Number", form: NUMBER }];
const GIVES_YES_NO: &[Gives] = &[Gives { key: "yes", name: "Yes or no", form: YES_NO }];
/// The keys of the dots that say whether a variation shows.
const IS: [&str; VARIATIONS] = ["is_1", "is_2", "is_3", "is_4", "is_5", "is_6", "is_7", "is_8", "is_9", "is_10", "is_11", "is_12"];
/// The number of the variation that shows, then whether it is this one: a dot for each, called by its name.
const GIVES_VARIATIONS: [Gives; VARIATIONS + 1] = {
    let mut all = [Gives { key: "number", name: "Which one", form: NUMBER }; VARIATIONS + 1];
    let mut n = 0;
    while n < VARIATIONS {
        all[n + 1] = Gives { key: IS[n], name: "This variation", form: YES_NO };
        n += 1;
    }
    all
};
/// The tick of everything that goes on with one thing or another.
pub const YES: Setting = tick("yes", "Yes", true);
/// A reroute names the form of what goes in. This stands there while nothing does.
const ANYTHING: Form = Form { key: "anything", name: "anything", colour: 0, sets: None };

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: "variations",
        name: "Variations",
        icon: "Variations",
        tip: "Names the variations of a design, such as Day and Night, and says which one shows. Wire it to Switch and If nodes, then change them all here",
        wants: "Pick a variation",
        family: "",
        takes: &[],
        gives: &GIVES_VARIATIONS,
        gives_by: Some(GivesBy {
            first: |node, wired| wired.max(variations(node).len() + 1),
            called: |node, dot| Some(Called::new(variations(node).into_iter().nth(dot.checked_sub(1)?)?)),
        }),
        settings: &[
            whole("shown", "The variation that shows", [1, VARIATIONS as i64], 1, "").named(variations),
            words(NAMES, "Names, with commas between"),
        ],
        run: which,
    },
    Kind {
        key: "number",
        name: "Number",
        icon: "Variable",
        tip: "One number for many nodes: wire it to their sliders",
        wants: "Type a number",
        family: "",
        takes: &[],
        gives: GIVES_NUMBER,
        gives_by: None,
        settings: &[number("number", "Number", 1.0)],
        run: |asked| Ok(vec![Some(Number::thing(asked.number("number")))]),
    },
    Kind {
        key: "maths",
        name: "Maths",
        icon: "Function",
        tip: "Adds, multiplies, rounds and more. A and B can be typed or wired",
        wants: "Type two numbers",
        family: "",
        takes: &[],
        gives: GIVES_NUMBER,
        gives_by: None,
        settings: &[choice("sum", "What it works out", SUMS, "add"), number("a", "A", 1.0), number("b", "B", 1.0)],
        run: maths,
    },
    Kind {
        key: "random",
        name: "Random number",
        icon: "Dice",
        tip: "A number by chance that stays the same until you change the seed",
        wants: "Type two numbers",
        family: "",
        takes: &[],
        gives: GIVES_NUMBER,
        gives_by: None,
        settings: &[
            number("from", "From", 1.0),
            number("to", "To", 10.0),
            amount("seed", "Seed", [1.0, 100.0], 1.0, ""),
            tick("whole", "Whole numbers", true),
        ],
        run: random,
    },
    Kind {
        key: "if_number",
        name: "If, for numbers",
        icon: "Fork",
        tip: "One number when it is yes, another when it is no",
        wants: "Type two numbers",
        family: "",
        takes: &[],
        gives: GIVES_NUMBER,
        gives_by: None,
        settings: &[YES, number("then", "Then", 1.0), number("otherwise", "Otherwise", 0.0)],
        run: |asked| Ok(vec![Some(Number::thing(asked.number(if asked.is_ticked("yes") { "then" } else { "otherwise" })))]),
    },
    Kind {
        key: "yes_no",
        name: "Yes or no",
        icon: "Checkbox",
        tip: "One tick for many nodes: wire it to If nodes and to the ticks of others",
        wants: "Tick it",
        family: "",
        takes: &[],
        gives: GIVES_YES_NO,
        gives_by: None,
        settings: &[YES],
        run: |asked| Ok(vec![yes_no(asked.is_ticked("yes"))]),
    },
    Kind {
        key: "logic",
        name: "And, or, not",
        icon: "Trigger",
        tip: "One yes or no from several: when all are yes, when any is, or when none is",
        wants: "Join a yes or no",
        family: "",
        takes: &[Takes { key: "each", name: "Yes or no", forms: &[YES_NO], many: true, needed: true }],
        gives: GIVES_YES_NO,
        gives_by: None,
        settings: &[choice("rule", "When it says yes", RULES, "all")],
        run: logic,
    },
    Kind {
        key: "compare_numbers",
        name: "Compare numbers",
        icon: "Condition",
        tip: "Whether a number is the same as another, more or less",
        wants: "Type two numbers",
        family: "",
        takes: &[],
        gives: GIVES_YES_NO,
        gives_by: None,
        settings: &[choice("question", "What it asks", QUESTIONS, "is"), number("a", "A", 0.0), number("b", "B", 0.0)],
        run: compare,
    },
    Kind {
        key: REROUTE,
        name: "Reroute",
        icon: "Connector",
        tip: "A point that a wire goes through, to lead it round other things",
        wants: "Join anything",
        family: "",
        takes: &[Takes { key: "in", name: "Anything", forms: &[], many: false, needed: true }],
        gives: &[Gives { key: "out", name: "The same", form: ANYTHING }],
        gives_by: None,
        settings: &[],
        run: |asked| Ok(vec![asked.inputs.first().map(|(_, thing)| thing.clone())]),
    },
];

pub(crate) const MENU: MenuGroup = MenuGroup {
    name: LOGIC,
    colour: 1,
    offers: &[
        offer(
            "variations",
            "Name them, and pick the one to show",
            "variants versions options enum select layer comp composition master day night",
        ),
        offer("if_number", "One number or another", "condition conditional branch switch boolean value"),
        offer("yes_no", "A tick that many nodes follow", "boolean bool true false toggle flag"),
        offer("logic", "One yes or no from several", "logic boolean all any none xor nand nor invert"),
        offer("compare_numbers", "The same, more or less", "equal greater less than condition math maths"),
        offer("number", "One number many sliders follow", "value float integer constant slider"),
        offer("maths", "Add, multiply, round and more", "math add subtract multiply divide modulo power minimum maximum average"),
        offer("random", "By chance, but it stays", "random seed noise dice variation"),
        offer(REROUTE, "Leads a wire round things", "dot pin knot"),
    ],
};

/// A row of the menu for a kind as it is.
const fn offer(kind: &'static str, what: &'static str, also: &'static str) -> Offer {
    Offer { kind, set: None, what, also }
}

fn yes_no(yes: bool) -> Option<Arc<dyn Thing>> {
    Some(Arc::new(YesNo(yes)))
}

/// Whether two numbers are the same but for what counting with fractions loses.
fn is_near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

/// The names of the variations of a node, one at least.
fn variations(node: &Node) -> Vec<String> {
    let names = node.settings.get(NAMES).and_then(|names| names.as_str()).unwrap_or_default();
    let own: Vec<String> = names.split(',').map(str::trim).filter(|name| !name.is_empty()).take(VARIATIONS).map(Into::into).collect();
    if own.is_empty() { UNNAMED.map(Into::into).to_vec() } else { own }
}

/// Which variation shows, as a number and as a yes or no for each.
fn which(asked: &Asked) -> Made {
    let count = variations(&asked.node).len();
    let shown = asked.whole("shown").clamp(1, count);
    Ok([Some(Number::thing(shown as f64))].into_iter().chain((1..=count).map(|n| yes_no(n == shown))).collect())
}

fn maths(asked: &Asked) -> Made {
    let (a, b) = (asked.number("a"), asked.number("b"));
    let answer = match asked.choice("sum").as_str() {
        "subtract" => a - b,
        "multiply" => a * b,
        "divide" => a / b,
        "remainder" => a.rem_euclid(b),
        "power" => a.powf(b),
        "smaller" => a.min(b),
        "larger" => a.max(b),
        "halfway" => a * 0.5 + b * 0.5,
        "round" if b == 0.0 => a,
        "round" => (a / b).round() * b,
        _ => a + b,
    };
    Ok(vec![Some(Number::thing(answer))])
}

fn compare(asked: &Asked) -> Made {
    let (a, b) = (asked.number("a"), asked.number("b"));
    let answer = match asked.choice("question").as_str() {
        "is_not" => !is_near(a, b),
        "more" => a > b && !is_near(a, b),
        "less" => a < b && !is_near(a, b),
        "at_least" => a > b || is_near(a, b),
        "at_most" => a < b || is_near(a, b),
        _ => is_near(a, b),
    };
    Ok(vec![yes_no(answer)])
}

fn logic(asked: &Asked) -> Made {
    let all: Vec<bool> = asked.inputs("each").filter_map(is::<YesNo>).map(|yes| yes.0).collect();
    let yes = all.iter().filter(|yes| **yes).count();
    Ok(vec![yes_no(match asked.choice("rule").as_str() {
        "any" => yes > 0,
        "none" => yes == 0,
        "one" => yes == 1,
        _ => yes == all.len(),
    })])
}

fn random(asked: &Asked) -> Made {
    let (from, to) = (asked.number("from"), asked.number("to"));
    let (from, to) = (from.min(to), from.max(to));
    let part = f64::from(scatter(asked.number("seed") as u32)) / f64::from(u32::MAX);
    // There is no whole number from 1.2 to 1.8: then it is one with a fraction.
    let (first, last) = (from.ceil(), to.floor());
    let is_whole = asked.is_ticked("whole") && first <= last;
    let answer = if is_whole { (first + (part * (last - first + 1.0)).floor()).min(last) } else { from + (to - from) * part };
    Ok(vec![Some(Number::thing(answer))])
}
