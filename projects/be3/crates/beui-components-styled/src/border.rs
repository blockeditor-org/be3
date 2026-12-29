use crate::frame::{ColorRole, Frame};

use crate::material::{Material, Pane};
use crate::place::{Place, Placed};
use crate::tokens::{Length, Size, Stroke};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

fn measurement_along(
    axis: Direction,
    direction: Memo<Direction>,
    length: Memo<Length>,
) -> Memo<Length> {
    create_memo(move || match direction.get() == axis {
        true => length.get(),
        false => Length::Size(Size::Custom(Stroke::Hairline.px())),
    })
}

/// A line between two parts of what it is in. In a bar made of pieces it goes from one side to
/// the other, and cuts the bar where that is glass.
#[component]
pub fn Separator(
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
    #[prop(default = Length::INTRINSIC)] length: Prop<Length>,
) -> NodeId {
    let place = Placed::here();
    let direction = direction.memo();
    let across_pieces = place.pieces();
    let row = place.row();
    let length = create_memo(move || match (place.get(), direction.get()) {
        _ if !across_pieces.get() => length.get(),
        (Place::Tools(_), _) | (_, Direction::Vertical) => Length::Size(row.get()),
        (_, Direction::Horizontal) => Length::FILL,
    });
    let width = measurement_along(Direction::Horizontal, direction, length);
    let height = measurement_along(Direction::Vertical, direction, length);
    if !place.never_pieces() {
        let material = create_memo(move || match across_pieces.get() {
            true => Material::Cut,
            false => Material::None,
        });
        return view! {
            <Pane material fill=ColorRole::Border width height />
        };
    }
    view! {
        <Frame fill=ColorRole::Border width=width height=height />
    }
}
