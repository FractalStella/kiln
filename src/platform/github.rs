//! GitHub's API: repositories, issues, people, and signing in with a code.
use anyhow::{Result, bail};
use serde_json::{Value, json};

/// What `api` says when the sign-in is no good any more. Only this asks to sign in again: a login that git itself needs
/// is not Kiln's.
pub const TOKEN_REFUSED: &str = "GitHub rejected the token";
/// How long GitHub may take to answer.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

fn asked<B>(request: ureq::RequestBuilder<B>, token: &str) -> ureq::RequestBuilder<B> {
    request
        .header("Authorization", &format!("Bearer {token}"))
        .header("User-Agent", "kiln")
        .header("Accept", "application/vnd.github+json")
        .config()
        // The body of an error says what is wrong.
        .http_status_as_error(false)
        .timeout_global(Some(PATIENCE))
        .build()
}

pub fn api(token: &str, method: &str, url: &str, body: Option<Value>) -> anyhow::Result<Value> {
    let mut answer = match (method, body) {
        ("PATCH", Some(b)) => asked(ureq::patch(url), token).send_json(b),
        ("POST", Some(b)) => asked(ureq::post(url), token).send_json(b),
        _ => asked(ureq::get(url), token).call(),
    }?;
    let status = answer.status().as_u16();
    if status == 401 {
        bail!(TOKEN_REFUSED);
    }
    let said = answer.body_mut().read_json::<Value>();
    if status >= 400 {
        bail!("{}", refusal(status, &said.unwrap_or_default()));
    }
    Ok(said?)
}

/// GitHub's own words for what it refused.
pub fn refusal(status: u16, said: &Value) -> String {
    let texts = [&said["message"], &said["errors"][0]["message"]].into_iter().filter_map(Value::as_str).filter(|t| !t.is_empty());
    let texts: Vec<&str> = texts.collect();
    if texts.is_empty() { format!("GitHub error {status}") } else { format!("GitHub said: {}", texts.join(". ")) }
}

/// Every entry of a GitHub list, read page by page.
pub fn api_list(token: &str, url: &str) -> Result<Vec<Value>> {
    const PAGE: usize = 100;
    const MOST_PAGES: usize = 200;
    let join = if url.contains('?') { '&' } else { '?' };
    let mut out = vec![];
    for page in 1..=MOST_PAGES {
        let v = api(token, "GET", &format!("{url}{join}per_page={PAGE}&page={page}"), None)?;
        let Value::Array(entries) = v else { break };
        let last = entries.len() < PAGE;
        out.extend(entries);
        if last {
            break;
        }
    }
    Ok(out)
}

pub fn login(token: &str) -> anyhow::Result<String> {
    api(token, "GET", "https://api.github.com/user", None).map(|v| v["login"].as_str().unwrap_or("").to_string())
}

#[derive(Clone, Debug, Default)]
pub struct Repo {
    pub full: String,
    pub desc: String,
    pub private: bool,
    pub url: String,
    pub html: String,
    pub updated: String,
    pub language: String,
    pub archived: bool,
    pub fork: bool,
}

pub fn repo_from(r: &Value) -> Repo {
    Repo {
        full: r["full_name"].as_str().unwrap_or("").into(),
        desc: r["description"].as_str().unwrap_or("").into(),
        private: r["private"].as_bool().unwrap_or(false),
        url: r["clone_url"].as_str().unwrap_or("").into(),
        html: r["html_url"].as_str().unwrap_or("").into(),
        updated: r["updated_at"].as_str().unwrap_or("").chars().take(10).collect(),
        language: r["language"].as_str().unwrap_or("").into(),
        archived: r["archived"].as_bool().unwrap_or(false),
        fork: r["fork"].as_bool().unwrap_or(false),
    }
}

pub fn repos(token: &str) -> anyhow::Result<Vec<Repo>> {
    let url = "https://api.github.com/user/repos?sort=updated&affiliation=owner,collaborator,organization_member";
    Ok(api_list(token, url)?.iter().map(repo_from).collect())
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub pr: bool,
    pub user: String,
    pub url: String,
}
/// "owner/repository" of a GitHub address in any form: https, ssh or git@.
pub fn github_slug(remote: &str) -> Option<String> {
    let rest = remote.trim();
    let rest = rest.split_once("://").map_or(rest, |x| x.1);
    let rest = rest.split_once('@').map_or(rest, |x| x.1);
    let (host, path) = rest.split_once([':', '/'])?;
    let slug = path.trim_matches('/').trim_end_matches(".git");
    (host.eq_ignore_ascii_case("github.com") && slug.matches('/').count() == 1).then(|| slug.to_string())
}
pub fn issues(token: &str, slug: &str) -> anyhow::Result<Vec<Issue>> {
    Ok(api_list(token, &format!("https://api.github.com/repos/{slug}/issues?state=open"))?
        .iter()
        .map(|i| Issue {
            number: i["number"].as_u64().unwrap_or(0),
            title: i["title"].as_str().unwrap_or("").into(),
            pr: i.get("pull_request").is_some(),
            user: i["user"]["login"].as_str().unwrap_or("").into(),
            url: i["html_url"].as_str().unwrap_or("").into(),
        })
        .collect())
}

