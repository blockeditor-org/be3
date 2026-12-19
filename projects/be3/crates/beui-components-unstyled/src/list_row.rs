use accesskit::Role;

use crate::roving::{CompositeItem, CompositeItemHandle, Roving, RovingOptions};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

/// A selectable row: a press or Space reports `on_click`, and, while `activates`, a double
/// press or Enter reports `on_activate`. A `CompositeItem` read as a selected or unselected
/// list box option. A row stands alone, its own Tab stop: its `Roving` holds it alone.
#[component]
pub fn ListRow(
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] selected: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = true)] activates: bool,
    #[prop(children)] content: Render<CompositeItemHandle, NodeId>,
    on_click: Callback<()>,
    on_activate: Callback<()>,
) -> NodeId {
    let disabled = create_memo(move || disabled.get());
    let roving = Roving::new(
        create_memo(|| vec![()]),
        create_memo(|| None),
        RovingOptions {
            disabled: Some(Func::new(move |()| disabled.get())),
            ..RovingOptions::default()
        },
    );
    let on_activate = match activates {
        true => on_activate,
        false => Callback::empty(),
    };
    view! {
        <CompositeItem
            roving
            item_key=()
            role=Role::ListBoxOption
            label
            selected={move || Some(selected.get())}
            cursor=beui_view::types::CursorIcon::PointingHand
            on_click={on_click}
            on_activate={on_activate}
            content
        />
    }
}
