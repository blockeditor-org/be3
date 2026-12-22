use std::hash::Hash;

use crate::choice::{ChoiceLine, Kind, OPTION_SPACING, OptionFace};
use beui_components_unstyled::{ChoiceButtonHandle, ChoiceOption};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

#[component]
pub fn RadioGroup<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::ChoiceApi<T>>,

    options: Children<ChoiceOption<T>>,
    selected: Binding<Option<T>>,
) -> NodeId
where
    T: Clone + Eq + Hash + 'static,
{
    view! {
        <ChoiceLine
            api
            options={options.into_run()}
            selected
            kind=Kind::Radio
            direction=Direction::Vertical
            spacing=OPTION_SPACING
        >|handle: ChoiceButtonHandle|
            <OptionFace kind=Kind::Radio handle />
        </ChoiceLine>
    }
}