fn slug_ok(s: &str) -> anyhow::Result<()> {
    if s.matches('/').count() == 1 && !s.contains(char::is_whitespace) {
        Ok(())
    } else {
        Err(anyhow::anyhow!("This project has no GitHub remote yet"))
    }
}

pub fn issue_request(slug: &str, title: &str, body: &str, labels: &[String]) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    if title.trim().is_empty() {
        return Err(anyhow::anyhow!("Give the issue a title"));
    }
    Ok((format!("https://api.github.com/repos/{slug}/issues"), json!({"title": title.trim(), "body": body, "labels": labels})))
}
pub fn comment_request(slug: &str, number: u64, body: &str) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    if body.trim().is_empty() {
        return Err(anyhow::anyhow!("Write a comment first"));
    }
    Ok((format!("https://api.github.com/repos/{slug}/issues/{number}/comments"), json!({"body": body})))
}
pub fn pr_request(slug: &str, title: &str, body: &str, head: &str, base: &str) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    if title.trim().is_empty() || head.is_empty() || base.is_empty() {
        return Err(anyhow::anyhow!("A pull request needs a title, a branch and a target branch"));
    }
    if head == base {
        return Err(anyhow::anyhow!("Pick a different branch than the target"));
    }
    Ok((format!("https://api.github.com/repos/{slug}/pulls"), json!({"title": title.trim(), "body": body, "head": head, "base": base})))
}
pub fn review_request(slug: &str, number: u64, verdict: &str, body: &str) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    let ev = match verdict {
        "approve" => "APPROVE",
        "changes" => "REQUEST_CHANGES",
        _ => "COMMENT",
    };
    if ev != "APPROVE" && body.trim().is_empty() {
        return Err(anyhow::anyhow!("Say what you think in the review text"));
    }
    Ok((format!("https://api.github.com/repos/{slug}/pulls/{number}/reviews"), json!({"event": ev, "body": body})))
}
pub fn close_request(slug: &str, number: u64) -> anyhow::Result<(String, Value)> {
    slug_ok(slug)?;
    Ok((format!("https://api.github.com/repos/{slug}/issues/{number}"), json!({"state": "closed"})))
}

fn send(token: &str, method: &str, r: (String, Value)) -> anyhow::Result<String> {
    let v = api(token, method, &r.0, Some(r.1))?;
    Ok(v["html_url"].as_str().unwrap_or("").to_string())
}
pub fn create_issue(token: &str, slug: &str, title: &str, body: &str, labels: &[String]) -> anyhow::Result<String> {
    send(token, "POST", issue_request(slug, title, body, labels)?)
}
pub fn comment(token: &str, slug: &str, number: u64, body: &str) -> anyhow::Result<String> {
    send(token, "POST", comment_request(slug, number, body)?)
}
pub fn create_pr(token: &str, slug: &str, title: &str, body: &str, head: &str, base: &str) -> anyhow::Result<String> {
    send(token, "POST", pr_request(slug, title, body, head, base)?)
}
pub fn review(token: &str, slug: &str, number: u64, verdict: &str, body: &str) -> anyhow::Result<String> {
    send(token, "POST", review_request(slug, number, verdict, body)?)
}
pub fn close_issue(token: &str, slug: &str, number: u64) -> anyhow::Result<String> {
    send(token, "PATCH", close_request(slug, number)?)
}

