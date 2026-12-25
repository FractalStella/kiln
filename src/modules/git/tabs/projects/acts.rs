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
    SteamPrep(usize),
    SteamUp(usize),
    Copy(String),
    Url(String),
}

impl Projects {
    /// Says how a git command ended and reads the project again, also after one that failed half way.
    pub(super) fn said(&mut self, done: anyhow::Result<String>) {
        match done {
            Ok(message) => notify(Level::Success, message),
            Err(e) => notify(Level::Error, format!("{e:#}")),
        }
        self.refresh_selected();
    }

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
                    if let Err(e) = remote::open_shell(&path) {
                        notify(Level::Error, format!("Could not open a terminal: {e}"));
                    }
                }
                Act::Invite => self.invite = Some(String::new()),
                Act::Key => self.key_edit = Some(self.cfg.itch_key.clone()),
                Act::Reread => {
                    if let Some(entry) = self.list.iter_mut().find(|x| x.path == path) {
                        core::fill_git(entry);
                    }
                    self.release_read = None;
                    self.read_repo();
                }
                Act::Init => match crate::platform::git::track(&path) {
                    Ok(_) => self.refresh_selected(),
                    Err(e) => notify(Level::Error, format!("{e:#}")),
                },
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
                Act::Checkout(b) => {
                    let pa = path.clone();
                    self.spawn("Switching…", again, move |_| net::checkout(&pa, &b).map(|_| format!("On {b}")));
                }
                Act::Merge(b) => {
                    let pa = path.clone();
                    self.spawn("Merging…", again, move |_| branches_ui::merge(&pa, &b));
                }
                Act::Rebase(b) => {
                    let pa = path.clone();
                    self.spawn("Rebasing…", again, move |_| vcs::rebase(&pa, &b));
                }
                Act::GetBack(id) => {
                    let pa = path.clone();
                    self.spawn("Getting the changes back…", again, move |_| {
                        vcs::stash_pop(&pa, &id).map(|_| "The changes are back in your files".into())
                    });
                }
                Act::CopyCommit(hash) => {
                    let pa = path.clone();
                    self.spawn("Copying the commit…", again, move |_| vcs::cherry_pick(&pa, &hash).map(|new| format!("Copied as {new}")));
                }
                Act::Url(u) => open_url(&u),
                Act::Copy(t) => {
                    ctx.copy_text(t);
                    notify(Level::Success, "Copied");
                }
                Act::Build(i) => {
                    let pr = self.presets[i].clone();
                    let pa = path.clone();
                    if let Err(e) = crate::csharp::check_export(&path, &pr.platform, false) {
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
                    let (t, k, v) = (c.itch, self.cfg.itch_key.clone(), net::version(&path));
                    self.spawn("Pushing to itch.io…", After::None, move |log| {
                        release::itch_push(&dir, &t, &release::channel(&pr), &k, &v, log).map(|_| "Pushed to itch.io".into())
                    });
                }
                Act::Zip(i) => {
                    let pr = self.presets[i].clone();
                    let Some(dir) = release::last_build(&self.pcfg(&path), &pr) else { continue };
                    let out = dir.parent().unwrap_or(Path::new(".")).join(format!(
                        "{}-{}-{}.zip",
                        p.name(),
                        net::version(&path),
                        release::channel(&pr)
                    ));
                    self.spawn("Packaging…", After::None, move |log| {
                        release::package_zip(&dir, &out, log).map(|o| format!("Wrote {}", o.display()))
                    });
                }
                Act::SteamPrep(i) | Act::SteamUp(i) => {
                    let c = self.pcfg(&path);
                    let pr = &self.presets[i];
                    let Some(dir) = release::last_build(&c, pr) else { continue };
                    match release::steam_files(&dir, &c.steam_app, release::steam_depot(&c, pr), &net::version(&path)) {
                        Err(e) => notify(Level::Error, format!("{e:#}")),
                        Ok(vdf) => {
                            if matches!(a, Act::SteamUp(_)) {
                                let u = self.steam_user.clone();
                                self.spawn("Uploading to Steam…", After::None, move |log| {
                                    release::steam_push(&vdf, &u, log).map(|_| "Uploaded to Steam".into())
                                });
                            } else {
                                notify(Level::Success, format!("Wrote {}", vdf.display()));
                                self.log = vec![
                                    format!("Wrote {}", vdf.display()),
                                    "Run: steamcmd +login <account> +run_app_build <that file> +quit".into(),
                                ];
                                self.want = Some(docks::OUTPUT);
                            }
                        }
                    }
                }
            }
        }
    }
}
