use beui_view::reactive::*;
use beui_view::types::{Direction, MainPointer};

use crate::button::{slab_row, title_row};
use crate::text::{provide_on_glass, use_text_room};
use crate::tokens::{CornerSet, Length, Size, Space};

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
    /// A bar of tools going this way that floats over a phone's page: in pieces as a slab is, each
    /// as long along it as a tool in any bar.
    Tools(Direction),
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
/// The least space there is between two tools in a bar, which its pieces take in.
pub const TOOL_GAP: Space = Space::Xs2;
/// How much higher a bar is than what is pressed in it, on either side.
const TOOL_INSET: Space = Space::Xs;
/// How much further the first and last tools of a bar with rounded ends stand from them, clear of
/// the curve.
pub const TOOLS_END: Space = Space::Md;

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
        let pointer = use_main_pointer();
        create_memo(move || match self.get() {
            Place::Title => title.get(),
            Place::Slab => slab.get(),
            Place::Tools(_) => {
                let pressed = match pointer.get() {
                    MainPointer::Coarse => control.get().px().max(Size::Touch.px()),
                    MainPointer::Fine => control.get().px(),
                };
                Size::Custom(pressed + 2.0 * TOOL_INSET.px())
            }
            Place::Field => Size::Custom(control.get().px() - 2.0 * FIELD_INSET.px()),
            _ => control.get(),
        })
    }

    pub(crate) fn pieces(self) -> Memo<bool> {
        create_memo(move || self.get().in_pieces())
    }

    /// Whether it is in no bar of pieces, whatever changes.
    pub(crate) fn never_pieces(self) -> bool {
        matches!(self, Placed::Fixed(place) if !place.in_pieces())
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
        matches!(self, Place::Title | Place::Slab | Place::Tools(_))
    }

    /// How much room the piece of a bar of tools that has these of the bar's corners leaves at
    /// each end of the bar.
    pub(crate) fn end_room(self, corners: CornerSet) -> [f32; 2] {
        let at_end = match self {
            Place::Tools(Direction::Horizontal) => [corners.top_left, corners.top_right],
            Place::Tools(Direction::Vertical) => [corners.top_left, corners.bottom_left],
            _ => [false; 2],
        };
        at_end.map(|at_end| if at_end { TOOLS_END.px() } else { 0.0 })
    }

    /// `length` with `more` room where that is a least one.
    pub(crate) fn longer(length: Length, more: f32) -> Length {
        match length {
            Length::AtLeast(size) => Length::AtLeast(Size::Custom(size.px() + more)),
            length => length,
        }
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
