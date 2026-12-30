//! The server that shows public boards (server/boards): what Board sends there, and what it answers.
use anyhow::Context;
use serde_json::Value;
use std::time::Duration;

/// Where public boards are kept.
const SERVER: &str = "https://boards.fractalstella.com";
/// How long one request may take: a picture on a slow line needs a while.
const PATIENCE: Duration = Duration::from_secs(60);

/// Why the server did not take something.
#[derive(Clone, PartialEq, Debug)]
pub enum Refusal {
    /// No connection, or the server is busy or full: the same can work later.
    Later(String),
    TooLarge {
        bytes: u64,
        limit: u64,
    },
    /// The one who runs the server took the page down.
    TakenDown,
    /// There is no such page, or the key is not its own.
    Gone,
}

/// The name of a page and the key that changes it.
#[derive(Clone)]
pub struct Page {
    pub id: String,
    pub key: String,
}

impl Page {
    /// Picked here and not by the server, so that they can be kept before the page is there: else a page whose answer got
    /// lost could never be taken down.
    pub fn new() -> anyhow::Result<Page> {
        let mut random = [0; 12 + 32];
        getrandom::fill(&mut random).map_err(|e| anyhow::anyhow!("no random numbers: {e}"))?;
        let (id, key) = random.split_at(12);
        Ok(Page { id: crate::util::text::hex_bytes(id), key: crate::util::text::hex_bytes(key) })
    }
}

/// What the server says to a board it took.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Taken {
    /// The pictures it does not have yet, by their SHA-256.
    pub missing: Vec<String>,
    pub bytes: u64,
    pub limit: u64,
}

fn server() -> String {
    crate::dev_env("KILN_BOARDS_SERVER").unwrap_or_else(|_| SERVER.into())
}

/// The server as people read it.
pub fn server_name() -> String {
    server().split("//").last().unwrap_or_default().to_string()
}

pub fn link(id: &str) -> String {
    format!("{}/b/{id}", server())
}

/// Makes `page`, which shows `board`.
pub fn create(page: &Page, board: &str) -> Result<Taken, Refusal> {
    ask("POST", &format!("/api/boards/{}", page.id), &page.key, board.as_bytes()).map(|said| taken(&said))
}

pub fn update(page: &Page, board: &str) -> Result<Taken, Refusal> {
    ask("PUT", &format!("/api/boards/{}", page.id), &page.key, board.as_bytes()).map(|said| taken(&said))
}

pub fn send_picture(page: &Page, sha: &str, jpeg: &[u8]) -> Result<(), Refusal> {
    ask("PUT", &format!("/api/boards/{}/pictures/{sha}", page.id), &page.key, jpeg).map(|_| ())
}

/// Wipes the page from the server. One that is not there any more is as good.
pub fn stop(page: &Page) -> Result<(), Refusal> {
    match ask("DELETE", &format!("/api/boards/{}", page.id), &page.key, &[]) {
        Ok(_) | Err(Refusal::Gone | Refusal::TakenDown) => Ok(()),
        Err(why) => Err(why),
    }
}

fn taken(said: &Value) -> Taken {
    let missing = said["missing"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
    Taken { missing, bytes: said["bytes"].as_u64().unwrap_or(0), limit: said["limit"].as_u64().unwrap_or(0) }
}

fn ask(method: &str, path: &str, key: &str, body: &[u8]) -> Result<Value, Refusal> {
    let (status, said) = request(method, path, key, body).map_err(|e| Refusal::Later(format!("{e:#}")))?;
    read(status, said)
}

/// What an answer means. A web server or a hotel's sign-in page can answer in the server's place: only the server's own JSON
/// says that a page is gone, since its key is thrown away then.
fn read(status: u16, said: Value) -> Result<Value, Refusal> {
    let own = said["error"].is_string();
    match status {
        200..300 if said.is_object() => Ok(said),
        404 if own => Err(Refusal::Gone),
        410 if own => Err(Refusal::TakenDown),
        413 if own => Err(Refusal::TooLarge { bytes: said["bytes"].as_u64().unwrap_or(0), limit: said["limit"].as_u64().unwrap_or(0) }),
        _ => Err(Refusal::Later(said["error"].as_str().map_or_else(|| format!("the server answered {status}"), String::from))),
    }
}

fn request(method: &str, path: &str, key: &str, body: &[u8]) -> anyhow::Result<(u16, Value)> {
    let request = ureq::http::Request::builder()
        .method(method)
        .uri(format!("{}{path}", server()))
        .header("Authorization", format!("Bearer {key}"))
        .header("User-Agent", "kiln")
        .body(body)
        .context("making the request")?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        // The body of an error says what is wrong.
        .http_status_as_error(false)
        .timeout_global(Some(PATIENCE))
        .build()
        .into();
    let mut answer = agent.run(request).context("reaching the server")?;
    let status = answer.status().as_u16();
    // A web server in front of it answers errors of its own as a page.
    Ok((status, answer.body_mut().read_json().unwrap_or_default()))
}

#[cfg(test)]
#[path = "../../tests/unit/platform/shared_boards/tests.rs"]
mod tests;
