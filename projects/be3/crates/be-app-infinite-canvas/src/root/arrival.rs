//! What is dragged onto the canvas from elsewhere (another app's block, files from outside the
//! host): the canvas is a site that takes it at the point under the pointer, where it shows the
//! card it would add.

use be_sdk_beui::Arrival;
use be_sdk_beui::beui::canvas::CanvasItem;
use be_sdk_beui::beui::drag;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_type_infinite_canvas::CanvasPoint;

use crate::geometry::new_card_size;

use super::state::CanvasState;

/// The card dropping what is over the canvas would add.
#[component]
pub(crate) fn ArrivingCard(state: CanvasState) -> DynamicSegment<CanvasItem> {
    let site = use_drop_site(
        Func::new(move |arrival: Arrival| state.takes(&arrival)),
        // Not taken where no camera says where it would land.
        Func::new(move |_: Arrival| {
            drag::custom(state.surface(), move |_, at| state.world_at(at.pos))
        }),
        Callback::new(move |(arrival, at): (Arrival, CanvasPoint)| {
            state.take_arrival(&arrival, at);
        }),
    );
    let size = new_card_size();
    let left = create_memo(move || site.over.get().map_or(0.0, |at| at.x - size.x / 2.0));
    let top = create_memo(move || site.over.get().map_or(0.0, |at| at.y - size.y / 2.0));
    view! {
        <Show value={move || site.over.with(Option::is_some)}>
            <CanvasItem
                x={left}
                y={top}
                width={size.x}
                height={size.y}
                @test_id={"infinite-canvas.arriving"}
            >
                <Frame fill=ColorRole::AccentSoft radius=Radius::Sm border={Border::FOCUS} />
            </CanvasItem>
        </Show>
    }
}
