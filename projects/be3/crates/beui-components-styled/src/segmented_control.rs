use std::hash::Hash;

use crate::choice::{ChoiceLine, Collapsing, Kind, SegmentFace, Wide};
use crate::frame::{Border, Frame, Radius};
use crate::list::List;
use crate::tokens::Space;
use beui_components_unstyled::{ChoiceButtonHandle, ChoiceOption};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

const TRACK_PADDING: Space = Space::Xs2;
const SEGMENT_SPACING: Space = Space::Xs2;

/// A radio group drawn as joined segments, with `Choice`'s radio keys. Without
/// room for every segment it becomes a `Select`, with its keys.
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
    let label = create_memo(move || label.get());
    let choice = ComponentRef::new();
    let built = view! {
        <Collapsing options selected label>|wide: Wide<T>|
            <List direction=Direction::Horizontal spacing=Space::None>
                <Frame border=Border::DEFAULT radius=Radius::Md padding=TRACK_PADDING>
                    <ChoiceLine
                        api=choice
                        options={wide.options}
                        selected={wide.selected}
                        kind=Kind::Radio
                        label
                        spacing=SEGMENT_SPACING
                    >|handle: ChoiceButtonHandle|
                        <SegmentFace handle />
                    </ChoiceLine>
                </Frame>
            </List>
        </Collapsing>
    };
    api.fill(choice.get());
    built
}
