//! The cheapest way to part a net in two (a minimum cut, found as a maximum flow with Dinic's method, 1970).

/// Less than this is no room at all: it keeps rounding from sending drops around for ever.
const NOTHING: f64 = 1e-7;

/// Nodes with pipes between them.
pub(super) struct Net {
    /// The pipes of node `n` are `pipes[start[n]..start[n + 1]]`; pipe `i ^ 1` is pipe `i` the other way.
    start: Vec<u32>,
    pipes: Vec<u32>,
    to: Vec<u32>,
    room: Vec<f64>,
    level: Vec<i32>,
    next: Vec<u32>,
}

impl Net {
    /// `n` nodes, then the source and the sink. There is a pipe for each of `pairs`, and for each node one from the
    /// source and one to the sink; `cut` says how wide they are.
    pub(super) fn new(n: usize, pairs: impl Iterator<Item = (usize, usize)>) -> Net {
        let (source, sink) = (n, n + 1);
        let mut to = vec![];
        for (a, b) in pairs.chain((0..n).flat_map(|r| [(source, r), (r, sink)])) {
            to.extend([b as u32, a as u32]);
        }
        let from = |p: usize| to[p ^ 1] as usize;
        let mut start = vec![0u32; n + 3];
        (0..to.len()).for_each(|p| start[from(p) + 1] += 1);
        (0..n + 2).for_each(|i| start[i + 1] += start[i]);
        let mut at = start.clone();
        let mut pipes = vec![0; to.len()];
        for p in 0..to.len() {
            let slot = &mut at[from(p)];
            pipes[*slot as usize] = p as u32;
            *slot += 1;
        }
        Net { start, pipes, room: vec![0.0; to.len()], to, level: vec![], next: vec![] }
    }
    /// Where the flow comes from.
    fn source(&self) -> usize {
        self.start.len() - 3
    }
    /// Where it goes.
    fn sink(&self) -> usize {
        self.start.len() - 2
    }
    /// How far every node is from the source through pipes with room. True when the sink can be reached.
    fn measure(&mut self) -> bool {
        self.level.clear();
        self.level.resize(self.start.len() - 1, -1);
        let (s, t) = (self.source(), self.sink());
        self.level[s] = 0;
        let mut queue = vec![s];
        let mut at = 0;
        while at < queue.len() {
            let a = queue[at];
            at += 1;
            // Nothing past the sink's distance can be on a shortest way.
            if self.level[t] >= 0 && self.level[a] >= self.level[t] {
                break;
            }
            for p in &self.pipes[self.start[a] as usize..self.start[a + 1] as usize] {
                let b = self.to[*p as usize] as usize;
                if self.level[b] < 0 && self.room[*p as usize] > NOTHING {
                    self.level[b] = self.level[a] + 1;
                    queue.push(b);
                }
            }
        }
        self.level[t] >= 0
    }
    /// Sends one flow along a shortest way, or false when there is none left.
    fn send(&mut self, way: &mut Vec<u32>) -> bool {
        let (s, t) = (self.source(), self.sink());
        way.clear();
        let mut a = s;
        while a != t {
            if self.next[a] < self.start[a + 1] {
                let p = self.pipes[self.next[a] as usize];
                let b = self.to[p as usize] as usize;
                if self.room[p as usize] > NOTHING && self.level[b] == self.level[a] + 1 {
                    way.push(p);
                    a = b;
                } else {
                    self.next[a] += 1;
                }
            } else {
                // A dead end: back one pipe, and never into it again.
                let Some(p) = way.pop() else { return false };
                a = self.to[p as usize ^ 1] as usize;
                self.next[a] += 1;
            }
        }
        let least = way.iter().map(|p| self.room[*p as usize]).fold(f64::INFINITY, f64::min);
        for p in way.iter() {
            self.room[*p as usize] -= least;
            self.room[*p as usize ^ 1] += least;
        }
        true
    }
    /// Whether each node ends on the source's side of the cheapest cut. `widths` are the pipes' in the order of `new`.
    pub(super) fn cut(&mut self, widths: impl Iterator<Item = f64>) -> Vec<bool> {
        for (pipe, width) in self.room.chunks_mut(2).zip(widths) {
            pipe.copy_from_slice(&[width, 0.0]);
        }
        let mut way = vec![];
        while self.measure() {
            self.next.clear();
            self.next.extend_from_slice(&self.start[..self.start.len() - 1]);
            while self.send(&mut way) {}
        }
        self.level[..self.source()].iter().map(|l| *l >= 0).collect()
    }
}
