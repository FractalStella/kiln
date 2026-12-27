use crate::ui::dialog::{Answer, Dialog};
use crate::{
    modules::{Level, notify},
    platform::{accounts, github},
    theme,
};
use eframe::egui::{self, RichText};
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::Instant,
};

pub const BUILT_IN_CLIENT: Option<&str> = option_env!("KILN_GITHUB_CLIENT_ID");

pub fn client_id(saved: &str) -> String {
    if saved.trim().is_empty() { BUILT_IN_CLIENT.unwrap_or("").trim().to_string() } else { saved.trim().to_string() }
}

pub const TOKEN_PAGE: &str = "https://github.com/settings/tokens/new?scopes=repo&description=Kiln";

/// "Other ways to sign in", unfolded, with a message under it.
const OTHER_WAYS_H: f32 = 5.0 * theme::ROW_H;

#[derive(Default)]
struct State {
    why: String,
    token: String,
    problem: String,
    checking: Option<mpsc::Receiver<anyhow::Result<(String, String)>>>,
    device: Option<(github::Device, Instant)>,
    polling: Option<mpsc::Receiver<anyhow::Result<github::Poll>>>,
    starting: Option<mpsc::Receiver<anyhow::Result<github::Device>>>,
    other_ways: bool,
    then: Vec<&'static str>,
}

static OPEN: Mutex<Option<State>> = Mutex::new(None);
static SIGNED_IN: AtomicU64 = AtomicU64::new(0);
static READY: Mutex<Vec<&'static str>> = Mutex::new(vec![]);

pub fn generation() -> u64 {
    SIGNED_IN.load(Ordering::Relaxed)
}

/// The account window (who is signed in, and Sign out) is open.
static ACCOUNT: AtomicBool = AtomicBool::new(false);
type Known = Option<(u64, Option<String>)>;
/// `who`, read again only after a sign-in or a sign-out: opening the config asks the system for the secret.
static WHO: Mutex<Known> = Mutex::new(None);

/// The name on GitHub of who is signed in.
pub fn who() -> Option<String> {
    let now = generation();
    let mut known = WHO.lock().ok()?;
    if known.as_ref().is_none_or(|(at, _)| *at != now) {
        let cfg = accounts::load();
        *known = Some((now, (!cfg.token.is_empty()).then_some(cfg.login)));
    }
    known.as_ref().and_then(|(_, name)| name.clone())
}

/// The way to the GitHub account from every menu and page: the sign-in window, or who is signed in with Sign out.
pub fn account() {
    if who().is_some() {
        ACCOUNT.store(true, Ordering::Relaxed);
    } else {
        ask("");
    }
}

/// What signing in would show here, with the button for it.
pub fn sign_in_note(ui: &mut egui::Ui, say: &str) {
    ui.add(egui::Label::new(RichText::new(say).color(theme::TEXT_SECONDARY)).wrap());
    if theme::btn(ui, "Sign in to GitHub").clicked() {
        ask("");
    }
}

fn account_window(ctx: &egui::Context) {
    if !ACCOUNT.load(Ordering::Relaxed) {
        return;
    }
    let name = who().unwrap_or_default();
    let answer = Dialog::new("GitHub account").main("Sign out").destroys().cancel("Close").show(ctx, |ui, _| {
        ui.label(format!("Signed in as {name}"));
    });
    if answer == Answer::Main {
        let mut cfg = accounts::load();
        cfg.token.clear();
        cfg.login.clear();
        accounts::save(&cfg);
        // Counts sign-outs too, so tabs holding the GitHub config reload it.
        SIGNED_IN.fetch_add(1, Ordering::Relaxed);
    }
    if !answer.waiting() {
        ACCOUNT.store(false, Ordering::Relaxed);
    }
}

/// Whether GitHub refused the login Kiln has. git's own login failing is something else: signing in here does not help it.
pub fn is_auth_error(message: &str) -> bool {
    let m = message.to_lowercase();
    if m.contains("git's own login") {
        return false;
    }
    let refused = |code: &str| {
        ["status: ", "status code ", "status code: ", "http ", "returned error: "].iter().any(|w| m.contains(&format!("{w}{code}")))
    };
    if refused("401") || refused("403") {
        return true;
    }
    [
        "authentication",
        "credentials",
        "rejected the token",
        "no working ssh key",
        "could not read username",
        "access denied",
        "too many redirects or authentication replays",
        "authentication required",
        "invalid username or password",
    ]
    .iter()
    .any(|w| m.contains(w))
}

