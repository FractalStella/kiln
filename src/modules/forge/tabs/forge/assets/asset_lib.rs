use super::*;
use crate::ui::dialog::{Answer, Dialog};
use eframe::egui::{RichText, vec2};
use std::io::{Cursor, Read};
use std::sync::mpsc;

const BASE: &str = "https://godotengine.org/asset-library/api";
const SORTS: [(&str, &str); 3] = [("updated", "Recently updated"), ("rating", "Best rated"), ("name", "Name")];

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub author: String,
    pub category: String,
    pub license: String,
    pub version: String,
}

#[derive(Clone, Default, Debug)]
pub struct Detail {
    pub item: Item,
    pub description: String,
    pub download: String,
    pub page: String,
}

pub struct Plan {
    pub title: String,
    pub bytes: Vec<u8>,
    pub files: Vec<(usize, PathBuf, bool)>,
}

pub enum Reply {
    List(anyhow::Result<(Vec<Item>, i64)>),
    Detail(anyhow::Result<Detail>),
    Download(anyhow::Result<Plan>),
}

#[derive(Default)]
pub struct AssetLib {
    pub open: bool,
    pub query: String,
    pub sort: usize,
    pub page: i64,
    pub pages: i64,
    pub items: Vec<Item>,
    pub detail: Option<Detail>,
    pub plan: Option<Plan>,
    pub busy: bool,
    pub message: String,
    pub searched: bool,
    pub inbox: Option<mpsc::Receiver<Reply>>,
}

fn text_of(value: &Value, key: &str) -> String {
    value[key].as_str().map(String::from).unwrap_or_else(|| value[key].as_i64().map(|n| n.to_string()).unwrap_or_default())
}

fn item_of(value: &Value) -> Item {
    Item {
        id: text_of(value, "asset_id"),
        title: text_of(value, "title"),
        author: text_of(value, "author"),
        category: text_of(value, "category"),
        license: text_of(value, "cost"),
        version: text_of(value, "version_string"),
    }
}

fn get_json(url: &str, query: &[(&str, String)]) -> anyhow::Result<Value> {
    let mut request = ureq::get(url).header("User-Agent", "kiln");
    for (key, value) in query {
        request = request.query(*key, value);
    }
    let mut reply = request.call().map_err(|e| anyhow::anyhow!("Could not reach the library: {e}"))?;
    reply.body_mut().read_json::<Value>().map_err(|e| anyhow::anyhow!("The library sent something unreadable: {e}"))
}

fn search(query: String, sort: usize, page: i64) -> anyhow::Result<(Vec<Item>, i64)> {
    let order: &str = SORTS[sort.min(SORTS.len() - 1)].0;
    let value: Value = get_json(
        &format!("{BASE}/asset"),
        &[
            ("godot_version", crate::project::godot::minor().to_string()),
            ("filter", query),
            ("sort", order.to_string()),
            ("page", page.to_string()),
            ("max_results", "40".to_string()),
        ],
    )?;
    let items: Vec<Item> = value["result"].as_array().into_iter().flatten().map(item_of).collect();
    Ok((items, value["pages"].as_i64().unwrap_or(1)))
}

fn detail(id: String) -> anyhow::Result<Detail> {
    if !id.chars().all(|c| c.is_ascii_digit()) {
        return Err(anyhow::anyhow!("That item has no number"));
    }
    let value: Value = get_json(&format!("{BASE}/asset/{id}"), &[])?;
    Ok(Detail {
        item: item_of(&value),
        description: text_of(&value, "description"),
        download: text_of(&value, "download_url"),
        page: text_of(&value, "browse_url"),
    })
}

pub(super) fn safe_relative(name: &str) -> Option<PathBuf> {
    let path: &Path = Path::new(name);
    let plain: bool = path.components().all(|part| matches!(part, std::path::Component::Normal(_)));
    let hidden: bool = path.components().any(|part| matches!(part.as_os_str().to_str(), Some(".git") | Some(".godot")));
    (plain && !hidden && !name.contains('\\') && !name.is_empty()).then(|| path.to_path_buf())
}

