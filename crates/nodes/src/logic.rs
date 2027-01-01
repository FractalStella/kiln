//! The kinds of nodes that every module has: those that count and decide, and the reroute. Wired into the settings of other
//! nodes, they keep the variations of a design on one board.

use std::sync::Arc;

use crate::fields::Choice;
use crate::form::{Form, NUMBER, Number, Thing, YES_NO, YesNo, is};
use crate::kind::{Asked, Gives, Kind, MenuGroup, Offer, Setting, Takes, amount, choice, number, tick};

/// The key of the reroute. What goes out of it is whatever goes in.
pub const REROUTE: &str = "reroute";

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
const YES: Setting = tick("yes", "Yes", true);
/// A reroute names the form of what goes in. This stands there while nothing does.
const ANYTHING: Form = Form { key: "anything", name: "anything", sets: None };

pub(crate) const KINDS: &[Kind] = &[
    Kind {
        key: "number",
        name: "Number",
        icon: "variable",
        tip: "One number for many nodes: wire it to their sliders",
        wants: "Type a number",
        takes: &[],
        gives: GIVES_NUMBER,
        settings: &[number("number", "Number", 1.0)],
        run: |asked| Ok(vec![Some(Number::thing(asked.number("number")))]),
    },
    Kind {
        key: "maths",
        name: "Maths",
        icon: "maths",
        tip: "Adds, multiplies, rounds and more. A and B can be typed or wired",
        wants: "Type two numbers",
        takes: &[],
        gives: GIVES_NUMBER,
        settings: &[choice("sum", "What it works out", SUMS, "add"), number("a", "A", 1.0), number("b", "B", 1.0)],
        run: maths,
    },
    Kind {
        key: "random",
        name: "Random number",
        icon: "dice",
        tip: "A number by chance that stays the same until you change the seed",
        wants: "Type two numbers",
        takes: &[],
        gives: GIVES_NUMBER,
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
        icon: "fork",
        tip: "One number when it is yes, another when it is no",
        wants: "Type two numbers",
        takes: &[],
        gives: GIVES_NUMBER,
        settings: &[YES, number("then", "Then", 1.0), number("otherwise", "Otherwise", 0.0)],
        run: |asked| Ok(vec![Some(Number::thing(asked.number(if asked.is_ticked("yes") { "then" } else { "otherwise" })))]),
    },
    Kind {
        key: "yes_no",
        name: "Yes or no",
        icon: "checkbox",
        tip: "One tick for many nodes: wire it to If nodes and to the ticks of others",
        wants: "Tick it",
        takes: &[],
        gives: GIVES_YES_NO,
        settings: &[YES],
        run: |asked| Ok(vec![yes_no(asked.is_ticked("yes"))]),
    },
    Kind {
        key: "logic",
        name: "And, or, not",
        icon: "trigger",
        tip: "One yes or no from several: when all are yes, when any is, or when none is",
        wants: "Join a yes or no",
        takes: &[Takes { key: "each", name: "Yes or no", forms: &[YES_NO], many: true, needed: true }],
        gives: GIVES_YES_NO,
        settings: &[choice("rule", "When it says yes", RULES, "all")],
        run: logic,
    },
    Kind {
        key: "compare_numbers",
        name: "Compare numbers",
        icon: "condition",
        tip: "Whether a number is the same as another, more or less",
        wants: "Type two numbers",
        takes: &[],
        gives: GIVES_YES_NO,
        settings: &[choice("question", "What it asks", QUESTIONS, "is"), number("a", "A", 0.0), number("b", "B", 0.0)],
        run: compare,
    },
    Kind {
        key: REROUTE,
        name: "Reroute",
        icon: "node",
        tip: "A point that a wire goes through, to lead it round other things",
        wants: "Join anything",
        takes: &[Takes { key: "in", name: "Anything", forms: &[], many: false, needed: true }],
        gives: &[Gives { key: "out", name: "The same", form: ANYTHING }],
        settings: &[],
        run: |asked| Ok(vec![asked.inputs.first().map(|(_, thing)| thing.clone())]),
    },
];

pub(crate) const MENU: MenuGroup = MenuGroup {
    name: "Logic",
    icon: "fork",
    what: "Numbers, yes or no, if",
    offers: &[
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

/// Turns a seed into a number that looks like chance, and is the same on every computer. The numbers in it are from a
/// published search for the ones that mix best (Chris Wellons' hash-prospector, public domain).
fn scatter(mut seed: u32) -> u32 {
    seed = (seed ^ (seed >> 16)).wrapping_mul(0x7feb_352d);
    seed = (seed ^ (seed >> 15)).wrapping_mul(0x846c_a68b);
    seed ^ (seed >> 16)
}
