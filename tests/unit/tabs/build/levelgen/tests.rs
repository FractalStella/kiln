use super::*;
#[test]
fn generators_make_connected_floor() {
    for k in [GenKind::Dungeon, GenKind::Cave, GenKind::Maze, GenKind::Arena] {
        let o = GenOpts { kind: k, seed: 7, ..GenOpts::default() };
        let p = make_plan(&o);
        let n = p.f.iter().flatten().filter(|b| **b).count();
        assert!(n > 40, "{k:?} too small: {n}");
        let start = (0..p.h).flat_map(|z| (0..p.w).map(move |x| (x, z))).find(|(x, z)| p.f[*z][*x]).unwrap();
        let mut seen = vec![vec![false; p.w]; p.h];
        let mut st = vec![start];
        seen[start.1][start.0] = true;
        let mut c = 0;
        while let Some((x, z)) = st.pop() {
            c += 1;
            for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, nz) = ((x as i32 + dx) as usize, (z as i32 + dz) as usize);
                if nx < p.w && nz < p.h && p.f[nz][nx] && !seen[nz][nx] {
                    seen[nz][nx] = true;
                    st.push((nx, nz));
                }
            }
        }
        if k != GenKind::Arena {
            assert_eq!(c, n, "{k:?} not connected");
        }
        let [f, w, _] = plan_boxes(&p, 2.0, 3.0, 0.2, true);
        assert!(!f.is_empty() && !w.is_empty());
    }
}
