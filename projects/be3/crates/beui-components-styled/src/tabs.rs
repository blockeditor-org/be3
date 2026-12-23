use std::hash::Hash;

use crate::choice::{ChoiceLine, Kind, OPTION_SPACING, OptionFace, always_chosen};
use crate::frame::Frame;
use crate::overscroll::RubberBand;
use crate::scroll::fade_edges;
use crate::tokens::Stroke;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ChoiceButtonHandle, ChoiceOption, ScrollApi, ScrollHandle};
use beui_view::primitives;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Direction, ScrollPosition, Sides};

/// Room around the row for its tabs' focus rings, which the scroll would cut off.
const RING: f32 = Stroke::Hairline.px() + Stroke::Focus.px();

/// Horizontal tabs, with `Choice`'s tab keys. Without room for every tab they scroll along their
/// row, which keeps the chosen one in view. They fade out towards more tabs, with no bar over them.
#[component]
pub fn Tabs<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::ChoiceApi<T>>,

    options: Children<ChoiceOption<T>>,
    #[prop(required)] selected: Binding<T>,
    #[prop(default = String::new())] label: Prop<String>,
) -> NodeId
where
    T: Clone + Eq + Hash + 'static,
{
    let choice = ComponentRef::new();
    let chosen = create_signal(None::<NodeId>);
    let scroll = ComponentRef::<ScrollApi>::new();
    let tabs = view! {
        <ChoiceLine
            api=choice
            options
            selected={always_chosen(selected)}
            kind=Kind::Tabs
            label
            spacing=OPTION_SPACING
        >|handle: ChoiceButtonHandle| {
            let face = view! {
                <OptionFace kind=Kind::Tabs handle />
            };
            create_effect(move || {
                if handle.selected.get() {
                    chosen.set(Some(face));
                }
            });
            on_cleanup(move || {
                if chosen.get_untracked() == Some(face) {
                    chosen.set(None);
                }
            });
            face
        }</ChoiceLine>
    };
    api.fill(choice.get());
    view! {
        <primitives::Frame padding={Sides::all(-RING)}>
            <unstyled::Scroll
                api={scroll.clone()}
                direction=Direction::Horizontal
                fit=true
            >|handle: ScrollHandle| {
                let ScrollHandle { position, .. } = handle;
                keep_in_view(tabs, chosen.read_only(), position, scroll);
                let edges = create_memo(move || fade_edges(Direction::Horizontal, position.get()));
                view! {
                    <Frame fade_edges={edges}>
                        <unstyled::ScrollViewport>
                            <RubberBand scroll=handle>
                                <primitives::Frame padding={Sides::all(RING)}>
                                    {tabs}
                                </primitives::Frame>
                            </RubberBand>
                        </unstyled::ScrollViewport>
                    </Frame>
                }
            }</unstyled::Scroll>
        </primitives::Frame>
    }
}

/// Scrolls the row of `tabs` to the `chosen` one, when that or its place changes or the row has
/// other room, and nothing around the row (`reveal` would scroll the page to it too). A person
/// scrolling the row leaves it where they scroll it.
fn keep_in_view(
    tabs: NodeId,
    chosen: ReadSignal<Option<NodeId>>,
    position: Memo<ScrollPosition>,
    scroll: ComponentRef<ScrollApi>,
) {
    let row = measure(tabs);
    let place = create_memo(move || {
        let row = row.get()?.rect;
        let tab = measure(chosen.get()?).get()?.rect;
        // As fractions of the row, so that where the row is scrolled to and its scale drop out.
        let at = |x: f32| (x - row.min.x) / row.width();
        Some((at(tab.min.x), at(tab.max.x)))
    });
    let lengths = create_memo(move || {
        let position = position.get();
        (position.content, position.viewport)
    });
    // What it last scrolled for: scrolling the row by hand moves the fractions by a rounding alone.
    let kept = StoredCell::new((None::<NodeId>, [f32::NAN; 3]));
    create_effect(move || {
        let (Some((start, end)), (content, viewport)) = (place.get(), lengths.get()) else {
            return;
        };
        let row = content - 2.0 * RING;
        let (start, end) = (start * row, end * row + 2.0 * RING);
        let now = (chosen.get_untracked(), [start, end, viewport]);
        let last = kept.replace(now);
        let same = |(now, last): (&f32, &f32)| (now - last).abs() < 0.5;
        if last.0 == now.0 && now.1.iter().zip(&last.1).all(same) {
            return;
        }
        let offset = position.get_untracked().offset;
        if start < offset {
            scroll.get().scroll_to(start);
        } else if end > offset + viewport {
            scroll.get().scroll_to(end - viewport);
        }
    });
}
