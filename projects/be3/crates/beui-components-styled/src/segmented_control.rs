use std::hash::Hash;

use crate::choice::{ChoiceLine, SegmentFace};
use crate::frame::{ColorRole, Frame, Radius};
use crate::list::List;
use crate::text::use_text_room;
use crate::tokens::{Size, Space};
use beui_components_unstyled::{ChoiceItem, ChoiceOptionHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

const TRACK_PADDING: Space = Space::Xs2;
const SEGMENT_SPACING: Space = Space::Xs2;

/// One of a few short options, a value or which of a place's views to show: a radio group drawn as
/// joined segments. Where each option `opens` a page of its own they are tabs instead, and an arrow
/// key only moves to one, which a press, Enter or Space opens. Without room for every segment they
/// share the width and ellipsize their labels.
#[component]
pub fn SegmentedControl<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::ChoiceApi<T>>,

    options: Children<ChoiceItem<T>>,
    #[prop(required)] selected: Binding<T>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] opens: bool,
) -> NodeId
where
    T: Clone + Eq + Hash + 'static,
{
    let always_chosen = Binding::new(
        Prop::dynamic(move || Some(selected.get())),
        move |chosen: Option<T>| {
            if let Some(chosen) = chosen {
                selected.set(chosen);
            }
        },
    );
    let choice = ComponentRef::new();
    let control = view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ListItem shrink=1.0>
                <Frame
                    height={use_text_room(Size::Control)}
                    fill=ColorRole::Control
                    radius=Radius::Control
                    padding=TRACK_PADDING
                >
                    <ChoiceLine
                        api=choice
                        options
                        selected={always_chosen}
                        label
                        opens
                        spacing=SEGMENT_SPACING
                    >|handle: ChoiceOptionHandle|
                        <SegmentFace handle />
                    </ChoiceLine>
                </Frame>
            </ListItem>
        </List>
    };
    api.fill(choice.get());
    control
}
