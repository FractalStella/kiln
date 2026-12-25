//! What the panels ask for, done after all of them are drawn: each needs the whole module.
use super::*;

pub(super) enum Act {
    /// Every project (true), or only the one you are working in.
    Scope(bool),
    /// Bring a panel to the front.
    Show(&'static str),
    Open,
    Terminal,
    Invite,
    Reread,
    Key,
    Pull,
    Fetch,
    Push,
    /// Asks who may see the project, after signing in.
    AskPublish,
    Publish(bool),
    /// Shows the project in the file manager.
    Folder,
    /// Takes the project off the list, or puts it back (false).
    Hide(bool),
    Init,
    Checkout(String),
    Merge(String),
    Rebase(String),
    /// Puts back the stored changes with this id.
    GetBack(String),
    /// Copies a commit of another branch to this one.
    CopyCommit(String),
    Build(usize),
    Itch(usize),
    Zip(usize),
    SteamPrep,
    SteamUp,
    Copy(String),
    Url(String),
}

impl Projects {
    pub(super) fn do_acts(&mut self, ctx: &egui::Context) {
        let acts = std::mem::take(&mut self.acts);
        for a in &acts {
            match a {
                Act::Scope(all) => self.everything = *all,
                Act::Show(panel) => self.want = Some(*panel),
                _ => {}
            }
        }
        let Some(p) = self.current().cloned() else { return };
        let tok = self.cfg.token.clone();
        let path = p.path.clone();
        for a in acts {
            let again = After::Refresh(path.clone());
            match a {
                Act::Open => self.open_in_editor(&p),
                Act::Scope(_) | Act::Show(_) => {}
                Act::Folder => open_url(&path.to_string_lossy()),
                Act::Hide(hide) => self.hide(&path, hide),
                Act::Terminal => {
                    if let Err(e) = open_target::open_shell(&path) {
                        notify(Level::Error, format!("Could not open a terminal: {e}"));
                    }
                }
                Act::Invite => self.invite = Some(String::new()),
                Act::Key => self.key_edit = Some(self.cfg.itch_key.clone()),
                Act::Reread => {
                    self.release_read = None;
                    self.read_repo();
                }
                Act::Init => self.commit.run("Starting to track", |p| {
                    crate::platform::git::track(p)?;
                    Ok("Tracked with git now. Commit your files to keep a first version".into())
                }),
                Act::Pull => {
                    let pa = path.clone();
                    self.spawn("Pulling…", again, move |_| net::pull(&pa));
                }
                Act::Fetch => {
                    let pa = path.clone();
                    self.spawn("Checking for new work…", again, move |_| net::fetch(&pa).map(|_| "Checked".into()));
                }
                Act::Push => {
                    let pa = path.clone();
                    self.spawn("Pushing…", again, move |_| net::push(&pa));
                }
                Act::AskPublish => {
                    if tok.is_empty() {
                        crate::github_login::ask_then("Sign in to publish this project", "git_publish");
                    } else {
                        self.publish = true;
                    }
                }
                Act::Publish(private) => {
                    if tok.is_empty() {
                        crate::github_login::ask("Sign in to publish this project");
                    } else {
                        let (pa, tk) = (path.clone(), tok.clone());
                        self.spawn("Creating the GitHub repository…", again, move |_| {
                            net::create_repo(&tk, &pa, private).map(|u| format!("Published to {u}"))
                        });
                    }
                }
                Act::Checkout(b) => self.commit.run("Switching", move |p| net::checkout(p, &b).map(|_| format!("On {b}"))),
                Act::Merge(b) => self.commit.run("Merging", move |p| branches_ui::merge(p, &b)),
                Act::Rebase(b) => self.commit.run("Rebasing", move |p| vcs::rebase(p, &b)),
                Act::GetBack(id) => self
                    .commit
                    .run("Getting the changes back", move |p| vcs::stash_pop(p, &id).map(|_| "The changes are back in your files".into())),
                Act::CopyCommit(hash) => {
                    self.commit.run("Copying the commit", move |p| vcs::cherry_pick(p, &hash).map(|new| format!("Copied as {new}")))
                }
                Act::Url(u) => open_url(&u),
                Act::Copy(t) => {
                    ctx.copy_text(t);
                    notify(Level::Success, "Copied");
                }
                Act::Build(i) => {
                    let pr = self.presets[i].clone();
                    let pa = path.clone();
                    // Before the last build is forgotten. Ember checks thousands of lines in a few milliseconds.
                    if let Err(e) = release::check_export(&path, &pr.platform, false) {
                        notify(Level::Error, format!("{e:#}"));
                        continue;
                    }
                    // It is made in the folder of the one before, which is emptied first.
                    self.remember_build(&path, &pr, None);
                    self.spawn(&format!("Building {}…", pr.name), After::Built(path.clone(), pr.clone()), move |log| {
                        release::godot_build(&pa, &pr, log).map(|d| d.to_string_lossy().into_owned())
                    });
                }
                Act::Itch(i) => {
                    let pr = self.presets[i].clone();
                    let c = self.pcfg(&path);
                    let Some(dir) = release::last_build(&c, &pr) else { continue };
                    let (t, k, pa) = (c.itch, self.cfg.itch_key.clone(), path.clone());
                    self.spawn("Pushing to itch.io…", After::None, move |log| {
                        release::itch_push(&dir, &t, &release::channel(&pr), &k, &net::version(&pa), log)
                            .map(|_| "Pushed to itch.io".into())
                    });
                }
                Act::Zip(i) => {
                    let pr = self.presets[i].clone();
                    let Some(dir) = release::last_build(&self.pcfg(&path), &pr) else { continue };
                    let (name, pa) = (p.name(), path.clone());
                    self.spawn("Packaging…", After::None, move |log| {
                        let zip = format!("{name}-{}-{}.zip", net::version(&pa), release::channel(&pr));
                        let out = dir.parent().unwrap_or(Path::new(".")).join(zip);
                        release::package_zip(&dir, &out, log).map(|o| format!("Wrote {}", o.display()))
                    });
                }
                Act::SteamPrep | Act::SteamUp => {
                    let c = self.pcfg(&path);
                    let builds = match release::steam_builds(&c, &self.presets) {
                        Ok(builds) => builds,
                        Err(e) => {
                            notify(Level::Error, format!("{e:#}"));
                            continue;
                        }
                    };
                    let (user, pa) = (self.steam_user.clone(), path.clone());
                    let files = move || release::steam_files(&c.steam_app, &builds, &net::version(&pa));
                    if matches!(a, Act::SteamUp) {
                        self.spawn("Uploading to Steam…", After::None, move |log| {
                            release::steam_push(&files()?, &user, log).map(|_| "Uploaded to Steam".into())
                        });
                    } else {
                        self.spawn("Writing the build files…", After::None, move |log| {
                            log(format!("Wrote {}", files()?.display()));
                            log("Run: steamcmd +login <account> +run_app_build <that file> +quit".into());
                            Ok::<_, anyhow::Error>("Wrote the build files for Steam".into())
                        });
                    }
                }
            }
        }
    }
}
