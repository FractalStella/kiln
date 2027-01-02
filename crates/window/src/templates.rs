//! The user's own templates: a file each in `library/templates/`, in a folder for each module. They are there in every project.
use crate::messages::Level;
use crate::module::Kind;
use crate::views::Where;
use crate::window::KilnWindow;
use egui::Context;
use kiln_controls::dialog::{Answer, confirm};
use kiln_look::Icon;
use kiln_nodes::kind::Kinds;
use kiln_nodes::templates::{self, Template, is_same_name};
use kiln_work::board::Templating;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

/// Their folder in `library/`.
const FOLDER: &str = "templates";

/// Those of the modules with a document in the open project.
#[derive(Default)]
pub(crate) struct Templates {
    pub all: Arc<Vec<(PathBuf, Template)>>,
    /// The modules whose folder was read.
    read: BTreeSet<&'static str>,
    /// What the user is asked about first, and in which window.
    asks: Option<(Templating, Where)>,
}

impl KilnWindow {
    fn templates_folder(&self, kind: &Kind) -> PathBuf {
        self.folders.library.join(FOLDER).join(kind.id)
    }

    /// Reads those of each module that is new on the big canvas.
    pub(crate) fn read_templates(&mut self) {
        let Some(open) = &self.open else { return };
        let boards = open.documents.iter().filter_map(|(id, document)| Some((document.kind, open.boards.get(id)?.kinds.clone())));
        let new: Vec<(&'static Kind, Arc<Kinds>)> = boards.filter(|(kind, _)| !self.templates.read.contains(kind.id)).collect();
        for (kind, kinds) in new {
            if self.templates.read.insert(kind.id) {
                let found = templates::list(&self.templates_folder(kind), &kinds);
                Arc::make_mut(&mut self.templates.all).extend(found);
            }
        }
    }

    /// Does what the user wants with a template, and asks first when one would be lost.
    pub(crate) fn template(&mut self, wanted: Templating, place: Where) {
        // Another Kiln can have written some since.
        self.forget_templates();
        self.read_templates();
        let is_lost = match &wanted {
            Templating::Keep(new) => self.twin(new).is_some(),
            Templating::Delete(_) => true,
        };
        if is_lost {
            self.templates.asks = Some((wanted, place));
        } else {
            self.do_template(wanted);
        }
    }

    /// The one with the same name that a new one would replace.
    fn twin(&self, new: &Template) -> Option<&Template> {
        let all = self.templates.all.iter().map(|(_, template)| template);
        all.filter(|old| Arc::ptr_eq(&old.board().kinds, &new.board().kinds)).find(|old| is_same_name(&old.name, &new.name))
    }

    /// Asks about the one that would be lost, in the window where it was wanted.
    pub(crate) fn ask_template(&mut self, ctx: &Context, place: Where) {
        let Some((wanted, asked_in)) = self.templates.asks.take() else { return };
        // Its window can be closed meanwhile.
        let here = asked_in.filter(|id| self.views.iter().any(|view| view.id == *id));
        if here != place {
            self.templates.asks = Some((wanted, here));
            return;
        }
        let answer = match &wanted {
            Templating::Keep(new) => {
                let question = format!("You have a template called \"{}\". Replace it with this group? The old one is lost.", new.name);
                confirm(ctx, "Replace template", &question, Icon::Save, "Replace template")
            }
            Templating::Delete(file) => {
                let Some((_, old)) = self.templates.all.iter().find(|(own, _)| own == file) else { return };
                let question = format!("Delete the template \"{}\" for good? Nodes made from it stay on their boards.", old.name);
                confirm(ctx, "Delete template", &question, Icon::Delete, "Delete for good")
            }
        };
        match answer {
            Answer::Main => self.do_template(wanted),
            Answer::Waiting => self.templates.asks = Some((wanted, here)),
            _ => {}
        }
    }

    fn do_template(&mut self, wanted: Templating) {
        match wanted {
            Templating::Keep(new) => {
                let Some(open) = &self.open else { return };
                let is_own =
                    |id: &&kiln_nodes::id::Id| open.boards.get(id).is_some_and(|board| Arc::ptr_eq(&board.kinds, &new.board().kinds));
                let Some(kind) = open.documents.keys().find(is_own).and_then(|id| open.kind_of(*id)) else {
                    return self.fail("The template could not be saved", "The file with its nodes is no longer open");
                };
                match templates::save(&self.templates_folder(kind), &new) {
                    Ok(()) => self.say(Level::Done, format!("Saved the template \"{}\". It is in the Add menu of every project", new.name)),
                    Err(e) => self.fail("The template could not be saved", e),
                }
            }
            Templating::Delete(file) => {
                if let Err(e) = templates::remove(&file) {
                    self.fail("The template could not be deleted", e);
                }
            }
        }
        self.forget_templates();
    }

    /// They are read again when the big canvas is drawn.
    pub(crate) fn forget_templates(&mut self) {
        self.templates = Templates::default();
    }
}
