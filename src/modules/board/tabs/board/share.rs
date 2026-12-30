//! Public pages: a copy of a board on Kiln's boards server (server/boards), which follows the board while Board is open.
//! Only what `copy` puts in that copy leaves this computer.
use super::*;
use crate::shared_boards::{self as server, Page, Refusal, Taken};
use crate::ui::background::{self, Pending};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const EVERY: Duration = Duration::from_secs(1);
/// A change is sent once the board has rested this long, not at each letter.
const REST: Duration = Duration::from_secs(3);
/// After a try that failed, offline for example.
const TRY_AGAIN: Duration = Duration::from_secs(30);
/// The longest side of a picture on a page, and its JPEG quality: sharp enough to look at, small enough for the limit.
const PICTURE_SIDE: u32 = 1000;
const PICTURE_QUALITY: u8 = 82;
const SCREEN_DPI: u32 = 72;

/// What this computer keeps of a page. The key is no one's password: it changes this page only. It is not in the system's
/// password store because that can be missing or forget, and without its key a page could never be taken down.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(super) struct Kept {
    key: String,
    pub name: String,
    /// It must go from the server, which has not said yet that it did.
    stop: bool,
}
type Book = HashMap<String, Kept>;

/// Writes `change` into the file of pages. Read first, since another window may have added some.
fn write(store: &Path, change: impl FnOnce(&mut Book)) -> anyhow::Result<Book> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut book = read(store)?;
    change(&mut book);
    crate::util::files::save_json(store, &book)?;
    Ok(book)
}
fn read(store: &Path) -> anyhow::Result<Book> {
    match std::fs::read(store) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Book::new()),
        Err(e) => Err(e.into()),
    }
}

/// A picture as a page shows it.
pub(super) struct Pic {
    sha: String,
    jpeg: Vec<u8>,
}
impl Pic {
    fn of(img: &Img) -> Option<Pic> {
        let whole = image::RgbaImage::from_raw(img.w, img.h, img.rgba.to_vec()).filter(|p| p.width() > 0 && p.height() > 0)?;
        let by = f64::from(PICTURE_SIDE) / f64::from(img.w.max(img.h));
        let small = if by < 1.0 {
            let side = |full: u32| ((f64::from(full) * by).round() as u32).max(1);
            image::imageops::thumbnail(&whole, side(img.w), side(img.h))
        } else {
            whole
        };
        let (w, h) = small.dimensions();
        let jpeg = crate::imgfmt::jpeg(w, h, &small, PICTURE_QUALITY, SCREEN_DPI, crate::util::colour_space::Space::Srgb).ok()?;
        Some(Pic { sha: crate::util::text::sha256_hex(&jpeg), jpeg })
    }
}
/// The pictures made so far, by their number in the file.
type Pics = HashMap<u32, Arc<Pic>>;

/// The cards of a column that visitors see.
pub(super) fn on_page(column: &Column) -> impl Iterator<Item = &Card> {
    column.cards.iter().filter(|c| !c.archived && !c.hidden)
}

/// The numbers of the pictures on the page of `bd`.
fn pictures_on(bd: &Bd) -> HashSet<u32> {
    let cards = bd.columns.iter().flat_map(on_page).filter(|_| bd.share.shows.pictures);
    cards.flat_map(|c| &c.images).copied().collect()
}

/// The public copy of a board: everything a visitor can get, and nothing else.
fn copy(bd: &Bd, pics: &Pics) -> Value {
    let shows = bd.share.shows;
    let cards = || bd.columns.iter().flat_map(on_page);
    // Only labels that a visitor meets on a card: the name of another one can be private.
    let worn: Vec<usize> = (0..bd.labels.len()).filter(|l| shows.labels && cards().any(|c| c.labels.contains(l))).collect();
    let card = |c: &Card| {
        let mut out = json!({ "title": if shows.titles { c.name().to_string() } else { key(bd, c.id) } });
        let mut put = |name: &str, value: Value| {
            out[name] = value;
        };
        if shows.labels {
            put("labels", c.labels.iter().filter_map(|l| worn.iter().position(|w| w == l)).collect());
        }
        if shows.dates {
            put("start", json!(c.start));
            put("due", json!(c.due));
        }
        if shows.texts {
            put("text", json!(c.text));
        }
        if shows.steps {
            put("steps", json!(c.checks));
        }
        if shows.owners {
            put("who", json!(c.who));
        }
        if shows.comments {
            put("comments", c.comments.iter().map(|n| json!({ "date": n.date, "text": n.text })).collect());
        }
        if shows.pictures {
            put("pictures", c.images.iter().filter_map(|i| pics.get(i)).map(|p| p.sha.as_str()).collect());
        }
        out
    };
    let column = |c: &Column| json!({ "name": c.name, "color": c.color, "cards": on_page(c).map(card).collect::<Value>() });
    let sizes: HashMap<&str, usize> = pictures_on(bd).iter().filter_map(|i| pics.get(i)).map(|p| (p.sha.as_str(), p.jpeg.len())).collect();
    json!({
        "name": bd.name,
        "color": bd.color,
        "labels": worn.iter().map(|l| json!([bd.labels[*l].0, bd.labels[*l].1])).collect::<Value>(),
        "columns": bd.columns.iter().map(column).collect::<Value>(),
        "pictures": sizes,
    })
}

