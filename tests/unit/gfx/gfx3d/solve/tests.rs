use super::*;

fn row(parts: &[(usize, f64)]) -> Row {
    let mut row = Row { at: [0; 6], by: [0.0; 6], len: parts.len() };
    parts.iter().enumerate().for_each(|(k, (at, by))| (row.at[k], row.by[k]) = (*at, *by));
    row
}

#[test]
fn equations_that_disagree_meet_in_the_middle() {
    let solver = Solver::new(vec![row(&[(0, 1.0)]), row(&[(0, 1.0)]), row(&[(0, -1.0), (2, 1.0)])], 3, 1);
    let mut x = [0.0, 7.0, 0.0];
    solver.solve(&[1.0, 3.0, 5.0], &mut x);
    assert!((x[0] - 2.0).abs() < 1e-9 && (x[2] - 7.0).abs() < 1e-9, "{x:?}");
    assert_eq!(x[1], 7.0, "nothing is said about it");
}
/// Large enough to be cut apart, in two pieces that have nothing to do with each other.
#[test]
fn a_large_net_is_solved_exactly() {
    const N: usize = 40;
    let at = |piece: usize, x: usize, y: usize| piece * N * N + y * N + x;
    let place = |i: usize| ((i * 7919) % 101) as f64 / 10.0;
    let (mut rows, mut answers) = (vec![], vec![]);
    let mut ask = |a: usize, b: usize| {
        rows.push(row(&[(a, -1.0), (b, 1.0)]));
        answers.push(place(b) - place(a));
    };
    for piece in 0..2 {
        for i in 0..N {
            for k in 1..N {
                ask(at(piece, k - 1, i), at(piece, k, i));
                ask(at(piece, i, k - 1), at(piece, i, k));
            }
        }
    }
    for i in [0, N * N] {
        rows.push(row(&[(i, 1.0)]));
        answers.push(place(i));
    }
    let solver = Solver::new(rows, 2 * N * N, 1);
    let mut x = vec![0.0; 2 * N * N];
    solver.solve(&answers, &mut x);
    assert!(x.iter().enumerate().all(|(i, x)| (x - place(i)).abs() < 1e-6));
    assert!(solver.at.len() < 2 * N * N * 24, "{} entries: the order does not keep it small", solver.at.len());
}
#[test]
fn an_order_has_everything_once() {
    let net: Vec<Vec<u32>> = (0..500u32).map(|i| [i.wrapping_sub(1), i + 1].into_iter().filter(|j| *j < 500).collect()).collect();
    let mut order = spread(&net);
    order.sort_unstable();
    assert_eq!(order, (0..500).collect::<Vec<_>>());
    assert!(spread(&[]).is_empty());
}
