use super::*;
const DEFS: &[Def] = &[
    Def { key: "n", title: "Number", group: "In", inputs: &[number("Value", 2.0, 0.0, 10.0)], outputs: &[("Value", Ty::Number)], tip: "" },
    Def {
        key: "add",
        title: "Add",
        group: "Math",
        inputs: &[number("A", 0.0, -1.0, 1.0), number("B", 0.0, -1.0, 1.0)],
        outputs: &[("Sum", Ty::Number)],
        tip: "",
    },
    Def { key: "shape", title: "Shape", group: "In", inputs: &[], outputs: &[("Shape", Ty::Shape)], tip: "" },
];
const BOOK: Book = Book { defs: DEFS, output: "add" };
#[test]
fn wires_refuse_loops_and_wrong_kinds_and_leave_with_their_node() {
    let mut g = Graph::default();
    let a = g.add(&BOOK, "add", [0.0; 2]).unwrap();
    let b = g.add(&BOOK, "add", [0.0; 2]).unwrap();
    let s = g.add(&BOOK, "shape", [0.0; 2]).unwrap();
    g.connect(&BOOK, Link { from: a, out: 0, to: b, input: 0 }).unwrap();
    assert!(g.connect(&BOOK, Link { from: b, out: 0, to: a, input: 0 }).is_err());
    assert!(g.connect(&BOOK, Link { from: s, out: 0, to: a, input: 1 }).is_err());
    let n = g.add(&BOOK, "n", [0.0; 2]).unwrap();
    g.connect(&BOOK, Link { from: n, out: 0, to: b, input: 0 }).unwrap();
    assert_eq!(g.links.len(), 1);
    g.remove(n);
    assert!(g.links.is_empty());
    assert_eq!(g.value(g.node(b).unwrap(), &BOOK, 1), [0.0; 3]);
}