/// One sending of a board, in the background.
struct Job {
    board: Bd,
    imgs: HashMap<u32, Img>,
    pics: Pics,
}
struct Sent {
    board: Bd,
    pics: Pics,
    /// The copy, as it was sent.
    body: Value,
    said: Result<Taken, Refusal>,
}
impl Job {
    /// Makes the copy, with the pictures that are not made yet.
    fn copy(&mut self) -> Value {
        let on = pictures_on(&self.board);
        self.pics.retain(|id, _| on.contains(id));
        for (id, img) in self.imgs.iter().filter(|(id, _)| on.contains(id)) {
            if !self.pics.contains_key(id)
                && let Some(pic) = Pic::of(img)
            {
                self.pics.insert(*id, Arc::new(pic));
            }
        }
        copy(&self.board, &self.pics)
    }
    fn send_pictures(&self, page: &Page, taken: Taken) -> Result<Taken, Refusal> {
        for sha in &taken.missing {
            if let Some(pic) = self.pics.values().find(|p| p.sha == *sha) {
                server::send_picture(page, sha, &pic.jpeg)?;
            }
        }
        Ok(taken)
    }
    /// Sends the board to its page, unless visitors would see the same as `last`.
    fn update(mut self, page: &Page, last: &Value, taken: Taken) -> Sent {
        let body = self.copy();
        let said = if body == *last {
            Ok(taken)
        } else {
            server::update(page, &body.to_string()).and_then(|taken| self.send_pictures(page, taken))
        };
        Sent { board: self.board, pics: self.pics, body, said }
    }
    /// Makes a page for the board. It is written down as one that must go, until the board takes it (`claim`): so a page is
    /// never left behind that nobody can take down.
    fn create(mut self, store: Option<PathBuf>) -> Result<(String, Sent), Refusal> {
        let store = store.ok_or_else(|| Refusal::Later("Kiln has no folder for its settings".into()))?;
        let body = self.copy();
        let (page, taken) = server::create(&body.to_string())?;
        let kept = Kept { key: page.key.clone(), name: self.board.name.clone(), stop: true };
        if let Err(e) = write(&store, |book| {
            book.insert(page.id.clone(), kept);
        }) {
            let _ = server::stop(&page);
            return Err(Refusal::Later(format!("couldn't write {}: {e:#}", store.display())));
        }
        // A picture that did not get there goes with the next update.
        let said = self.send_pictures(&page, taken);
        Ok((page.id, Sent { board: self.board, pics: self.pics, body, said }))
    }
}

/// How the page of a board stands.
#[derive(Default)]
pub(super) struct State {
    /// The board as it was last sent.
    sent: Option<Bd>,
    body: Value,
    pub taken: Taken,
    pics: Pics,
    /// The board as last seen, and since when it is like that.
    seen: Option<(Bd, Instant)>,
    job: Option<Pending<Sent>>,
    pub trouble: Option<Refusal>,
    again: Option<Instant>,
}
impl State {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    /// Whether visitors see `board` as it is.
    pub fn shows(&self, board: &Bd) -> bool {
        self.sent.as_ref() == Some(board)
    }
    /// Whether `board` must be sent now.
    fn due(&mut self, board: &Bd, now: Instant) -> bool {
        if self.shows(board) || matches!(self.trouble, Some(Refusal::Gone | Refusal::TakenDown)) {
            return false;
        }
        if self.seen.as_ref().is_none_or(|(seen, _)| seen != board) {
            self.seen = Some((board.clone(), now));
            // What was too large may fit now.
            if matches!(self.trouble, Some(Refusal::TooLarge { .. })) {
                self.again = None;
            }
        }
        let rested = self.sent.is_none() || self.seen.as_ref().is_some_and(|(_, since)| now - *since >= REST);
        rested && self.job.is_none() && self.again.is_none_or(|t| now >= t)
    }
    fn take(&mut self, sent: Sent, now: Instant) {
        self.pics = sent.pics;
        match sent.said {
            Ok(taken) => {
                (self.sent, self.body, self.taken) = (Some(sent.board), sent.body, taken);
                (self.trouble, self.again) = (None, None);
            }
            Err(why) => {
                self.again = Some(now + TRY_AGAIN);
                self.trouble = Some(why);
            }
        }
    }
}

