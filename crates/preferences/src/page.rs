//! The pages of the settings.
use kiln_look::Icon;

/// A page, in the order of the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Look,
    Text,
    Panels,
    Keys,
    Storage,
    Yours,
    Computer,
    Updates,
    About,
}

impl Page {
    /// The list, in groups with a line between them.
    pub const GROUPS: [&'static [Page]; 3] =
        [&[Page::Look, Page::Text, Page::Panels, Page::Keys], &[Page::Storage, Page::Yours], &[Page::Computer, Page::Updates, Page::About]];

    /// All of them.
    pub fn all() -> impl Iterator<Item = Page> {
        Page::GROUPS.into_iter().flatten().copied()
    }

    /// The id of the action that shows it.
    pub fn id(self) -> &'static str {
        match self {
            Page::Look => "look",
            Page::Text => "text",
            Page::Panels => "panels",
            Page::Keys => "keys",
            Page::Storage => "storage",
            Page::Yours => "yours",
            Page::Computer => "computer",
            Page::Updates => "updates",
            Page::About => "about",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Page::Look => "Look",
            Page::Text => "Text and size",
            Page::Panels => "Panels and layout",
            Page::Keys => "Keys",
            Page::Storage => "Storage",
            Page::Yours => "Your settings",
            Page::Computer => "This computer",
            Page::Updates => "Updates",
            Page::About => "About and licences",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Page::Look => Icon::Image,
            Page::Text => Icon::Text,
            Page::Panels => Icon::Docks,
            Page::Keys => Icon::Keyboard,
            Page::Storage => Icon::Archive,
            Page::Yours => Icon::Export,
            Page::Computer => Icon::User,
            Page::Updates => Icon::Import,
            Page::About => Icon::Info,
        }
    }

    /// Other words for what is on it, for the search.
    fn words(self) -> &'static str {
        match self {
            Page::Look => "wallpaper background picture own strength random adult pattern sparks home modules reset",
            Page::Text => "density compact comfortable large interface zoom scale font ligatures",
            Page::Panels => "window docks strips icons small",
            Page::Keys => "keyboard shortcuts hotkeys change",
            Page::Storage => "space disk folder size remove delete library downloads programs cache projects",
            Page::Yours => "export import save bring backup copy move another computer library undo",
            Page::Computer => "name git you me team commits default folder new projects place",
            Page::Updates => "new versions betas stable finished releases channel upgrade",
            Page::About => "version licence license credits third-party software fonts components",
        }
    }

    /// Whether a search finds it: every typed word begins a word of its name or of what is on it.
    pub fn found(self, typed: &str) -> bool {
        let texts = [self.name().to_lowercase(), self.words().to_owned()];
        let has = |word: &str| texts.iter().any(|text| text.split_whitespace().any(|own| own.starts_with(word)));
        typed.to_lowercase().split_whitespace().all(has)
    }
}
