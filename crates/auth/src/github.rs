//! Signing in to GitHub, in one of three ways: with the browser (`start`, then `wait`), with GitHub's own program
//! (`from_gh`), or with a key the user made on GitHub's site. All three end with `sign_in`. Every function here can take
//! a few seconds, so call them away from the window's thread.

use std::fmt;
use std::process::Stdio;
use std::time::Duration;

use kiln_system::programs::quiet_command;
use serde_json::{Value, json};
use ureq::http::Response;
use ureq::{Body, RequestBuilder};

use crate::keys::{self, Kept};

/// The page where the user can make a key by hand, with the right box already ticked.
pub const KEY_PAGE: &str = "https://github.com/settings/tokens/new?scopes=repo&description=Kiln";

/// How long GitHub may take to answer.
const PATIENCE: Duration = Duration::from_secs(30);

/// Where and how to sign in.
#[derive(Clone, Debug)]
pub struct GitHub {
    /// The number GitHub gave Kiln, so that it can show who asks. Only signing in with the browser needs it.
    pub client: String,
    /// The addresses of GitHub's site and of its answers for programs. Tests put a pretend GitHub there.
    pub site: String,
    pub api: String,
    /// The name of the key in the password store.
    pub key: String,
}

/// The short code the user types on GitHub's page.
#[derive(Clone, Debug)]
pub struct Code {
    pub text: String,
    /// The address of the page.
    pub page: String,
    /// How long to wait before each question whether it was typed.
    pub every: Duration,
    /// GitHub's own name for this sign-in.
    device: String,
}

