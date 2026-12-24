use beui_view::reactive::*;

/// Where what is being built is, for what looks different there. A button is outlined and full
/// size on a page of its own, and plain, in the size of what it is among, in a bar, a row or beside
/// a field. What holds controls says so of what it holds, and a popup, a sheet or a dialog opened
/// from it is a page again. Public for the dock's styles; `beui::styled` does not offer it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Place {
    #[default]
    Page,
    Bar,
    /// A row, or a heading or field no taller than one.
    Row,
    /// Beside fields, in a setting, or in a bar for fingers: as tall as on a page.
    Line,
}

impl Place {
    pub(crate) fn here() -> Self {
        use_context().unwrap_or_default()
    }

    pub(crate) fn plain(self) -> bool {
        self != Place::Page
    }
}

/// What `content` builds, at `place`.
#[component]
pub fn AtPlace(place: Place, #[prop(children)] content: Build<NodeId>) -> NodeId {
    provide_context(place);
    content.call()
}
