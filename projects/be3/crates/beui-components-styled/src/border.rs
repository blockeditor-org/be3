use crate::frame::{ColorRole, Frame};

use crate::material::{Material, Pane};
use crate::place::Placed;
use crate::tokens::{Length, Size, Stroke};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

fn measurement_along(
    axis: Direction,
    direction: Prop<Direction>,
    length: Prop<Length>,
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
    if untrack(|| place.get().in_pieces()) {
        let row = place.row();
        let hairline = Size::Custom(Stroke::Hairline.px());
        let width = create_memo(move || match direction.get() {
            Direction::Horizontal => Length::FILL,
            Direction::Vertical => Length::Size(hairline),
        });
        let height = create_memo(move || match direction.get() {
            Direction::Horizontal => Length::Size(hairline),
            Direction::Vertical => Length::Size(row.get()),
        });
        return view! {
            <Pane material=Material::Cut width height />
        };
    }
    let width = measurement_along(Direction::Horizontal, direction, length);
    let height = measurement_along(Direction::Vertical, direction, length);
    view! {
        <Frame fill=ColorRole::Border width=width height=height />
    }
}