pub fn person_from(v: &Value) -> crate::team::Member {
    let login = v["login"].as_str().unwrap_or("").to_string();
    let id = v["id"].as_u64().unwrap_or(0);
    let name = v["name"].as_str().filter(|n| !n.trim().is_empty()).unwrap_or(&login).to_string();
    let email = v["email"]
        .as_str()
        .filter(|m| !m.trim().is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("{id}+{login}@users.noreply.github.com"));
    crate::team::Member { name, email, github: format!("@{login}"), ..Default::default() }
}
pub fn my_profile(token: &str) -> anyhow::Result<crate::team::Member> {
    let v = api(token, "GET", "https://api.github.com/user", None)?;
    if v["login"].as_str().is_none() {
        return Err(anyhow::anyhow!("GitHub did not say who you are"));
    }
    Ok(person_from(&v))
}
/// The people of a repository on GitHub.
pub struct People {
    pub list: Vec<crate::team::Member>,
    /// GitHub tells who can open it only to those who may push. Without that, these are the people who committed to it.
    pub only_committed: bool,
}
pub fn project_people(token: &str, slug: &str) -> anyhow::Result<People> {
    slug_ok(slug)?;
    let list = |what: &str| api_list(token, &format!("https://api.github.com/repos/{slug}/{what}"));
    let (found, only_committed) = match list("collaborators") {
        Ok(found) => (found, false),
        Err(_) => (list("contributors")?, true),
    };
    Ok(People { list: found.iter().filter(|v| v["type"].as_str() != Some("Bot")).map(person_from).collect(), only_committed })
}
pub fn add_collaborator(token: &str, slug: &str, user: &str) -> anyhow::Result<String> {
    slug_ok(slug)?;
    let user = user.trim().trim_start_matches('@');
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(anyhow::anyhow!("Type a GitHub username, such as octocat"));
    }
    if token.is_empty() {
        return Err(anyhow::anyhow!("{}. Sign in to GitHub", TOKEN_REFUSED));
    }
    let url = format!("https://api.github.com/repos/{slug}/collaborators/{user}");
    let answer = ureq::put(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("User-Agent", "kiln")
        .header("Accept", "application/vnd.github+json")
        .send_json(json!({}));
    match answer {
        Ok(r) if r.status().as_u16() == 204 => Ok(format!("{user} already has access")),
        Ok(_) => Ok(format!("Invitation sent to {user}. They accept it from the e-mail GitHub sends")),
        Err(ureq::Error::StatusCode(404)) => Err(anyhow::anyhow!("GitHub has no user called {user}, or you may not invite people here")),
        Err(ureq::Error::StatusCode(403)) => Err(anyhow::anyhow!("Only someone who manages this repository can add people")),
        Err(e) => Err(anyhow::anyhow!("{e}")),
    }
}

pub struct Device {
    pub device_code: String,
    pub user_code: String,
    pub url: String,
    pub interval: u64,
    pub expires: u64,
}
pub fn parse_device(v: &Value) -> anyhow::Result<Device> {
    Ok(Device {
        device_code: v["device_code"]
            .as_str()
            .ok_or_else(|| v["error_description"].as_str().unwrap_or("GitHub did not start the login").to_string())
            .map_err(anyhow::Error::msg)?
            .to_string(),
        user_code: v["user_code"].as_str().unwrap_or("").to_string(),
        url: v["verification_uri"].as_str().unwrap_or("https://github.com/login/device").to_string(),
        interval: v["interval"].as_u64().unwrap_or(5),
        expires: v["expires_in"].as_u64().unwrap_or(900),
    })
}
pub enum Poll {
    Wait(u64),
    Token(String),
    Failed(String),
}
pub fn parse_poll(v: &Value, interval: u64) -> Poll {
    if let Some(t) = v["access_token"].as_str() {
        return Poll::Token(t.to_string());
    }
    match v["error"].as_str() {
        Some("authorization_pending") => Poll::Wait(interval),
        Some("slow_down") => Poll::Wait(interval + 5),
        Some("expired_token") => Poll::Failed("The code expired: start again".into()),
        Some("access_denied") => Poll::Failed("You cancelled the login".into()),
        Some(o) => Poll::Failed(format!("GitHub said: {o}")),
        None => Poll::Failed("Unexpected answer from GitHub".into()),
    }
}
fn form(url: &str, fields: &[(&str, &str)]) -> anyhow::Result<Value> {
    let mut r = ureq::post(url).header("Accept", "application/json").header("User-Agent", "kiln").send_form(fields.iter().copied())?;
    r.body_mut().read_json::<Value>().map_err(anyhow::Error::from)
}
pub fn device_start(client_id: &str) -> anyhow::Result<Device> {
    if client_id.trim().is_empty() {
        return Err(anyhow::anyhow!(
            "Add your GitHub OAuth app's client id first (Settings > Developer settings > OAuth Apps, tick Device Flow)"
        ));
    }
    parse_device(&form("https://github.com/login/device/code", &[("client_id", client_id.trim()), ("scope", "repo read:user")])?)
}
pub fn device_poll(client_id: &str, d: &Device) -> anyhow::Result<Poll> {
    Ok(parse_poll(
        &form(
            "https://github.com/login/oauth/access_token",
            &[
                ("client_id", client_id.trim()),
                ("device_code", &d.device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ],
        )?,
        d.interval,
    ))
}

#[cfg(test)]
#[path = "../../tests/unit/platform/github/tests.rs"]
mod tests;
