use beui_view::reactive::*;
use beui_view::types::MainPointer;

use crate::text::{provide_on_glass, use_text_room};
use crate::theme::use_tap_room;
use crate::tokens::Size;

/// How high everything in a tool bar is drawn under a finger, of the `Size::Touch` it has to press:
/// smaller than the bar, so its tools stand apart from its edges.
const TOUCH_TOOL: Size = Size::Xl;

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
    /// A title bar, whose pieces its buttons fill.
    Title,
    /// Beside fields, in a setting, or in a bar for fingers: as tall as on a page.
    Line,
}

/// The [`Place`] of what is being built, which may change while it is there (a row's controls are
/// as large as on a page once a finger is to press them), so what looks different by it reads it
/// where that is decided.
#[derive(Clone, Copy)]
pub(crate) enum Placed {
    Fixed(Place),
    Changing(Memo<Place>),
}

/// Whether the tool bar around what is being built stands upright: its tools have none beside them
/// to be as high as, and higher ones would make it longer.
#[derive(Clone, Copy)]
pub(crate) struct Upright(pub(crate) Memo<bool>);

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

    /// Of the buttons in a row or a field: a finger presses them as large as on a page, or, in a
    /// tool bar, as large as its tools.
    pub(crate) fn in_row() -> Self {
        let around = Placed::here();
        let pointer = use_main_pointer();
        Placed::Changing(create_memo(move || match (pointer.get(), around.get()) {
            (MainPointer::Fine, _) => Place::Row,
            (MainPointer::Coarse, Place::Bar) => Place::Bar,
            (MainPointer::Coarse, _) => Place::Line,
        }))
    }

    /// How high every control of the bar is here: a tool bar's, or else a title bar's row.
    pub(crate) fn row(self) -> Memo<Size> {
        let upright = use_context::<Upright>();
        let title = use_tap_room(Size::Row);
        let tool = use_text_room(TOUCH_TOOL);
        let pointer = use_main_pointer();
        create_memo(move || match (self.get(), pointer.get()) {
            (Place::Bar, _) if upright.is_some_and(|Upright(upright)| upright.get()) => {
                Size::Toolbar
            }
            (Place::Bar, MainPointer::Fine) => Size::Toolbar,
            (Place::Bar, MainPointer::Coarse) => tool.get(),
            _ => title.get(),
        })
    }

    /// Says so of what the component holds.
    pub(crate) fn provide(self) {
        provide_context(self);
        // What opens from a bar is a page again, on nothing that may be glass.
        if matches!(self, Placed::Fixed(Place::Page)) {
            provide_on_glass(false);
        }
    }
}

/// How high a field of one line is where it is built: in a tool bar under a finger as high as the
/// tools beside it.
pub(crate) fn use_field_height() -> Memo<Size> {
    let place = Placed::here();
    let field = use_tap_room(Size::Field);
    let row = place.row();
    let pointer = use_main_pointer();
    create_memo(move || match (place.get(), pointer.get()) {
        (Place::Bar, MainPointer::Coarse) => row.get(),
        _ => field.get(),
    })
}

impl Place {
    /// Says so of what the component holds.
    pub fn provide(self) {
        Placed::Fixed(self).provide();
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

/// What `content` builds, as in a row (`Placed::in_row`).
#[component]
pub(crate) fn InRow(#[prop(children)] content: Build<NodeId>) -> NodeId {
    Placed::in_row().provide();
    content.call()
}
