//! The tabs of the open files of a module, under the top bar. Every file of every module has its tab here, so nothing is
//! open without being seen.
use crate::files::name_of;
use crate::leave::Act;
use crate::module::{Kind, Request};
use crate::open::OpenId;
use crate::window::KilnWindow;
use egui::{Rect, Ui, UiBuilder};
use kiln_commands::Fixed;
use kiln_controls::menu::{self, Item};
use kiln_controls::{Button, tabs, tip};
use kiln_look::Icon;
use kiln_look::sizes::ICON;

/// How many files the + menu offers again.
const RECENT: usize = 10;

impl KilnWindow {
    /// Draws the tabs of the files of `kind`.
    pub(crate) fn file_tabs(&mut self, ui: &mut Ui, rect: Rect, kind: &'static Kind) {
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("kiln_files"));
        let ctx = ui.ctx().clone();
        let shown = self.open.shown().map(|opened| opened.id);
        let files: Vec<OpenId> = self.open.of(kind.id).map(|opened| opened.id).collect();
        let mut asked: Vec<(Request, Option<OpenId>)> = Vec::new();
        let (mut show, mut close, mut moved) = (None, Vec::new(), None);
        tabs::strip(&mut ui, |ui| {
            tabs::scroll(ui, "kiln_files", |ui| {
                let mut places = Vec::new();
                for (at, &id) in files.iter().enumerate() {
                    let Some(opened) = self.open.get(id) else { continue };
                    let name = opened.name();
                    let own = if opened.away { "Move it back into Kiln's window" } else { "Move it into its own window" };
                    let tab = tabs::Document {
                        name: &name,
                        open: shown == Some(id),
                        unsaved: opened.is_unsaved(),
                        close: Some("Close"),
                        window: Some(own),
                    };
                    let picture = if opened.away { Icon::PopOut } else { kind.icon };
                    let out = ui.push_id(id, |ui| tabs::document(ui, &tab, tabs::icon(picture))).inner;
                    let path = opened.file.as_ref().map(|file| self.path_words(file));
                    let about = path.unwrap_or_else(|| "Not saved yet".into());
                    let resp = tip::titled(out.tab, &about, "");
                    if out.closed {
                        close = vec![id];
                    } else if out.window {
                        asked.push((Request::OwnWindow, Some(id)));
                    } else if resp.clicked() {
                        show = Some(id);
                    }
                    let file = opened.file.clone();
                    menu::right_click_under(&resp, |ui| {
                        for (name, icon, key, request) in [
                            ("Save", Icon::Save, Fixed::Save, Request::Save),
                            ("Save as…", Icon::Save, Fixed::SaveAs, Request::SaveAs),
                            (own, Icon::PopOut, Fixed::OwnWindow, Request::OwnWindow),
                        ] {
                            if Item::new(name).icon(icon).keys(key.keys()).show(ui).clicked() {
                                asked.push((request, Some(id)));
                            }
                        }
                        let is_saved = file.is_some();
                        if Item::new("Rename…").icon(Icon::Rename).on_if(is_saved).why_off("Save it first").show(ui).clicked() {
                            asked.push((Request::Rename, Some(id)));
                        }
                        if Item::new("Copy its path").icon(Icon::Copy).on_if(is_saved).why_off("Save it first").show(ui).clicked()
                            && let Some(file) = &file
                        {
                            ui.ctx().copy_text(file.display().to_string());
                        }
                        ui.separator();
                        if Item::new("Close").icon(Icon::Close).keys(Fixed::Close.keys()).show(ui).clicked() {
                            close = vec![id];
                        }
                        let only = "No other file is open here";
                        if Item::new("Close the others").on_if(files.len() > 1).why_off(only).show(ui).clicked() {
                            close = files.iter().copied().filter(|other| *other != id).collect();
                        }
                        let last = at + 1 == files.len();
                        if Item::new("Close those to the right").on_if(!last).why_off("It is the last one").show(ui).clicked() {
                            close = files[at + 1..].to_vec();
                        }
                    });
                    places.push((id, resp));
                }
                moved = tabs::dragged(ui, &places);
                self.add_button(ui, kind, &mut asked);
            });
        });
        if let Some((id, before)) = moved {
            self.open.move_before(id, before);
        }
        if let Some(id) = show {
            self.show_tab(Some(id), &ctx);
        }
        if !close.is_empty() {
            self.leave(Act::Close(close), &ctx);
        }
        for (request, about) in asked {
            self.run(request, &ctx, about);
        }
    }

    /// The + after the tabs: a new file, one that is on the disk, or one that was open before.
    fn add_button(&self, ui: &mut Ui, kind: &'static Kind, asked: &mut Vec<(Request, Option<OpenId>)>) {
        Button::icon(Icon::Plus, "New or open").tip("Begins a new file, or opens one").menu(ui, |ui| {
            if Item::new("New file").icon(Icon::Plus).keys(Fixed::New.keys()).show(ui).clicked() {
                asked.push((Request::New(kind.id), None));
            }
            if Item::new("Open…").icon(Icon::Folder).keys(Fixed::Open.keys()).show(ui).clicked() {
                asked.push((Request::ChooseFile, None));
            }
            let recent = self.remembered.recent.iter().filter(|file| kind.opens(file) && self.open.with_file(file).is_none());
            let recent: Vec<_> = recent.take(RECENT).collect();
            if !recent.is_empty() {
                ui.separator();
            }
            for file in recent {
                if Item::new(name_of(file)).icon(kind.icon).tip(self.path_words(file)).show(ui).clicked() {
                    asked.push((Request::Open(file.clone()), None));
                }
            }
        });
        // Air after the last one, to drop a tab behind it.
        ui.add_space(ICON);
    }
}
