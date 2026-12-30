//! What is done to cards and to whole boards.
use super::*;

/// The letters of a board's key.
pub(super) const KEY_MOST: usize = 6;

impl Board {
    pub(super) fn add_label(bd: &mut Bd, name: &str) -> Option<usize> {
        let n = name.trim();
        if n.is_empty() {
            return None;
        }
        if let Some(k) = bd.labels.iter().position(|l| l.0.eq_ignore_ascii_case(n)) {
            return Some(k);
        }
        bd.labels.push((n.to_string(), PALETTE[bd.labels.len() % PALETTE.len()]));
        Some(bd.labels.len() - 1)
    }
    pub(super) fn new_card(&mut self, b: usize, col: usize, title: &str, parent: u32, lane: Option<&str>) -> u32 {
        let g = self.group;
        let bd = &mut self.doc.boards[b];
        let col = col.min(bd.columns.len().saturating_sub(1));
        if bd.columns.is_empty() {
            bd.columns.push(Column::default());
        }
        bd.next_id += 1;
        let id = bd.next_id;
        let t = today_s();
        let made = match crate::team::load().mine() {
            Some(me) => format!("Created by {}", me.name),
            None => "Created".to_string(),
        };
        let mut c = Card { id, title: title.to_string(), parent, created: t.clone(), log: vec![(t, made)], ..Card::default() };
        if let Some(l) = lane {
            set_lane(&mut c, g, l);
        }
        bd.columns[col].cards.push(c);
        id
    }
    /// Moves the picked cards to column `col`. Those that are in it stay where they stand, and all stay picked.
    pub(super) fn set_status(&mut self, col: usize) {
        let (b, picked) = (self.pb, self.picked_ids());
        let Some(bd) = self.doc.boards.get(b) else { return };
        let moving: Vec<u32> = picked.iter().copied().filter(|id| find(bd, *id).is_some_and(|at| at.0 != col)).collect();
        self.move_cards(b, &moving, b, col, None, None);
        self.picked = picked;
    }
    pub(super) fn move_cards(&mut self, b: usize, ids: &[u32], to: usize, col: usize, before: Option<u32>, lane: Option<&str>) {
        if b >= self.doc.boards.len() || to >= self.doc.boards.len() || col >= self.doc.boards[to].columns.len() {
            return;
        }
        let order: Vec<u32> =
            self.doc.boards[b].columns.iter().flat_map(|c| c.cards.iter().map(|x| x.id)).filter(|id| ids.contains(id)).collect();
        if order.is_empty() {
            return;
        }
        let t = today_s();
        let g = self.group;
        let idx = before
            .and_then(|x| self.doc.boards[to].columns[col].cards.iter().position(|c| c.id == x))
            .unwrap_or(self.doc.boards[to].columns[col].cards.len());
        let at = if b == to {
            idx - self.doc.boards[to].columns[col].cards[..idx].iter().filter(|c| order.contains(&c.id)).count()
        } else {
            idx
        };
        let me = crate::team::load().mine().map(|m| m.name.clone()).filter(|_| !cfg!(test));
        let by = me.as_ref().map_or_else(String::new, |n| format!(" by {n}"));
        let mut moving = vec![];
        for id in &order {
            let Some((c, i)) = find(&self.doc.boards[b], *id) else { continue };
            let mut card = self.doc.boards[b].columns[c].cards.remove(i);
            let (from_name, to_name) = (self.doc.boards[b].columns[c].name.clone(), self.doc.boards[to].columns[col].name.clone());
            if b != to {
                card.log.push((t.clone(), format!("Moved from board {} to {}", self.doc.boards[b].name, self.doc.boards[to].name)));
            } else if c != col {
                card.log.push((t.clone(), format!("{from_name} → {to_name}{by}")));
                if self.doc.boards[to].columns[col].state == 2
                    && card.who.trim().is_empty()
                    && let Some(me) = &me
                {
                    card.who = me.clone();
                }
            }
            moving.push(card);
        }
        if b != to {
            let names = self.doc.boards[b].labels.clone();
            self.doc.boards[b].forget(&order);
            for card in &mut moving {
                let tb = &mut self.doc.boards[to];
                tb.next_id += 1;
                if let Some(draft) = self.drafts.remove(&(b, card.id)) {
                    self.drafts.insert((to, tb.next_id), draft);
                }
                card.id = tb.next_id;
                card.parent = 0;
                card.blocks.clear();
                let ls: Vec<usize> = card
                    .labels
                    .iter()
                    .filter_map(|l| names.get(*l))
                    .map(|(n, c)| {
                        let k = Board::add_label(tb, n);
                        if let Some(k) = k {
                            tb.labels[k].1 = *c;
                        }
                        k
                    })
                    .flatten()
                    .collect();
                card.labels = ls;
            }
        }
        // After the labels and the parent are those of the new board: a lane is a value of the board it is on.
        if let Some(l) = lane {
            for card in &mut moving {
                set_lane(card, g, l);
            }
        }
        let new_ids: Vec<u32> = moving.iter().map(|c| c.id).collect();
        let cards = &mut self.doc.boards[to].columns[col].cards;
        let at = at.min(cards.len());
        for (k, c) in moving.into_iter().enumerate() {
            cards.insert(at + k, c);
        }
        self.pb = to;
        self.picked = new_ids;
    }
    pub(super) fn each(&mut self, e: Edit) {
        let ids = self.picked_ids();
        let b = self.pb;
        let t = today_s();
        if let Edit::Hide(hide) = e {
            return self.hide_cards(b, &ids, hide);
        }
        for id in &ids {
            let Some(c) = card_mut(&mut self.doc.boards[b], *id) else { continue };
            match &e {
                Edit::Prio(p) => c.priority = *p,
                Edit::Kind(k) => c.kind = *k,
                Edit::Archive(a) => {
                    c.archived = *a;
                    c.log.push((t.clone(), if *a { "Archived" } else { "Restored" }.into()));
                }
                Edit::Who(w) => c.who = w.clone(),
                Edit::Due(d) => c.due = d.clone(),
                Edit::Points(p) => c.points = *p,
                Edit::Hide(_) => {}
                Edit::Parent(p) => {
                    if *p != c.id {
                        c.parent = *p
                    }
                }
                Edit::Label(k, on) => {
                    if *on {
                        if !c.labels.contains(k) {
                            c.labels.push(*k);
                        }
                    } else {
                        c.labels.retain(|x| x != k);
                    }
                }
            }
        }
        if matches!(e, Edit::Archive(true)) {
            self.picked.clear();
        }
    }
    pub(super) fn delete_and_offer_undo(&mut self, b: usize, ids: &[u32]) {
        let Some(bd) = self.doc.boards.get(b) else { return };
        let gone: Vec<&Card> = ids.iter().filter_map(|id| card(bd, *id)).collect();
        let what = match gone.as_slice() {
            [] => return,
            [c] => format!("Deleted “{}”", c.name()),
            many => crate::util::text::pl(format!("Deleted {} card(s)", many.len())),
        };
        // A step of its own, so that the button below the board takes back only this.
        self.commit_now();
        self.delete_cards(b, ids);
        self.deleted = Some(Deleted { after: self.doc.clone(), what });
    }
    // A new card must be seen: it takes the filtered owner, and filters that would still hide it go off.
    pub(super) fn fit_filter(&mut self, b: usize, id: u32) {
        if !self.quick.who.is_empty() {
            let who = self.quick.who.clone();
            if let Some(c) = card_mut(&mut self.doc.boards[b], id) {
                c.who = who;
            }
        }
        let f = self.flt();
        let bd = &self.doc.boards[b];
        let blocked = blocked_set(bd);
        let hidden = find(bd, id).is_some_and(|(ci, k)| !shows(&f, bd, &bd.columns[ci], &bd.columns[ci].cards[k], &blocked));
        if hidden {
            self.quick = Quick::default();
            self.filter.clear();
            notify(Level::Info, "Filters cleared so the new card shows");
        }
    }
    pub(super) fn delete_cards(&mut self, b: usize, ids: &[u32]) {
        let Some(bd) = self.doc.boards.get_mut(b) else { return };
        for col in &mut bd.columns {
            col.cards.retain(|c| !ids.contains(&c.id));
        }
        bd.forget(ids);
        self.picked.retain(|x| !ids.contains(x));
    }
    pub(super) fn duplicate(&mut self) {
        let b = self.pb;
        let ids = self.picked_ids();
        let mut out = vec![];
        for id in ids {
            let Some((c, i)) = find(&self.doc.boards[b], id) else { continue };
            let mut n = self.doc.boards[b].columns[c].cards[i].clone();
            self.doc.boards[b].next_id += 1;
            n.id = self.doc.boards[b].next_id;
            n.title = format!("{} (copy)", n.name());
            n.comments.clear();
            // The other cards wait for the original only.
            n.blocks.clear();
            n.log = vec![(today_s(), format!("Copied from {}", key(&self.doc.boards[b], id)))];
            out.push(n.id);
            self.doc.boards[b].columns[c].cards.insert(i + 1, n);
        }
        if !out.is_empty() {
            self.picked = out;
        }
    }
    /// The colour, icon and key of a board that has none yet: not those of the others.
    pub(super) fn dress(&self, bd: &mut Bd) {
        let n = self.doc.boards.len();
        bd.color = PALETTE[(n * 5 + 7) % PALETTE.len()];
        bd.icon = marks::ICONS[(n * 7) % marks::ICONS.len()].0.to_string();
        bd.key = free_name(n + 1, |n| format!("B{n}"), |key| self.has_key(key));
    }
    fn has_key(&self, key: &str) -> bool {
        self.doc.boards.iter().any(|b| b.key == key)
    }
    /// Adds a board and shows it. Gives its place.
    pub(super) fn add_board(&mut self, bd: Bd) -> usize {
        // A step of its own: undo tells boards apart by their place and name.
        self.commit_now();
        self.push_board(bd)
    }
    /// `add_board` for one of several that come in one step.
    pub(super) fn push_board(&mut self, bd: Bd) -> usize {
        self.doc.boards.push(bd);
        let k = self.doc.boards.len() - 1;
        self.open.push(k);
        self.active = k;
        k
    }
    pub(super) fn new_board(&mut self, from: Option<usize>) {
        let named = |name: &str| self.doc.boards.iter().any(|b| b.name == name);
        let Some(old) = from.and_then(|k| self.doc.boards.get(k)) else {
            let name = free_name(self.doc.boards.len() + 1, |n| format!("Board {n}"), named);
            let mut bd = Bd { name, ..Bd::default() };
            self.dress(&mut bd);
            self.settings = Some(self.add_board(bd));
            return;
        };
        let name = numbered_name(&format!("{} copy", old.name), " ", named);
        let numbered = |n: usize| {
            let n = n.to_string();
            old.key.chars().take(KEY_MOST - n.len()).chain(n.chars()).collect::<String>()
        };
        let key = free_name(2, numbered, |key| self.has_key(key));
        let copy = Bd { name, key, link: String::new(), share: Share::default(), ..old.clone() };
        self.add_board(copy);
    }
    pub(super) fn delete_board(&mut self, k: usize) {
        if self.doc.boards.len() <= 1 || k >= self.doc.boards.len() {
            return;
        }
        self.commit_now();
        let gone = self.doc.boards.remove(k);
        self.leave_page(&gone.share.id);
        self.move_boards(|b| (b != k).then_some(if b > k { b - 1 } else { b }));
    }
    /// The boards have other places now: `to` gives the new one, None for a board that is gone. Everything that is kept for a
    /// board or a card by its place goes along.
    pub(super) fn move_boards(&mut self, to: impl Fn(usize) -> Option<usize>) {
        let card = |(b, id): CardAt| Some((to(b)?, id));
        self.open = self.open.iter().filter_map(|b| to(*b)).collect();
        if self.open.is_empty() {
            self.open.push(0);
        }
        self.active = to(self.active).unwrap_or(self.open[0]);
        self.split = self.split.and_then(&to);
        match to(self.pb) {
            Some(b) => self.pb = b,
            None => {
                self.pb = 0;
                self.picked.clear();
            }
        }
        self.settings = self.settings.and_then(&to);
        self.live.target = self.live.target.and_then(&to);
        self.shares.move_boards(&to);
        self.quick_add = self.quick_add.take().and_then(|(b, col, lane, title)| Some((to(b)?, col, lane, title)));
        self.drafts = std::mem::take(&mut self.drafts).into_iter().filter_map(|(at, d)| Some((card(at)?, d))).collect();
        self.asked.pictures = self.asked.pictures.and_then(card);
        self.asked.file = self.asked.file.and_then(card);
        self.roadmap = std::mem::take(&mut self.roadmap).into_iter().filter_map(|((pane, b), r)| Some(((pane, to(b)?), r))).collect();
    }
    /// The cards other modules sent here (`mailbox`).
    pub(super) fn take_mail(&mut self) {
        for (kind, payload) in crate::modules::mailbox::take("board") {
            if kind != "card" {
                continue;
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&payload) else { continue };
            let b = self.active.min(self.doc.boards.len() - 1);
            let label = v["label"].as_str().unwrap_or("").to_string();
            let id = self.new_card(b, 0, v["title"].as_str().unwrap_or("Card"), 0, None);
            let bd = &mut self.doc.boards[b];
            let l = bd.labels.iter().position(|l| !label.is_empty() && l.0 == label);
            if let Some(c) = card_mut(bd, id) {
                c.text = v["text"].as_str().unwrap_or("").to_string();
                c.labels = l.into_iter().collect();
                c.priority = match v["priority"].as_u64().unwrap_or(1) {
                    0 => 1,
                    1 => 2,
                    _ => 3,
                };
                if label == "Bug" {
                    c.kind = 1;
                }
                if let Some(d) = v["due"].as_str().filter(|d| crate::util::time::is_date(d)) {
                    c.due = d.to_string();
                }
                if let Some(k) = v["kind"].as_u64() {
                    c.kind = (k as u8).min(KINDS.len() as u8 - 1);
                }
                c.log = vec![(today_s(), format!("Sent from {}", v["from"].as_str().unwrap_or("Playtest")))];
            }
        }
    }
}