/// The window, and the page it asks about stopping.
pub(super) struct Open {
    pub board: usize,
    pub stop: Option<String>,
}

#[derive(Default)]
pub(super) struct Shares {
    store: Option<PathBuf>,
    book: Book,
    states: HashMap<String, State>,
    /// A page that is being made, and the board it is for: None once that is gone.
    making: Option<Pending<Result<(String, Sent), Refusal>>>,
    making_for: Option<usize>,
    /// Why the last page was not made.
    pub refused: Option<Refusal>,
    stopping: Option<Pending<Vec<(String, bool)>>>,
    stop_again: Option<Instant>,
    /// The user was told that a page could not be stopped yet.
    told: bool,
    poll: Option<Instant>,
    pub window: Option<Open>,
}

impl Shares {
    pub fn load() -> Shares {
        let test = cfg!(test) || crate::dev_env("KILN_INPUT").is_ok() || crate::dev_env("KILN_SCENARIO").is_ok();
        Shares::at(crate::shell::data_dir(test).map(|d| d.join("board_pages.json")))
    }
    fn at(store: Option<PathBuf>) -> Shares {
        let book = store.as_deref().and_then(|s| read(s).ok()).unwrap_or_default();
        Shares { store, book, ..Shares::default() }
    }
    pub fn open(&mut self, board: usize) {
        self.refused = None;
        self.window = Some(Open { board, stop: None });
    }
    pub fn move_boards(&mut self, to: impl Fn(usize) -> Option<usize>) {
        self.making_for = self.making_for.and_then(&to);
        self.window = self.window.take().and_then(|w| Some(Open { board: to(w.board)?, ..w }));
    }
    pub fn making(&self) -> bool {
        self.making.is_some()
    }
    /// Whether this computer can change that page.
    pub fn owns(&self, id: &str) -> bool {
        self.book.get(id).is_some_and(|k| !k.stop)
    }
    pub fn state(&self, id: &str) -> Option<&State> {
        self.states.get(id)
    }
    /// The pages this computer made that show none of `boards`, by their name.
    pub fn others(&self, boards: &[Bd]) -> Vec<(String, String)> {
        let here = |id: &str| boards.iter().any(|b| b.share.id == id);
        let others = self.book.iter().filter(|(id, k)| !k.stop && !here(id));
        let mut others: Vec<_> = others.map(|(id, k)| (id.clone(), k.name.clone())).collect();
        others.sort_by_key(|(id, name)| (name.to_lowercase(), id.clone()));
        others
    }
    /// Changes what is kept of the pages, here and in the file.
    fn note(&mut self, change: impl Fn(&mut Book)) {
        change(&mut self.book);
        if let Some(Err(e)) = self.store.as_deref().map(|s| write(s, &change)) {
            notify(Level::Warn, format!("Couldn't keep the list of public boards: {e:#}"));
        }
    }
    fn page(&self, id: &str) -> Option<Page> {
        self.book.get(id).map(|k| Page { id: id.to_string(), key: k.key.clone() })
    }
}