pub(super) fn install_paths(names: &[String]) -> Vec<(usize, PathBuf)> {
    let wrapper: Option<String> = names
        .first()
        .and_then(|first| first.split_once('/'))
        .map(|parts| parts.0.to_string())
        .filter(|top| names.iter().all(|name| name.starts_with(&format!("{top}/"))));
    names
        .iter()
        .enumerate()
        .filter(|(_, name)| !name.ends_with('/'))
        .filter_map(|(index, name)| {
            let inner: &str = match &wrapper {
                Some(top) if top != "addons" => &name[top.len() + 1..],
                _ => name,
            };
            if inner == crate::project::godot::GODOT_FILE || inner == crate::project::godot::GAME_FILE {
                return None;
            }
            safe_relative(inner).map(|path| (index, path))
        })
        .collect()
}

fn download(url: String, title: String, project: PathBuf) -> anyhow::Result<Plan> {
    if !url.starts_with("https://") {
        return Err(anyhow::anyhow!("The download link is not secure, so it was not used"));
    }
    let mut reply = ureq::get(&url).header("User-Agent", "kiln").call().map_err(|e| anyhow::anyhow!("Download failed: {e}"))?;
    let bytes: Vec<u8> =
        reply.body_mut().with_config().limit(200 * 1024 * 1024).read_to_vec().map_err(|e| anyhow::anyhow!("Download failed: {e}"))?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes.as_slice()))
        .map_err(|_| "The download is not a zip file".to_string())
        .map_err(anyhow::Error::msg)?;
    let mut names: Vec<String> = vec![];
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        names.push(entry.name()?.to_string());
    }
    drop(archive);
    let files: Vec<(usize, PathBuf, bool)> = install_paths(&names)
        .into_iter()
        .map(|(index, path)| {
            let exists: bool = project.join(&path).exists();
            (index, path, !exists)
        })
        .collect();
    if files.is_empty() {
        return Err(anyhow::anyhow!("There is nothing to install in that download"));
    }
    Ok(Plan { title, bytes, files })
}

fn install(plan: &Plan, project: &Path) -> anyhow::Result<usize> {
    let mut archive = zip::ZipArchive::new(Cursor::new(plan.bytes.as_slice()))?;
    let root: PathBuf = project.canonicalize()?;
    let mut written: usize = 0;
    for (index, relative, wanted) in &plan.files {
        if !*wanted {
            continue;
        }
        let target: PathBuf = root.join(relative);
        let Some(folder) = target.parent() else { continue };
        std::fs::create_dir_all(folder)?;
        if !folder.canonicalize()?.starts_with(&root) || target.is_symlink() {
            return Err(anyhow::anyhow!("{} would leave the project, so nothing more was written", relative.display()));
        }
        let mut entry = archive.by_index(*index)?;
        let mut data: Vec<u8> = vec![];
        entry.read_to_end(&mut data)?;
        std::fs::write(&target, data)?;
        written += 1;
    }
    Ok(written)
}

impl Engine {
    fn asset_job(&mut self, ctx: &egui::Context, job: impl FnOnce() -> Reply + Send + 'static) {
        let (send, receive) = mpsc::channel();
        self.xf.x.assets.inbox = Some(receive);
        self.xf.x.assets.busy = true;
        self.xf.x.assets.message.clear();
        let ctx: egui::Context = ctx.clone();
        std::thread::spawn(move || {
            let _working = crate::modules::working("Asset library");
            let _ = send.send(job());
            ctx.request_repaint();
        });
    }

