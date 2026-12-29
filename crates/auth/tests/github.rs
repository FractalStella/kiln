use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use kiln_auth::github::*;
use kiln_auth::keys;

/// A pretend GitHub on this computer. It gives these answers in order (status, text), and hands over each question.
fn github(name: &str, answers: &[(u16, &str)]) -> (GitHub, Receiver<String>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.local_addr().unwrap());
    let answers: Vec<(u16, String)> = answers.iter().map(|(status, text)| (*status, text.to_string())).collect();
    let (sender, questions) = channel();
    std::thread::spawn(move || {
        for (status, text) in answers {
            let mut client = BufReader::new(server.accept().unwrap().0);
            let mut question = String::new();
            while !question.ends_with("\r\n\r\n") {
                client.read_line(&mut question).unwrap();
            }
            let lower = question.to_lowercase();
            let length = lower.lines().find_map(|line| line.strip_prefix("content-length: ")).map_or(0, |n| n.parse().unwrap());
            let mut body = vec![0; length];
            client.read_exact(&mut body).unwrap();
            question += &String::from_utf8(body).unwrap();
            let size = text.len();
            write!(client.get_mut(), "HTTP/1.1 {status} x\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n{text}").unwrap();
            let _ = sender.send(question);
        }
    });
    let key = format!("test {name} {}", std::process::id());
    (GitHub { client: "kiln-client".into(), site: address.clone(), api: address, key }, questions)
}

const CODE: &str = r#"{"device_code": "dc", "user_code": "ABCD-1234", "verification_uri": "https://a.b/device", "interval": 7}"#;

#[test]
fn signing_in_with_the_browser_waits_for_the_code() {
    let (github, questions) = github(
        "browser",
        &[
            (200, CODE),
            (200, r#"{"error": "authorization_pending"}"#),
            (200, r#"{"error": "slow_down"}"#),
            (200, r#"{"access_token": "gho_x"}"#),
        ],
    );
    let mut code = github.start().unwrap();
    assert_eq!((code.text.as_str(), code.page.as_str(), code.every), ("ABCD-1234", "https://a.b/device", Duration::from_secs(7)));
    let asked = questions.recv().unwrap();
    assert!(asked.starts_with("POST /login/device/code ") && asked.contains("client_id=kiln-client"), "{asked}");
    assert!(asked.contains("scope=repo"), "{asked}");

    assert_eq!(github.wait(&mut code), Ok(None));
    assert_eq!(code.every, Duration::from_secs(7));
    let asked = questions.recv().unwrap();
    assert!(asked.starts_with("POST /login/oauth/access_token ") && asked.contains("device_code=dc"), "{asked}");
    assert_eq!(github.wait(&mut code), Ok(None));
    assert_eq!(code.every, Duration::from_secs(12), "GitHub asked to slow down");
    assert_eq!(github.wait(&mut code), Ok(Some("gho_x".into())));
}

#[test]
fn a_sign_in_that_fails_says_why() {
    for (said, words) in [
        (r#"{"error": "expired_token"}"#, "too old"),
        (r#"{"error": "access_denied"}"#, "cancelled"),
        (r#"{"error": "odd", "error_description": "Something odd"}"#, "GitHub said: Something odd"),
        ("{}", "does not understand"),
        ("<html>", "does not understand"),
    ] {
        let (github, _questions) = github("fails", &[(200, CODE), (200, said)]);
        let error = github.wait(&mut github.start().unwrap()).unwrap_err().to_string();
        assert!(error.contains(words), "{said}: {error}");
    }
    let (github, _questions) = github("no code", &[(404, r#"{"error": "Not Found"}"#)]);
    assert_eq!(github.start().unwrap_err().to_string(), "GitHub said: Not Found");
}

#[test]
fn signing_in_saves_the_key_and_the_name() {
    let (github, questions) = github("saves", &[(200, r#"{"login": "octocat"}"#)]);
    assert_eq!((github.key(), github.who()), (None, None));
    let (name, _) = github.sign_in(" ghp_key \n").unwrap();
    assert_eq!(name, "octocat");
    let asked = questions.recv().unwrap();
    assert!(asked.starts_with("GET /user ") && asked.to_lowercase().contains("authorization: bearer ghp_key\r\n"), "{asked}");
    assert_eq!((github.key().as_deref(), github.who().as_deref()), (Some("ghp_key"), Some("octocat")));
    assert!(github.sign_out());
    assert_eq!((github.key(), github.who()), (None, None));
}

#[test]
fn a_key_that_github_refuses_is_not_saved() {
    let (github, _questions) = github("refused", &[(401, r#"{"message": "Bad credentials"}"#), (403, r#"{"message": "Wait"}"#), (502, "")]);
    assert_eq!(github.sign_in("ghp_old"), Err(Error::Refused));
    assert_eq!(github.sign_in("ghp_old"), Err(Error::Failed("GitHub said: Wait".into())));
    assert_eq!(github.sign_in("ghp_old"), Err(Error::Failed("GitHub error 502".into())));
    assert_eq!(github.key(), None);
}

#[test]
fn a_key_saved_without_a_name_gets_it_from_github_once() {
    let (github, _questions) = github("old", &[(500, ""), (200, r#"{"login": "octocat"}"#)]);
    keys::save(&github.key, "ghp_key");
    assert_eq!(github.who().as_deref(), Some(""), "GitHub does not answer");
    assert_eq!(github.who().as_deref(), Some("octocat"));
    assert_eq!(github.who().as_deref(), Some("octocat"), "nobody answers a third question");
    github.sign_out();
}

#[test]
fn a_saved_key_that_github_refuses_is_nobody() {
    let (github, _questions) = github("nobody", &[(401, "")]);
    keys::save(&github.key, "ghp_old");
    assert_eq!(github.who(), None);
    github.sign_out();
}

#[test]
fn without_internet_signing_in_is_an_error() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let address = format!("http://{free}");
    let github = GitHub { client: "kiln-client".into(), site: address.clone(), api: address, key: "test no internet".into() };
    assert!(github.start().unwrap_err().to_string().contains("GitHub does not answer"));
    assert!(matches!(github.sign_in("ghp_key"), Err(Error::Failed(_))));
}

#[test]
fn a_new_repository_gives_its_address() {
    let taken = r#"{"message": "Repository creation failed.", "errors": [{"message": "name already exists on this account"}]}"#;
    let (github, questions) = github("repository", &[(201, r#"{"clone_url": "https://a.b/ana/game.git"}"#), (422, taken)]);
    assert_eq!(github.new_repository("Game", true), Err(Error::Refused), "nobody is signed in");
    keys::save(&github.key, "ghp_key");
    assert_eq!(github.new_repository("Game", true).as_deref(), Ok("https://a.b/ana/game.git"));
    let asked = questions.recv().unwrap().replace(": ", ":");
    assert!(asked.starts_with("POST /user/repos ") && asked.contains(r#""name":"Game""#) && asked.contains(r#""private":true"#), "{asked}");
    let why = github.new_repository("Game", true).unwrap_err().to_string();
    assert_eq!(why, "GitHub said: Repository creation failed. (name already exists on this account)");
    github.sign_out();
}
