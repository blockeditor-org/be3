use beui_view::reactive::*;
use beui_view::types::Direction;

use crate::button::{slab_row, title_row};
use crate::text::{provide_on_glass, use_text_room};
use crate::tokens::{Size, Space};

/// Where what is being built is, for what looks different there. A button is outlined and full
/// size on a page of its own, and plain, in the size of what it is among, in a bar, a row or beside
/// a field. What holds controls says so of what it holds, and a popup, a sheet or a dialog opened
/// from it is a page again. Public for the dock's styles; `beui::styled` does not offer it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Place {
    #[default]
    Page,
    /// A tool bar going this way: a tool is as long across it as every control is, and shorter
    /// along it, so that the bar holds more of them.
    Bar(Direction),
    /// A row, or a heading or field no taller than one.
    Row,
    /// A title bar, whose pieces its buttons fill.
    Title,
    /// A phone's bar: as a title bar, with what is in it as large as on a page.
    Slab,
    /// Beside fields, or in a setting: as tall as on a page.
    Line,
    /// In a field, inside its border.
    Field,
}

/// The [`Place`] of what is being built, which may change while it is there (a row's controls are
/// as large as on a page once a finger is to press them), so what looks different by it reads it
/// where that is decided.
#[derive(Clone, Copy)]
pub(crate) enum Placed {
    Fixed(Place),
    Changing(Memo<Place>),
}

/// Between a field's border and what shows of a button in it, which is pressed as high as the
/// field is.
pub(crate) const FIELD_INSET: Space = Space::Xs2;

impl Placed {
    pub(crate) fn here() -> Self {
        use_context().unwrap_or(Placed::Fixed(Place::default()))
    }

    pub(crate) fn get(self) -> Place {
        match self {
            Placed::Fixed(place) => place,
            Placed::Changing(place) => place.get(),
        }
    }

    /// What `look` says of the place, a plain value where that never changes.
    pub(crate) fn look<T: 'static>(self, look: impl Fn(Place) -> T + 'static) -> Prop<T> {
        match self {
            Placed::Fixed(place) => Prop::Static(look(place)),
            Placed::Changing(place) => Prop::dynamic(move || look(place.get())),
        }
    }

    /// How high the controls of the line are here.
    pub(crate) fn row(self) -> Memo<Size> {
        let title = title_row();
        let slab = slab_row();
        let control = use_text_room(Size::Control);
        create_memo(move || match self.get() {
            Place::Title => title.get(),
            Place::Slab => slab.get(),
            Place::Field => Size::Custom(control.get().px() - 2.0 * FIELD_INSET.px()),
            _ => control.get(),
        })
    }

    /// Says so of what the component holds.
    pub(crate) fn provide(self) {
        provide_context(self);
        // What opens from a bar is a page again, on nothing that may be glass.
        if matches!(self, Placed::Fixed(Place::Page)) {
            provide_on_glass(|| false);
        }
    }
}

impl Place {
    /// Says so of what the component holds.
    pub fn provide(self) {
        Placed::Fixed(self).provide();
    }

    /// Whether its buttons are pieces of the bar they are in, from one side of it to the other.
    pub fn in_pieces(self) -> bool {
        matches!(self, Place::Title | Place::Slab)
    }

    pub(crate) fn plain(self) -> bool {
        self != Place::Page
    }
}

/// What `content` builds, at `place`.
#[component]
pub fn AtPlace(place: Prop<Place>, #[prop(children)] content: Build<NodeId>) -> NodeId {
    match place {
        Prop::Static(place) => Placed::Fixed(place),
        place => Placed::Changing(place.memo()),
    }
    .provide();
    content.call()
}
