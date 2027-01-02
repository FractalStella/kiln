//! What the user set for Paint on this computer, in all projects: how the pen presses, and the order of the tools.
use crate::module::Paint;
use crate::pen_curve::PenCurve;
use crate::tool_order::{self, Order};
use kiln_settings::kept;
use kiln_window::{Level, Requests, folders_of};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const FILE: &str = "paint_own.json";

/// The file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    pen: PenCurve,
    /// The groups of tools, by the ids of their actions. Nothing for the usual order.
    tools: Vec<Vec<String>>,
}

pub(crate) struct Own {
    pub pen: PenCurve,
    pub tools: Order,
    /// The order of before the user put the usual one back.
    pub tools_before: Option<Order>,
    /// The pressure changed and is not in the file yet: a slider changes it in every frame.
    pub is_new: bool,
    /// None when Kiln has no folder for it: then it is kept until Kiln closes.
    file: Option<PathBuf>,
}

impl Own {
    /// As it was left. What cannot be read is as usual, and `kept` puts the damaged file aside.
    pub fn read(ctx: &egui::Context) -> Own {
        let file = folders_of(ctx).map(|folders| folders.settings.join(FILE));
        let saved = file.as_deref().and_then(|file| kept::load::<Saved>(file).ok()).map(|read| read.value).unwrap_or_default();
        Own { pen: saved.pen, tools: tool_order::from_ids(&saved.tools), tools_before: None, is_new: false, file }
    }
}

impl Paint {
    /// Writes how the pen presses, when that changed.
    pub(crate) fn write_own(&mut self, kiln: &mut Requests) {
        if std::mem::take(&mut self.own.is_new) {
            let pen = self.own.pen;
            self.keep_own(kiln, |saved| saved.pen = pen);
        }
    }

    pub(crate) fn set_tools(&mut self, order: Order, kiln: &mut Requests) {
        let ids = tool_order::ids(&order);
        self.own.tools = order;
        self.keep_own(kiln, |saved| saved.tools.clone_from(&ids));
    }

    fn keep_own(&self, kiln: &mut Requests, change: impl FnOnce(&mut Saved)) {
        if let Some(Err(why)) = self.own.file.as_deref().map(|file| kept::change(file, change)) {
            kiln.say_more(Level::Warning, "Your settings of Paint could not be kept", why.to_string());
        }
    }
}
