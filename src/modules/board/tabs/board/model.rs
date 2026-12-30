//! What a file of Board holds, and what can be read off it.
use super::*;

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub(super) struct Comment {
    pub date: String,
    pub text: String,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub(super) struct Card {
    pub id: u32,
    pub title: String,
    pub text: String,
    pub kind: u8,
    pub icon: String,
    pub labels: Vec<usize>,
    pub start: String,
    pub due: String,
    pub who: String,
    pub priority: u8,
    pub points: u32,
    pub checks: Vec<(bool, String)>,
    pub images: Vec<u32>,
    pub parent: u32,
    pub blocks: Vec<u32>,
    pub comments: Vec<Comment>,
    pub log: Vec<(String, String)>,
    pub cover: Option<[u8; 3]>,
    pub archived: bool,
    pub created: String,
    pub files: Vec<String>,
    /// Never on the board's public page (`share.rs`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}
/// What the visitors of a public board see of its cards. The rest never leaves this computer.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Shows {
    /// Without it a card shows its key.
    pub titles: bool,
    pub labels: bool,
    pub dates: bool,
    pub texts: bool,
    pub steps: bool,
    pub pictures: bool,
    pub owners: bool,
    pub comments: bool,
}
impl Default for Shows {
    fn default() -> Self {
        Shows { titles: true, labels: true, dates: true, texts: false, steps: false, pictures: false, owners: false, comments: false }
    }
}
/// The public page of a board (`share.rs`).
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
pub(super) struct Share {
    /// Its name on the server, empty while the board is not public.
    pub id: String,
    pub shows: Shows,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Column {
    pub name: String,
    pub cards: Vec<Card>,
    pub color: [u8; 3],
    pub wip: u32,
    pub state: u8,
    pub folded: bool,
}
impl Default for Column {
    fn default() -> Self {
        Column { name: "New column".into(), cards: vec![], color: [130, 120, 112], wip: 0, state: 1, folded: false }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Bd {
    pub name: String,
    pub key: String,
    pub icon: String,
    pub color: [u8; 3],
    pub columns: Vec<Column>,
    pub labels: Vec<(String, [u8; 3])>,
    pub next_id: u32,
    pub link: String,
    pub kinds: Vec<String>,
    pub prios: Vec<String>,
    pub share: Share,
}
impl Bd {
    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.columns.iter().flat_map(|c| &c.cards)
    }
    /// Takes out every link to cards that are gone from this board.
    pub fn forget(&mut self, gone: &[u32]) {
        for c in self.columns.iter_mut().flat_map(|c| &mut c.cards) {
            if gone.contains(&c.parent) {
                c.parent = 0;
            }
            c.blocks.retain(|x| !gone.contains(x));
        }
    }
    /// Its cards go to the column beside it. The last column stays.
    pub fn remove_column(&mut self, k: usize) {
        if self.columns.len() > 1 && k < self.columns.len() {
            let cards = self.columns.remove(k).cards;
            let to = k.min(self.columns.len() - 1);
            self.columns[to].cards.extend(cards);
        }
    }
    /// Takes the label from every card too.
    pub fn remove_label(&mut self, k: usize) {
        self.labels.remove(k);
        for c in self.columns.iter_mut().flat_map(|c| &mut c.cards) {
            c.labels.retain(|x| *x != k);
            for x in c.labels.iter_mut().filter(|x| **x > k) {
                *x -= 1;
            }
        }
    }
    pub fn kind_names(&self) -> Vec<String> {
        (0..KINDS.len()).map(|k| self.kind_name(k as u8)).collect()
    }
    pub fn prio_names(&self) -> Vec<String> {
        (0..PRIORITY.len()).map(|p| self.prio_name(p as u8)).collect()
    }
    pub fn kind_name(&self, k: u8) -> String {
        let k = (k as usize).min(KINDS.len() - 1);
        self.kinds.get(k).filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(|| KINDS[k].0.to_string())
    }
    pub fn prio_name(&self, p: u8) -> String {
        let p = (p as usize).min(PRIORITY.len() - 1);
        self.prios.get(p).filter(|n| !n.trim().is_empty()).cloned().unwrap_or_else(|| PRIORITY[p].to_string())
    }
}
impl Default for Bd {
    fn default() -> Self {
        Bd {
            name: "Board".into(),
            key: "KLN".into(),
            icon: "📋".into(),
            color: [232, 132, 72],
            columns: [
                ("Backlog", 0, [130, 120, 112]),
                ("To do", 1, [92, 160, 232]),
                ("Doing", 2, [232, 180, 80]),
                ("Review", 2, [168, 120, 220]),
                ("Done", 3, [130, 196, 100]),
            ]
            .iter()
            .map(|(n, s, c)| Column { name: n.to_string(), state: *s, color: *c, ..Column::default() })
            .collect(),
            labels: vec![
                ("Art".into(), [214, 96, 150]),
                ("Code".into(), [92, 160, 232]),
                ("Audio".into(), [150, 204, 110]),
                ("Writing".into(), [232, 180, 80]),
                ("Bug".into(), [232, 92, 80]),
            ],
            next_id: 0,
            link: String::new(),
            kinds: vec![],
            prios: vec![],
            share: Share::default(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(super) struct Doc {
    pub v: u32,
    pub boards: Vec<Bd>,
    pub next_img: u32,
}
impl Default for Doc {
    fn default() -> Self {
        Doc { v: 2, boards: vec![Bd::default()], next_img: 0 }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(super) struct Open {
    pub open: Vec<usize>,
    pub active: usize,
    pub split: Option<usize>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Legacy {
    pub columns: Vec<Column>,
    pub labels: Vec<(String, [u8; 3])>,
    pub next_img: u32,
}
/// The place of an epic in `KINDS`: the card others are part of.
pub(super) const EPIC: u8 = 3;
pub(super) const KINDS: [(&str, Color32); 6] = [
    ("Task", crate::theme::GROUP_6),
    ("Bug", crate::theme::GROUP_1),
    ("Story", crate::theme::GROUP_4),
    ("Epic", crate::theme::GROUP_7),
    ("Idea", crate::theme::GROUP_2),
    ("Chore", crate::theme::TEXT_MUTED),
];
pub(super) const PRIORITY: [&str; 5] = ["None", "Low", "Medium", "High", "Urgent"];
pub const STATES: [&str; 5] = ["Backlog", "To do", "In progress", "Done", "Cancelled"];
pub(super) const GROUPS: [&str; 6] = ["No swimlanes", "Owner", "Priority", "Type", "Epic", "Label"];
pub(super) const PALETTE: [[u8; 3]; 12] = [
    [214, 96, 150],
    [92, 160, 232],
    [150, 204, 110],
    [232, 180, 80],
    [232, 92, 80],
    [168, 120, 220],
    [72, 170, 180],
    [220, 132, 72],
    [130, 120, 112],
    [236, 206, 90],
    [110, 132, 220],
    [200, 110, 200],
];
impl Card {
    /// The title as other places show it: a card may have none yet.
    pub(super) fn name(&self) -> &str {
        crate::util::text::or_untitled(&self.title)
    }
}
pub(super) fn key(bd: &Bd, id: u32) -> String {
    format!("{}-{id}", bd.key)
}
pub(super) fn calendar_days(start: &str, due: &str) -> Vec<String> {
    match (crate::util::time::is_date(start).then(|| days(start)).flatten(), crate::util::time::is_date(due).then(|| days(due)).flatten()) {
        (Some(a), Some(z)) if a <= z => (a.max(z - 61)..=z).map(ymd).collect(),
        (_, Some(_)) => vec![due.to_string()],
        (Some(_), None) => vec![start.to_string()],
        _ => vec![],
    }
}
pub(super) fn is_late(due: &str, today: &str) -> bool {
    crate::util::time::is_date(due) && due < today
}
/// The colour of a due date: red only when it is late, quiet once the card is done.
pub(super) fn due_ink(due: &str, today: &str, done: bool) -> Color32 {
    match (done, is_late(due, today)) {
        (true, _) => theme::TEXT_MUTED,
        (_, true) => theme::DANGER,
        _ => theme::TEXT_SECONDARY,
    }
}
pub(super) fn find(bd: &Bd, id: u32) -> Option<(usize, usize)> {
    bd.columns.iter().enumerate().find_map(|(c, col)| col.cards.iter().position(|x| x.id == id).map(|i| (c, i)))
}
pub(super) fn card(bd: &Bd, id: u32) -> Option<&Card> {
    find(bd, id).map(|(c, i)| &bd.columns[c].cards[i])
}
pub(super) fn card_mut(bd: &mut Bd, id: u32) -> Option<&mut Card> {
    find(bd, id).map(|(c, i)| &mut bd.columns[c].cards[i])
}
pub(super) fn blocked_set(bd: &Bd) -> HashSet<u32> {
    bd.columns
        .iter()
        .filter(|c| c.state < 3)
        .flat_map(|c| c.cards.iter())
        .filter(|c| !c.archived)
        .flat_map(|c| c.blocks.iter().copied())
        .collect()
}
pub(super) fn label_text(bd: &Bd, c: &Card) -> String {
    c.labels.iter().filter_map(|l| bd.labels.get(*l).map(|x| x.0.clone())).collect::<Vec<_>>().join(" ")
}
/// What a column of this name most likely stands for.
pub(super) fn state_for(name: &str) -> u8 {
    match name.trim().to_lowercase().as_str() {
        "backlog" | "idea" | "ideas" => 0,
        "doing" | "in progress" | "wip" | "started" | "review" | "testing" => 2,
        "done" | "finished" | "complete" | "completed" | "shipped" => 3,
        "cancelled" | "canceled" | "dropped" => 4,
        _ => 1,
    }
}
/// The colour a new column of this state starts with.
pub(super) fn state_colour(state: u8) -> [u8; 3] {
    [[130, 120, 112], [92, 160, 232], [232, 180, 80], [130, 196, 100], [130, 120, 112]][(state as usize).min(STATES.len() - 1)]
}
pub(super) fn lane_val(c: &Card, g: u8) -> String {
    match g {
        1 => c.who.trim().to_string(),
        2 => c.priority.to_string(),
        3 => c.kind.to_string(),
        4 => c.parent.to_string(),
        5 => c.labels.first().map_or(String::new(), |l| l.to_string()),
        _ => String::new(),
    }
}
pub(super) fn lane_name(bd: &Bd, g: u8, v: &str) -> String {
    let n = v.parse::<usize>().unwrap_or(0);
    match g {
        1 => {
            if v.is_empty() {
                "Unassigned".into()
            } else {
                v.to_string()
            }
        }
        2 => bd.prio_name(n as u8),
        3 => bd.kind_name(n as u8),
        4 => {
            if n == 0 {
                "No epic".into()
            } else {
                card(bd, n as u32).map_or("Removed card".into(), |c| format!("{}  {}", key(bd, c.id), c.name()))
            }
        }
        5 => bd.labels.get(n).filter(|_| !v.is_empty()).map_or("No label".into(), |l| l.0.clone()),
        _ => String::new(),
    }
}
pub(super) fn lane_sort(g: u8, v: &str) -> (i64, String) {
    let n = v.parse::<i64>().unwrap_or(0);
    match g {
        1 => (v.is_empty() as i64, v.to_lowercase()),
        2 => (-n, String::new()),
        4 => (if n == 0 { i64::MAX } else { n }, String::new()),
        5 => (if v.is_empty() { i64::MAX } else { n }, String::new()),
        _ => (n, String::new()),
    }
}
pub(super) fn set_lane(c: &mut Card, g: u8, v: &str) {
    match g {
        1 => c.who = v.to_string(),
        2 => c.priority = v.parse::<u8>().unwrap_or(0).min(4),
        3 => c.kind = v.parse::<u8>().unwrap_or(0).min(KINDS.len() as u8 - 1),
        4 => {
            let p = v.parse().unwrap_or(0);
            if p != c.id {
                c.parent = p;
            }
        }
        5 => match v.parse::<usize>() {
            Ok(k) => {
                c.labels.retain(|x| *x != k);
                c.labels.insert(0, k);
            }
            Err(_) => c.labels.clear(),
        },
        _ => {}
    }
}
pub(super) fn migrate(l: Legacy) -> Doc {
    let mut bd = Bd { name: "Board".into(), columns: l.columns, labels: l.labels, ..Bd::default() };
    let mut n = 0;
    for (k, col) in bd.columns.iter_mut().enumerate() {
        col.state = state_for(&col.name);
        col.color = [[130, 120, 112], [232, 180, 80], [168, 120, 220], [130, 196, 100], [92, 160, 232]][k % 5];
        for c in &mut col.cards {
            n += 1;
            c.id = n;
            c.priority = (c.priority + 1).min(3);
        }
    }
    bd.next_id = n;
    Doc { v: 2, boards: vec![bd], next_img: l.next_img }
}
/// Moves the dates of a card by `by` days; one without dates is due on `day`.
pub(super) fn move_dates(c: &mut Card, by: Option<i64>, day: &str) {
    let mut moved = false;
    for date in [&mut c.start, &mut c.due] {
        if let (Some(at), Some(by)) = (days(date), by) {
            *date = ymd(at + by);
            moved = true;
        }
    }
    if !moved {
        c.due = day.to_string();
    }
}
/// The highest limit of a column, and the highest estimate of a card.
pub(super) const MOST_WIP: u32 = 99;
pub(super) const MOST_POINTS: u32 = 999;
/// Puts right what another program, or a file edited by hand, can get wrong.
pub(super) fn repair(doc: &mut Doc) {
    if doc.boards.is_empty() {
        doc.boards.push(Bd::default());
    }
    for bd in &mut doc.boards {
        if bd.columns.is_empty() {
            bd.columns.push(Column::default());
        }
        let mut seen = HashSet::new();
        let mut next = bd.cards().map(|c| c.id).max().unwrap_or(0).max(bd.next_id);
        for col in &mut bd.columns {
            // The number fields do the same when they are drawn, and drawing must not change the board.
            col.wip = col.wip.min(MOST_WIP);
            col.state = col.state.min(STATES.len() as u8 - 1);
            for c in &mut col.cards {
                c.points = c.points.min(MOST_POINTS);
                c.priority = c.priority.min(PRIORITY.len() as u8 - 1);
                c.kind = c.kind.min(KINDS.len() as u8 - 1);
                if c.id == 0 || !seen.insert(c.id) {
                    next += 1;
                    c.id = next;
                    seen.insert(next);
                }
            }
        }
        bd.next_id = next;
    }
}