impl Board {
    fn sending(&self, k: usize, pics: Pics) -> Job {
        let board = self.doc.boards[k].clone();
        let on = pictures_on(&board);
        let imgs = self.imgs.iter().filter(|(id, _)| on.contains(id)).map(|(id, img)| (*id, img.clone())).collect();
        Job { board, imgs, pics }
    }
    /// A page is not a step of undo (`step_board`).
    pub(super) fn set_share(&mut self, k: usize, share: Share) {
        self.past.keep_share(k, &share, self.doc.boards.len());
        self.doc.boards[k].share = share;
    }
    pub(super) fn make_page(&mut self, k: usize) {
        if self.shares.making() {
            return;
        }
        let (job, store) = (self.sending(k, Pics::new()), self.shares.store.clone());
        // A page that was made must be written down before Kiln closes.
        let saving = background::saving();
        self.shares.refused = None;
        self.shares.making_for = Some(k);
        self.shares.making = Some(background::start(move || {
            let _saving = saving;
            job.create(store)
        }));
    }
    /// The board takes the page that was made for it.
    fn claim(&mut self, made: Result<(String, Sent), Refusal>) {
        let Some(k) = self.shares.making_for.take() else {
            // Its board is gone, and so must the page.
            if let Ok((id, _)) = made {
                self.shares.book = self.shares.store.as_deref().and_then(|s| read(s).ok()).unwrap_or_default();
                self.stop_page(&id);
            }
            return;
        };
        match made {
            Ok((id, sent)) => {
                self.shares.book = self.shares.store.as_deref().and_then(|s| read(s).ok()).unwrap_or_default();
                self.shares.note(|book| {
                    if let Some(kept) = book.get_mut(&id) {
                        kept.stop = false;
                    }
                });
                let share = Share { id: id.clone(), ..self.doc.boards[k].share.clone() };
                self.set_share(k, share);
                let mut state = State::default();
                state.take(sent, Instant::now());
                // The board has its page now, which is no change to send.
                if let Some(sent) = &mut state.sent {
                    sent.share.id.clone_from(&id);
                }
                self.shares.states.insert(id, state);
            }
            Err(why) => self.shares.refused = Some(why),
        }
    }
    /// Takes the page off the server, now or once that can be reached. The board that had it forgets it.
    pub(super) fn stop_page(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        for k in 0..self.doc.boards.len() {
            if self.doc.boards[k].share.id == id {
                let share = Share { id: String::new(), ..self.doc.boards[k].share.clone() };
                self.set_share(k, share);
            }
        }
        self.shares.states.remove(id);
        self.shares.note(|book| {
            if let Some(kept) = book.get_mut(id) {
                kept.stop = true;
            }
        });
        (self.shares.stop_again, self.shares.told) = (None, false);
    }
    /// Keeps the pages up to date; call it once a frame, also while the tab is hidden.
    pub(super) fn share_sync(&mut self, ctx: &egui::Context) {
        if let Some(made) = background::done(&mut self.shares.making) {
            self.claim(made.unwrap_or_else(|| Err(Refusal::Later("it broke off".into()))));
            self.flush_undo(ctx);
        }
        let now = Instant::now();
        for state in self.shares.states.values_mut() {
            match background::done(&mut state.job) {
                Some(Some(sent)) => state.take(sent, now),
                Some(None) => state.again = Some(now + TRY_AGAIN),
                None => {}
            }
        }
        self.sweep(now);
        if !self.doc.boards.iter().any(|b| self.shares.owns(&b.share.id)) {
            return;
        }
        ctx.request_repaint_after(EVERY);
        if self.shares.poll.is_some_and(|t| now - t < EVERY) {
            return;
        }
        self.shares.poll = Some(now);
        for k in 0..self.doc.boards.len() {
            self.follow(k, now);
        }
    }
    fn follow(&mut self, k: usize, now: Instant) {
        let board = &self.doc.boards[k];
        let id = board.share.id.clone();
        if !self.shares.owns(&id) || !self.shares.states.entry(id.clone()).or_default().due(board, now) {
            return;
        }
        if self.shares.book.get(&id).is_some_and(|kept| kept.name != board.name) {
            let name = board.name.clone();
            self.shares.note(|book| {
                if let Some(kept) = book.get_mut(&id) {
                    kept.name.clone_from(&name);
                }
            });
        }
        let Some(page) = self.shares.page(&id) else { return };
        let state = &self.shares.states[&id];
        let (last, taken) = (state.body.clone(), state.taken.clone());
        let job = self.sending(k, state.pics.clone());
        if let Some(state) = self.shares.states.get_mut(&id) {
            state.job = Some(background::start(move || job.update(&page, &last, taken)));
        }
    }
    /// Takes down the pages that must go.
    fn sweep(&mut self, now: Instant) {
        if let Some(done) = background::done(&mut self.shares.stopping) {
            let (gone, left): (Vec<_>, Vec<_>) = done.unwrap_or_default().into_iter().partition(|(_, gone)| *gone);
            if !gone.is_empty() {
                self.shares.note(|book| book.retain(|id, _| !gone.iter().any(|(g, _)| g == id)));
            }
            if !left.is_empty() {
                self.shares.stop_again = Some(now + TRY_AGAIN);
                if !std::mem::replace(&mut self.shares.told, true) {
                    let what = "Couldn't reach the server, so the public page is still up. Kiln tries again while Board is open";
                    notify(Level::Warn, what);
                }
            }
        }
        let pages: Vec<Page> = self.shares.book.iter().filter(|(_, k)| k.stop).filter_map(|(id, _)| self.shares.page(id)).collect();
        if pages.is_empty() || self.shares.stopping.is_some() || self.shares.stop_again.is_some_and(|t| now < t) {
            return;
        }
        let work = move || pages.iter().map(|page| (page.id.clone(), server::stop(page).is_ok())).collect();
        self.shares.stopping = Some(background::start(work));
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/share/tests.rs"]
mod tests;
