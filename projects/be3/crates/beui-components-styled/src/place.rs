use beui_view::reactive::*;

/// Where what is being built is, for what looks different there: a button is quiet in a bar, a row
/// or a menu, which are full of them, and stands out anywhere else. A bar, a row or a menu says so
/// of what it holds, and a popup, a sheet or a dialog opened from one is a place of its own.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Place {
    #[default]
    Body,
    Bar,
    Row,
    Menu,
}

impl Place {
    pub(crate) fn here() -> Self {
        use_context().unwrap_or_default()
    }

    pub(crate) fn quiet(self) -> bool {
        self != Place::Body
    }
}

pub fn provide_place(place: Place) {
    provide_context(place);
}

/// What `content` builds, at `place`.
#[component]
pub fn Placed(place: Place, #[prop(children)] content: Build<NodeId>) -> NodeId {
    provide_place(place);
    content.call()
}
