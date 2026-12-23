use std::hash::Hash;

use crate::choice::{ChoiceLine, Kind, SegmentFace, always_chosen};
use crate::frame::{Border, Frame, Radius};
use crate::list::List;
use crate::tokens::Space;
use beui_components_unstyled::{ChoiceButtonHandle, ChoiceOption};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

const TRACK_PADDING: Space = Space::Xs2;
const SEGMENT_SPACING: Space = Space::Xs2;

/// A radio group drawn as joined segments, with `Choice`'s radio keys. Without room for every
/// segment they share the width and ellipsize their labels.
#[component]
pub fn SegmentedControl<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::ChoiceApi<T>>,

    options: Children<ChoiceOption<T>>,
    #[prop(required)] selected: Binding<T>,
    #[prop(default = String::new())] label: Prop<String>,
) -> NodeId
where
    T: Clone + Eq + Hash + 'static,
{
    let choice = ComponentRef::new();
    let control = view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <ListItem shrink=1.0>
                <Frame border=Border::DEFAULT radius=Radius::Md padding=TRACK_PADDING>
                    <ChoiceLine
                        api=choice
                        options
                        selected={always_chosen(selected)}
                        kind=Kind::Radio
                        label
                        spacing=SEGMENT_SPACING
                        shrink=true
                    >|handle: ChoiceButtonHandle|
                        <SegmentFace handle />
                    </ChoiceLine>
                </Frame>
            </ListItem>
        </List>
    };
    api.fill(choice.get());
    control
}