/// Why GitHub did not do what was asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// GitHub does not accept the key, or not any more: the user has to sign in again.
    Refused,
    /// Anything else, in words to show.
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Refused => write!(f, "GitHub does not accept this sign-in any more"),
            Error::Failed(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

impl GitHub {
    /// The real GitHub.
    pub fn new(client: &str) -> GitHub {
        let [site, api] = ["https://github.com", "https://api.github.com"].map(String::from);
        GitHub { client: client.trim().to_string(), site, api, key: "github".into() }
    }

    /// Starts signing in with the browser: gives the code to type, and the page to type it on.
    pub fn start(&self) -> Result<Code> {
        let said = self.post("login/device/code", &[("scope", "repo read:user")])?;
        let text = |name: &str| said[name].as_str().map(String::from);
        let (Some(device), Some(code)) = (text("device_code"), text("user_code")) else { return Err(why_not(&said)) };
        let page = text("verification_uri").unwrap_or_else(|| format!("{}/login/device", self.site));
        Ok(Code { text: code, page, every: Duration::from_secs(said["interval"].as_u64().unwrap_or(5)), device })
    }

    /// Asks whether the user typed the code: the key when they did, None when to ask again after `code.every`.
    pub fn wait(&self, code: &mut Code) -> Result<Option<String>> {
        let grant = "urn:ietf:params:oauth:grant-type:device_code";
        let said = self.post("login/oauth/access_token", &[("device_code", &code.device), ("grant_type", grant)])?;
        if let Some(key) = said["access_token"].as_str() {
            return Ok(Some(key.to_string()));
        }
        match said["error"].as_str() {
            Some("authorization_pending") => Ok(None),
            Some("slow_down") => {
                code.every += Duration::from_secs(5);
                Ok(None)
            }
            Some("expired_token") => Err(Error::Failed("The code is too old. Start again".into())),
            Some("access_denied") => Err(Error::Failed("The sign-in was cancelled on GitHub".into())),
            _ => Err(why_not(&said)),
        }
    }

    /// Checks a key with GitHub, then saves it. Gives the user's name on GitHub, and where the key went.
    pub fn sign_in(&self, key: &str) -> Result<(String, Kept)> {
        let key = key.trim();
        let name = self.name_of(key)?;
        keys::save(&self.name_key(), &name);
        Ok((name, keys::save(&self.key, key)))
    }

    /// The key of the user who is signed in, to ask GitHub something.
    pub fn key(&self) -> Option<String> {
        keys::read(&self.key)
    }

    /// The name on GitHub of the user who is signed in. It is empty when Kiln does not know it yet and GitHub does not
    /// answer.
    pub fn who(&self) -> Option<String> {
        let key = self.key()?;
        if let Some(name) = keys::read(&self.name_key()) {
            return Some(name);
        }
        // Before the architecture rework, the name was not saved with the key.
        match self.name_of(&key) {
            Ok(name) => {
                keys::save(&self.name_key(), &name);
                Some(name)
            }
            Err(Error::Refused) => None,
            Err(Error::Failed(_)) => Some(String::new()),
        }
    }

    /// Makes an empty repository in the user's account, and gives its address for git.
    pub fn new_repository(&self, name: &str, is_private: bool) -> Result<String> {
        let key = self.key().ok_or(Error::Refused)?;
        let request = asked(ureq::post(format!("{}/user/repos", self.api))).header("Authorization", format!("Bearer {key}"));
        let said = answer(request.send_json(json!({ "name": name, "private": is_private })))?;
        said["clone_url"].as_str().map(String::from).ok_or_else(|| why_not(&said))
    }

    /// Signs out. False when the password store kept the key: Kiln would be signed in again at its next start.
    pub fn sign_out(&self) -> bool {
        keys::forget(&self.name_key());
        keys::forget(&self.key)
    }

    /// Asks GitHub whose key this is.
    fn name_of(&self, key: &str) -> Result<String> {
        let request = asked(ureq::get(format!("{}/user", self.api))).header("Authorization", format!("Bearer {key}"));
        let said = answer(request.call())?;
        said["login"].as_str().map(String::from).ok_or_else(|| why_not(&said))
    }

    /// Asks a page of GitHub's site something about signing in.
    fn post(&self, page: &str, fields: &[(&str, &str)]) -> Result<Value> {
        let request = asked(ureq::post(format!("{}/{page}", self.site)));
        answer(request.send_form(fields.iter().copied().chain([("client_id", self.client.as_str())])))
    }

    /// The name in the password store of the user's name.
    fn name_key(&self) -> String {
        format!("{} name", self.key)
    }
}

/// Takes the key of GitHub's own program, `gh`. None when it is not installed or not signed in.
pub fn from_gh() -> Option<String> {
    let said = quiet_command("gh").args(["auth", "token"]).stdin(Stdio::null()).output().ok()?;
    let key = String::from_utf8_lossy(&said.stdout).trim().to_string();
    (said.status.success() && !key.is_empty()).then_some(key)
}

/// Sets what every question to GitHub needs. An error keeps its answer, as that says what is wrong.
fn asked<B>(request: RequestBuilder<B>) -> RequestBuilder<B> {
    let request = request.header("User-Agent", "kiln").header("Accept", "application/json");
    request.config().http_status_as_error(false).timeout_global(Some(PATIENCE)).build()
}

/// Reads what GitHub answered.
fn answer(response: std::result::Result<Response<Body>, ureq::Error>) -> Result<Value> {
    let mut response = response.map_err(|e| Error::Failed(format!("GitHub does not answer: {e}")))?;
    let status = response.status();
    let said = response.body_mut().read_json::<Value>().unwrap_or_default();
    match status.as_u16() {
        401 => Err(Error::Refused),
        400.. if said.is_null() => Err(Error::Failed(format!("GitHub error {}", status.as_u16()))),
        400.. => Err(why_not(&said)),
        _ => Ok(said),
    }
}

/// GitHub's own words for what it did not do.
fn why_not(said: &Value) -> Error {
    let words = ["error_description", "message", "error"].iter().find_map(|name| said[name].as_str());
    // The message alone can be as short as "Repository creation failed."
    let more = said["errors"][0]["message"].as_str().map(|more| format!(" ({more})")).unwrap_or_default();
    Error::Failed(words.map_or("GitHub gave an answer that Kiln does not understand".into(), |words| format!("GitHub said: {words}{more}")))
}
