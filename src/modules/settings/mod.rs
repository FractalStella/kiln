//! The one Settings screen (the gear in the top bar, Ctrl+,): a list of pages at the left, the picked one beside it.
pub mod tabs;

/// A page of Settings, in the order of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Look,
    Text,
    Panels,
    Keys,
    Sound,
    Storage,
    Tools,
    Computer,
    Privacy,
    Updates,
    About,
}

impl Page {
    /// The list, in groups with a line between them.
    pub const GROUPS: [&'static [Page]; 4] = [
        &[Page::Look, Page::Text, Page::Panels],
        &[Page::Keys, Page::Sound],
        &[Page::Storage, Page::Tools],
        &[Page::Computer, Page::Privacy, Page::Updates, Page::About],
    ];
    pub const ALL: [Page; 11] = [
        Page::Look,
        Page::Text,
        Page::Panels,
        Page::Keys,
        Page::Sound,
        Page::Storage,
        Page::Tools,
        Page::Computer,
        Page::Privacy,
        Page::Updates,
        Page::About,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Page::Look => "Look",
            Page::Text => "Text and size",
            Page::Panels => "Panels and layout",
            Page::Keys => "Keys",
            Page::Sound => "Sound",
            Page::Storage => "Storage",
            Page::Tools => "Extra tools",
            Page::Computer => "This computer",
            Page::Privacy => "Privacy",
            Page::Updates => "Updates",
            Page::About => "About and licences",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Page::Look => "paint",
            Page::Text => "text",
            Page::Panels => "docks",
            Page::Keys => "keyboard",
            Page::Sound => "volume",
            Page::Storage => "archive",
            Page::Tools => "plug",
            Page::Computer => "user",
            Page::Privacy => "lock",
            Page::Updates => "refresh",
            Page::About => "info",
        }
    }

    /// What stands on the page, for the search: the names of its settings and other words for them.
    pub fn words(self) -> &'static str {
        match self {
            Page::Look => "background picture wallpaper strength random adult pattern rising sparks own pictures reset theme colours",
            Page::Text => "density layout compact comfortable large interface size zoom scale font ligatures",
            Page::Panels => "window layout docks scene view quality speed fast balanced sharp",
            Page::Keys => "keyboard shortcuts hotkeys change keys",
            Page::Sound => "volume mute speaker test",
            Page::Storage => "space disk data folder measure remove brushes wallpapers engine previews",
            Page::Tools => "c# csharp blender rust c++ language server download install",
            Page::Computer => "name git github account sign in you team",
            Page::Privacy => "feature usage count export tester files reset",
            Page::Updates => "channel stable beta alpha version debug developer overlay control names testing",
            Page::About => "version licence license credits third-party software fonts components",
        }
    }

    /// Whether a search finds the page: every word starts a word of its name or of what stands on it.
    pub fn found(self, search: &str) -> bool {
        let texts = [self.name().to_lowercase(), self.words().to_string()];
        search.to_lowercase().split_whitespace().all(|word| texts.iter().any(|t| t.split_whitespace().any(|w| w.starts_with(word))))
    }
}

/// Asks Settings to show a page; `module` picks whose keys the Keys page lists.
struct Show {
    page: Page,
    module: Option<&'static str>,
}

/// A press on the switch for counting feature use. The shell keeps the answer with its preferences.
pub struct CountUsage(pub bool);

/// Opens Settings on `page`.
pub fn open(page: Page) {
    show(Show { page, module: None });
}

/// Opens Settings where the keys of `module` are changed, or those of all modules.
pub fn open_keys(module: Option<&'static str>) {
    show(Show { page: Page::Keys, module });
}

fn show(what: Show) {
    crate::modules::mailbox::send(what);
    crate::modules::request_tab("customize");
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/settings/tests.rs"]
mod tests;