pub fn ask(why: &str) {
    if let Ok(mut open) = OPEN.lock() {
        open.get_or_insert_with(State::default).why = why.to_string();
    }
}
/// `ask`, and once the user is signed in `ready(then)` answers true once, so the button that asked carries on by itself.
pub fn ask_then(why: &str, then: &'static str) {
    if let Ok(mut ready) = READY.lock() {
        ready.clear();
    }
    if let Ok(mut open) = OPEN.lock() {
        let state = open.get_or_insert_with(State::default);
        state.why = why.to_string();
        if !state.then.contains(&then) {
            state.then.push(then);
        }
    }
}
/// Whether a sign-in asked for with `ask_then(_, then)` has just finished; true only once.
pub fn ready(then: &str) -> bool {
    let Ok(mut ready) = READY.lock() else { return false };
    let Some(i) = ready.iter().position(|t| *t == then) else { return false };
    ready.remove(i);
    true
}
pub fn ask_if_auth(message: &str) -> bool {
    let auth = is_auth_error(message);
    if auth {
        ask(message);
    }
    auth
}

/// A question to GitHub from a button, answered in the background.
pub struct Question<T>(Option<mpsc::Receiver<anyhow::Result<T>>>);

impl<T> Default for Question<T> {
    fn default() -> Self {
        Question(None)
    }
}

impl<T: Send + 'static> Question<T> {
    pub fn busy(&self) -> bool {
        self.0.is_some()
    }

    /// Asks with the login of this computer. Without one it asks nothing: `ask_then(why, then)` opens the sign-in window,
    /// and the button asks again when `ready(then)` says so.
    pub fn ask(
        &mut self,
        ctx: &egui::Context,
        (why, then): (&str, &'static str),
        question: impl FnOnce(&str) -> anyhow::Result<T> + Send + 'static,
    ) {
        let token = accounts::load().token;
        if token.is_empty() {
            return ask_then(why, then);
        }
        let (tx, rx) = mpsc::channel();
        self.0 = Some(rx);
        let (ctx, window) = (ctx.clone(), ctx.viewport_id());
        std::thread::spawn(move || {
            // Refused only when nobody waits for the answer any more.
            let _ = tx.send(question(&token));
            ctx.request_repaint_of(window);
        });
    }

    /// The answer, once. A login that GitHub refused is none: the sign-in window opens with it.
    pub fn answer(&mut self) -> Option<anyhow::Result<T>> {
        let answer = match self.0.as_ref()?.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!("The question to GitHub stopped. Try again")),
        };
        self.0 = None;
        match answer {
            Err(e) if ask_if_auth(&format!("{e:#}")) => None,
            answer => Some(answer),
        }
    }
}

fn check(token: String, state: &mut State, ctx: &egui::Context) {
    let (tx, rx) = mpsc::channel();
    state.checking = Some(rx);
    state.problem.clear();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(github::login(&token).map(|name| (name, token)));
        ctx.request_repaint();
    });
}

fn from_command_line() -> Option<String> {
    let out = crate::quiet_command::quiet_command("gh").args(["auth", "token"]).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|t| !t.is_empty())
}

fn open_page(url: &str) {
    let _ = crate::open_target::open_target(url);
}

