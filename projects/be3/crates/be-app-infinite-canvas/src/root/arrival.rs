//! What is dragged onto the canvas from elsewhere (another canvas's items, another app's block,
//! files from outside the host): the canvas is a site that takes it at the point under the
//! pointer, where it shows the room it would take.

use be_sdk_beui::Arrival;
use be_sdk_beui::beui::canvas::CanvasItem;
use be_sdk_beui::beui::drag;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_type_infinite_canvas::CanvasPoint;

use super::state::CanvasState;

/// Where dropping what is over the canvas would put it.
#[component]
pub(crate) fn ArrivingCard(state: CanvasState) -> DynamicSegment<CanvasItem> {
    let site = use_drop_site(
        Func::new(move |arrival: Arrival| state.takes(&arrival)),
        // Not taken where no camera says where it would land.
        Func::new(move |arrival: Arrival| {
            let size = state.arriving_size(&arrival);
            drag::custom(state.surface(), move |_, at| {
                Some((state.world_at(at.pos)?, size))
            })
        }),
        Callback::new(
            move |(arrival, (at, _)): (Arrival, (CanvasPoint, CanvasPoint))| {
                state.take_arrival(&arrival, at);
            },
        ),
    );
    let none = (CanvasPoint::default(), CanvasPoint::default());
    let over = create_memo(move || site.over.get().unwrap_or(none));
    let left = create_memo(move || over.with(|(at, size)| at.x - size.x / 2.0));
    let top = create_memo(move || over.with(|(at, size)| at.y - size.y / 2.0));
    let width = create_memo(move || over.with(|(_, size)| size.x));
    let height = create_memo(move || over.with(|(_, size)| size.y));
    view! {
        <Show value={move || site.over.with(Option::is_some)}>
            <CanvasItem
                x={left}
                y={top}
                width={width}
                height={height}
                @test_id={"infinite-canvas.arriving"}
            >
                <Frame fill=ColorRole::AccentSoft radius=Radius::Inner border={Border::FOCUS} />
            </CanvasItem>
        </Show>
    }
}