    pub(super) fn asset_library_window(&mut self, ctx: &egui::Context) {
        if !self.xf.x.assets.open {
            return;
        }
        let Some(project) = self.project() else { return };
        if let Some(reply) = self.xf.x.assets.inbox.as_ref().and_then(|inbox| inbox.try_recv().ok()) {
            self.xf.x.assets.inbox = None;
            self.xf.x.assets.busy = false;
            match reply {
                Reply::List(Ok((items, pages))) => {
                    self.xf.x.assets.items = items;
                    self.xf.x.assets.pages = pages;
                }
                Reply::Detail(Ok(found)) => self.xf.x.assets.detail = Some(found),
                Reply::Download(Ok(plan)) => self.xf.x.assets.plan = Some(plan),
                Reply::List(Err(e)) | Reply::Detail(Err(e)) | Reply::Download(Err(e)) => self.xf.x.assets.message = format!("{e:#}"),
            }
        }
        let mut wanted_search: bool = !self.xf.x.assets.searched;
        let mut wanted_detail: Option<String> = None;
        let mut wanted_download: Option<(String, String)> = None;
        let mut do_install: bool = false;
        let answer =
            Dialog::new("Asset library").id("forge_asset_library").width(780.0).height(580.0).cancel("Close").show(ctx, |ui, _| {
                ui.label(
                    RichText::new("Community add-ons. Check the licence and code before you trust one.")
                        .size(crate::theme::text::BODY)
                        .color(theme::TEXT_MUTED),
                );
                ui.horizontal_wrapped(|ui| {
                    let field =
                        ui.add(crate::theme::kit::TextEdit::search(&mut self.xf.x.assets.query, "Search add-ons").desired_width(240.0));
                    if (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || crate::theme::btn(ui, "Search").clicked() {
                        self.xf.x.assets.page = 0;
                        wanted_search = true;
                    }
                    crate::theme::kit::ComboBox::from_id_salt("asset_sort").selected_text(SORTS[self.xf.x.assets.sort.min(2)].1).show_ui(
                        ui,
                        |ui| {
                            for (index, (_, label)) in SORTS.iter().enumerate() {
                                if crate::theme::kit::selectable_value(ui, &mut self.xf.x.assets.sort, index, *label).clicked() {
                                    wanted_search = true;
                                }
                            }
                        },
                    );
                    if crate::theme::icon_btn_if(ui, self.xf.x.assets.page > 0, "left", "Previous page")
                        .on_disabled_hover_text("This is the first page")
                        .clicked()
                    {
                        self.xf.x.assets.page -= 1;
                        wanted_search = true;
                    }
                    ui.label(format!("Page {} of {}", self.xf.x.assets.page + 1, self.xf.x.assets.pages.max(1)));
                    if crate::theme::icon_btn_if(ui, self.xf.x.assets.page + 1 < self.xf.x.assets.pages, "right", "Next page")
                        .on_disabled_hover_text("This is the last page")
                        .clicked()
                    {
                        self.xf.x.assets.page += 1;
                        wanted_search = true;
                    }
                    if self.xf.x.assets.busy {
                        ui.spinner();
                    }
                });
                if !self.xf.x.assets.message.is_empty() {
                    ui.label(RichText::new(&self.xf.x.assets.message).color(theme::ACCENT));
                }
                ui.separator();
                if let Some(plan) = self.xf.x.assets.plan.as_mut() {
                    ui.label(RichText::new(format!("Install “{}” into this project", plan.title)).strong());
                    ui.label(
                        RichText::new("Ticked files are written. Files that already exist start unticked.")
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_MUTED),
                    );
                    egui::ScrollArea::vertical().max_height((ui.available_height() - 40.0).max(120.0)).auto_shrink([false, false]).show(
                        ui,
                        |ui| {
                            for (_, path, wanted) in plan.files.iter_mut() {
                                let exists: bool = project.join(&*path).exists();
                                crate::theme::kit::checkbox(
                                    ui,
                                    wanted,
                                    format!("{}{}", path.display(), if exists { "   (replaces yours)" } else { "" }),
                                );
                            }
                        },
                    );
                    let count: usize = plan.files.iter().filter(|f| f.2).count();
                    let mut cancel: bool = false;
                    ui.horizontal(|ui| {
                        if crate::theme::btn_if(ui, count > 0, &crate::util::text::pl(format!("Install {count} file(s)")))
                            .on_disabled_hover_text("Tick at least one file")
                            .clicked()
                        {
                            do_install = true;
                        }
                        cancel = crate::theme::btn(ui, "Cancel").clicked();
                    });
                    if cancel {
                        self.xf.x.assets.plan = None;
                    }
                    return;
                }
                ui.columns(2, |columns| {
                    egui::ScrollArea::vertical().id_salt("asset_list").auto_shrink([false, false]).show(&mut columns[0], |ui| {
                        for item in &self.xf.x.assets.items {
                            let chosen: bool = self.xf.x.assets.detail.as_ref().is_some_and(|d| d.item.id == item.id);
                            if crate::theme::kit::selectable_label(ui, chosen, RichText::new(&item.title).strong()).clicked() {
                                wanted_detail = Some(item.id.clone());
                            }
                            ui.label(
                                RichText::new(format!("{} · {} · {} · {}", item.author, item.category, item.license, item.version))
                                    .size(crate::theme::text::SMALL)
                                    .color(theme::TEXT_MUTED),
                            );
                            ui.add_space(4.0);
                        }
                    });
                    egui::ScrollArea::vertical().id_salt("asset_detail").auto_shrink([false, false]).show(&mut columns[1], |ui| {
                        let Some(found) = &self.xf.x.assets.detail else {
                            ui.label(RichText::new("Pick an item to read about it.").color(theme::TEXT_MUTED));
                            return;
                        };
                        ui.label(RichText::new(&found.item.title).strong().size(crate::theme::text::HEADING));
                        ui.label(
                            RichText::new(format!(
                                "by {} · licence {} · version {}",
                                found.item.author, found.item.license, found.item.version
                            ))
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_SECONDARY),
                        );
                        ui.horizontal(|ui| {
                            if crate::theme::btn_if(ui, !self.xf.x.assets.busy, "Download and review")
                                .on_disabled_hover_text("Wait until the current job is done")
                                .clicked()
                            {
                                wanted_download = Some((found.download.clone(), found.item.title.clone()));
                            }
                            if found.page.starts_with("https://") && crate::theme::btn(ui, "Open its source page").clicked() {
                                super::panels::open_path(Path::new(&found.page));
                            }
                        });
                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(RichText::new(&found.description).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY))
                                .wrap(),
                        );
                    });
                });
            });
        let open = answer.waiting();
        self.xf.x.assets.open = open;
        if wanted_search && !self.xf.x.assets.busy {
            self.xf.x.assets.searched = true;
            let (query, sort, page) = (self.xf.x.assets.query.trim().to_string(), self.xf.x.assets.sort, self.xf.x.assets.page);
            self.asset_job(ctx, move || Reply::List(search(query, sort, page)));
        } else if let Some(id) = wanted_detail {
            self.asset_job(ctx, move || Reply::Detail(detail(id)));
        } else if let Some((url, title)) = wanted_download {
            let project: PathBuf = project.clone();
            self.asset_job(ctx, move || Reply::Download(download(url, title, project)));
        }
        if do_install {
            if let Some(plan) = self.xf.x.assets.plan.take() {
                match install(&plan, &project) {
                    Ok(count) => {
                        notify(
                            Level::Success,
                            crate::util::text::pl(format!(
                                "Installed {count} file(s) from {}. Add-ons are switched on in Project settings, Plugins.",
                                plan.title
                            )),
                        );
                        self.scan_files();
                    }
                    Err(error) => notify(Level::Error, format!("{error:#}")),
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/assets/asset_lib/tests.rs"]
mod tests;
