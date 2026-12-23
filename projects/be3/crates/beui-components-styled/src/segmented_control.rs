use std::hash::Hash;

use crate::choice::{ChoiceLine, SegmentFace};
use crate::frame::{Border, Frame, Radius};
use crate::list::List;
use crate::tokens::Space;
use beui_components_unstyled::{ChoiceItem, ChoiceOptionHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

const TRACK_PADDING: Space = Space::Xs2;
const SEGMENT_SPACING: Space = Space::Xs2;

/// One of a few short options, a value or which of a place's views to show: a radio group drawn as
/// joined segments. Without room for every segment they share the width and ellipsize their labels.
#[component]
pub fn SegmentedControl<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::ChoiceApi<T>>,

    options: Children<ChoiceItem<T>>,
    #[prop(required)] selected: Binding<T>,
    #[prop(default = String::new())] label: Prop<String>,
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
                <Frame border=Border::DEFAULT radius=Radius::Md padding=TRACK_PADDING>
                    <ChoiceLine
                        api=choice
                        options
                        selected={always_chosen}
                        label
                        spacing=SEGMENT_SPACING
                        shrink=true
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