pub fn window(ctx: &egui::Context) {
    account_window(ctx);
    let Ok(mut open) = OPEN.lock() else { return };
    let Some(mut held) = open.take() else { return };
    let state = &mut held;
    let cfg = accounts::load();
    let mut close = false;
    if let Some(rx) = &state.checking
        && let Ok(done) = rx.try_recv()
    {
        state.checking = None;
        match done {
            Ok((name, token)) => {
                let mut cfg = accounts::load();
                cfg.token = token;
                cfg.login = name.clone();
                accounts::save(&cfg);
                SIGNED_IN.fetch_add(1, Ordering::Relaxed);
                if state.then.is_empty() {
                    notify(Level::Success, format!("Signed in to GitHub as {name}. Try that again"));
                } else {
                    notify(Level::Success, format!("Signed in to GitHub as {name}"));
                    if let Ok(mut ready) = READY.lock() {
                        ready.append(&mut state.then);
                    }
                }
                close = true;
            }
            Err(e) => state.problem = format!("{e:#}"),
        }
    }
    if let Some(rx) = &state.starting
        && let Ok(done) = rx.try_recv()
    {
        state.starting = None;
        match done {
            Ok(d) => {
                open_page(&d.url);
                ctx.copy_text(d.user_code.clone());
                state.device = Some((d, Instant::now()));
            }
            Err(e) => state.problem = format!("{e:#}"),
        }
    }
    if let Some(rx) = &state.polling
        && let Ok(done) = rx.try_recv()
    {
        state.polling = None;
        match done {
            Ok(github::Poll::Token(t)) => {
                state.device = None;
                check(t, state, ctx);
            }
            Ok(github::Poll::Wait(next)) => {
                if let Some(d) = &mut state.device {
                    d.0.interval = next;
                    d.1 = Instant::now();
                }
            }
            Ok(github::Poll::Failed(e)) => {
                state.device = None;
                state.problem = e;
            }
            Err(e) => {
                state.device = None;
                state.problem = format!("{e:#}");
            }
        }
    }
    if let Some((d, since)) = &state.device
        && state.polling.is_none()
        && since.elapsed().as_secs() >= d.interval.max(3)
    {
        let (tx, rx) = mpsc::channel();
        state.polling = Some(rx);
        let (client, device) = (
            client_id(&cfg.oauth_client),
            github::Device {
                device_code: d.device_code.clone(),
                user_code: d.user_code.clone(),
                url: d.url.clone(),
                interval: d.interval,
                expires: d.expires,
            },
        );
        std::thread::spawn(move || {
            let _ = tx.send(github::device_poll(&client, &device));
        });
    }
    let answer = Dialog::new("Sign in to GitHub").room(OTHER_WAYS_H).show(ctx, |ui, buttons| {
        if !state.why.is_empty() {
            ui.add(egui::Label::new(RichText::new(&state.why).small().color(theme::TEXT_MUTED)).wrap());
        }
        ui.add_space(8.0);
        let busy = state.checking.is_some() || state.starting.is_some();
        if let Some((d, _)) = &state.device {
            ui.label("Type this code on the GitHub page that opened (it is already copied):");
            ui.horizontal(|ui| {
                ui.label(RichText::new(&d.user_code).monospace().size(crate::theme::text::TITLE).color(theme::ACCENT));
                if crate::theme::btn(ui, "Copy code").clicked() {
                    ui.ctx().copy_text(d.user_code.clone());
                    notify(Level::Success, "Code copied");
                }
            });
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Waiting for GitHub…");
                if crate::theme::btn(ui, "Open the page again").clicked() {
                    open_page(&d.url);
                }
            });
        } else {
            let client = client_id(&cfg.oauth_client);
            let mut start_browser = false;
            let mut use_cli = false;
            if !client.is_empty() {
                ui.label("Your browser opens GitHub, where you sign in as usual.");
                ui.add_space(6.0);
                start_browser = crate::theme::primary_button_if(ui, !busy, "", "Sign in with your browser")
                    .on_disabled_hover_text("Wait until the current job is done")
                    .clicked();
            } else {
                ui.label("Already signed in with GitHub's own program (gh)? Use that, with nothing to copy.");
                ui.add_space(6.0);
                use_cli = crate::theme::primary_button_if(ui, !busy, "", "Use the sign-in of GitHub's program")
                    .on_disabled_hover_text("Wait until the current job is done")
                    .clicked();
            }
            ui.add_space(8.0);
            ui.separator();
            if crate::theme::kit::selectable_label(ui, state.other_ways, "Other ways to sign in").clicked() {
                state.other_ways = !state.other_ways;
            }
            if state.other_ways {
                if !client.is_empty()
                    && ui.add_enabled(!busy, crate::theme::kit::Button::new("Use the sign-in of GitHub's program")).clicked()
                {
                    use_cli = true;
                }
                ui.label("Or make a key on GitHub and paste it here:");
                if crate::theme::btn_any(ui, "Open GitHub to make a key")
                    .on_hover_text("Opens the page with the right box already ticked. Press 'Generate token' there, then copy it")
                    .clicked()
                {
                    open_page(TOKEN_PAGE);
                }
                let field = ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut state.token)
                        .id(egui::Id::unique("github_login_token"))
                        .password(true)
                        .hint_text("Paste the key here")
                        .desired_width(f32::INFINITY),
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui
                    .add_enabled(!busy && !state.token.trim().is_empty(), crate::theme::kit::Button::new("Sign in with this key"))
                    .on_disabled_hover_text("Paste a key first, or wait for the check to finish")
                    .clicked()
                    || enter)
                    && !state.token.trim().is_empty()
                {
                    let t = state.token.trim().to_string();
                    check(t, state, ctx);
                }
            }
            if use_cli {
                match from_command_line() {
                    Some(t) => check(t, state, ctx),
                    None => {
                        state.problem = "GitHub's program (gh) is not installed or not signed in. Use “Other ways to sign in”".into();
                        state.other_ways = true;
                    }
                }
            }
            if start_browser {
                let (tx, rx) = mpsc::channel();
                state.starting = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(github::device_start(&client));
                });
            }
        }
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Checking…");
            });
        }
        buttons.error(state.problem.clone());
    });
    if state.checking.is_some() || state.starting.is_some() || state.device.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(300));
    }
    if !close && answer != Answer::Cancel {
        *open = Some(held);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/platform/github_login/tests.rs"]
mod tests;
