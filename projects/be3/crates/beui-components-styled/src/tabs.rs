use std::hash::Hash;

use crate::choice::{ChoiceLine, Collapsing, Kind, OPTION_SPACING, OptionFace, Wide};
use beui_components_unstyled::{ChoiceButtonHandle, ChoiceOption};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// Horizontal tabs, with `Choice`'s tab keys. Without room for every tab it
/// becomes a `Select`, with its keys.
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
    let label = create_memo(move || label.get());
    let choice = ComponentRef::new();
    let built = view! {
        <Collapsing options selected label>|wide: Wide<T>|
            <ChoiceLine
                api=choice
                options={wide.options}
                selected={wide.selected}
                kind=Kind::Tabs
                label
                spacing=OPTION_SPACING
            >|handle: ChoiceButtonHandle|
                <OptionFace kind=Kind::Tabs handle />
            </ChoiceLine>
        </Collapsing>
    };
    api.fill(choice.get());
    built
}
