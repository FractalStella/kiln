//! The boards that tests and screenshots work on.
use super::*;

impl Board {
    pub(super) fn fill_sample(&mut self) {
        let mut id = 0;
        let mut c = |t: &str, kind: u8, l: &[usize], due: &str, who: &str, pr: u8, pts: u32, ch: &[(bool, &str)]| {
            id += 1;
            Card {
                id,
                title: t.into(),
                kind,
                labels: l.to_vec(),
                due: due.into(),
                who: who.into(),
                priority: pr,
                points: pts,
                checks: ch.iter().map(|(d, s)| (*d, s.to_string())).collect(),
                ..Card::default()
            }
        };
        let cols = [
            vec![c("Chapter 3 route", 3, &[3], "", "Ash", 2, 0, &[]), c("Night version of the bar", 0, &[0], "", "", 0, 2, &[])],
            vec![
                c("Write chapter 3 branches", 2, &[3], "2026-12-02", "Ash", 2, 5, &[]),
                c("Sketch Mira's outfit variants", 0, &[0], "2026-11-28", "June", 2, 3, &[(false, "Casual"), (false, "Swimwear")]),
            ],
            vec![
                c(
                    "Rig Mira's idle loop",
                    0,
                    &[0],
                    "2026-11-20",
                    "June",
                    3,
                    8,
                    &[(true, "Bones"), (true, "Weights"), (false, "Breathing"), (false, "Blink")],
                ),
                c("Bedroom background, evening", 0, &[0], "2026-11-22", "Ash", 2, 3, &[]),
                c("Gallery unlock screen", 0, &[1], "", "Kit", 2, 5, &[(true, "Layout"), (false, "Save slots")]),
            ],
            vec![
                c("Footstep foley pass", 5, &[2], "2026-11-18", "Kit", 1, 2, &[(true, "Wood"), (true, "Carpet")]),
                c("Choice timer crashes on load", 1, &[1, 4], "2026-11-16", "Kit", 4, 3, &[]),
            ],
            vec![
                c("Main menu music loop", 0, &[2], "", "Ash", 2, 3, &[(true, "Mix"), (true, "Loop point")]),
                c("Prologue script", 2, &[3], "", "Ash", 2, 5, &[]),
            ],
        ];
        let bd = &mut self.doc.boards[0];
        bd.name = "Game".into();
        bd.icon = "🎮".into();
        for (col, cards) in bd.columns.iter_mut().zip(cols) {
            col.cards = cards;
        }
        bd.next_id = id;
        bd.columns[1].cards[0].parent = 1;
        bd.columns[2].cards[2].blocks = vec![9];
        bd.columns[1].cards[1].comments.push(Comment { date: today_s(), text: "Keep the palette warm".into() });
        let mut art = Bd { name: "Art".into(), key: "ART".into(), icon: "🎨".into(), color: PALETTE[0], ..Bd::default() };
        art.next_id = 1;
        art.columns[1].cards.push(Card { id: 1, title: "Key art".into(), priority: 3, ..Card::default() });
        self.doc.boards.push(art);
        self.open = vec![0, 1];
        self.pb = 0;
        self.picked = vec![3];
    }
}
