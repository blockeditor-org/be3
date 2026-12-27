use crate::list::List;
use crate::place::{Place, Placed};
use crate::row::{RowFace, RowSize, RowTrailing};
use crate::text::TextColor;
use crate::tokens::{Size, Space};
use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::MainPointer;
use beui_view::types::icons::Glyph;
use beui_view::types::{Align, Direction};

const CONTROL_SPACING: Space = Space::Xs2;
/// How far down a row its controls are centred in.
const CONTROLS_WITHIN: Size = Size::TouchRow;

/// A button shaped as a row: a row that does something when it is pressed, and is never the
/// chosen one of a list, which is a [`Collection`](crate::collection::Collection)'s item. It is as
/// tall as the main pointer says, and under `MainPointer::Coarse` tall enough to tap.
///
/// It shows its `label` over its `detail`, or the `children` a caller draws where those cannot say
/// it, which is then all it shows, and `label` alone says all of it to a screen reader. What else
/// can be done with what the row is of (dismiss it, disconnect it) goes beside it, in a
/// [`RowWithControls`], never in the row, which is a button.
#[component]
pub fn ActionRow(
    label: Prop<String>,
    #[prop(default = String::new())] detail: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] glyph_color: Prop<Option<TextColor>>,
    #[prop(default = RowTrailing::None)] trailing: Prop<RowTrailing>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] danger: bool,
    on_click: Callback<()>,
    #[prop(children)] children: Option<Build<NodeId>>,
) -> NodeId {
    assert!(
        children.is_none()
            || matches!(&detail, Prop::Static(detail) if detail.is_empty())
                && matches!(glyph, Prop::Static(None))
                && matches!(glyph_color, Prop::Static(None))
                && matches!(trailing, Prop::Static(RowTrailing::None)),
        "an `ActionRow` that draws its `children` shows no `detail`, `glyph` or `trailing`"
    );
    let detail = create_memo(move || detail.get());
    let children = children.map(Build::call);
    view! {
        <unstyled::Button
            label
            status={detail}
            glyph
            disabled
            on_click={on_click}
        >|handle: unstyled::ButtonHandle|
            <RowFace
                hovered={handle.hovered}
                active={handle.active}
                focused={handle.focused}
                disabled={handle.disabled}
                danger
                size={RowSize::here()}
                label={handle.label}
                glyph={handle.glyph}
                glyph_color
                detail
                trailing
                children
            />
        </unstyled::Button>
    }
}

/// An [`ActionRow`] and, beside it, the buttons for what else can be done with what it is of:
/// beside its middle, or beside the first lines of a tall one. Under `MainPointer::Coarse` they are
/// as large as on a page, for a finger.
#[component]
pub fn RowWithControls(controls: Build<Children<ListItem>>, children: Child) -> NodeId {
    let pointer = use_main_pointer();
    let place = create_memo(move || match pointer.get() {
        MainPointer::Fine => Place::Row,
        MainPointer::Coarse => Place::Line,
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Stretch spacing=CONTROL_SPACING>
            <ListItem grow=1.0>{children}</ListItem>
            <List spacing=Space::None>
                <ListItem grow=1.0 max={CONTROLS_WITHIN.px()}>
                    <Controls place>|| { controls.call() }</Controls>
                </ListItem>
            </List>
        </List>
    }
}

#[component]
fn Controls(place: Memo<Place>, #[prop(children)] controls: Build<Children<ListItem>>) -> NodeId {
    Placed::Changing(place).provide();
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=CONTROL_SPACING>
            {controls.call()}
        </List>
    }
}
