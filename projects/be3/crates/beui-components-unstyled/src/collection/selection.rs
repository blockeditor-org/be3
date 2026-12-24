use std::hash::Hash;

use super::CollectionRoot;
use super::entry::MoreButton;
use crate::button::ButtonHandle;
use crate::layer_stack::on_back;
use crate::roving::{ItemContextMenu, ItemMenu};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::BackGesture;

/// What the parts of a `Collection` say of what a finger is selecting, whatever its keys are.
#[derive(Clone, Copy)]
pub(super) struct SelectionRoot {
    selecting: ReadSignal<bool>,
    count: Memo<usize>,
    /// Read tracked.
    has_menu: Func<(), bool>,
    menu: Option<ItemContextMenu>,
    select_all: Callback<()>,
    done: Callback<()>,
}

impl SelectionRoot {
    pub(super) fn new<K: Clone + Eq + Hash + 'static>(root: CollectionRoot<K>) -> Self {
        // Any of several selected has the menu of them all.
        let menu_of_picked = move |picked: &[K]| {
            let menus = root.menu?;
            picked.iter().find_map(|key| menus.menu.call(key.clone()))
        };
        Self {
            selecting: root.selecting.read_only(),
            count: create_memo(move || root.picked.with(Vec::len)),
            has_menu: Func::new(move |()| {
                root.picked.with(|picked| menu_of_picked(picked).is_some())
            }),
            menu: root.menu.map(|menus| ItemContextMenu {
                items: ItemMenu::new(move || {
                    let picked = root.picked.get_untracked();
                    menu_of_picked(&picked).map_or_else(Children::default, |menu| menu.build())
                }),
                popup: menus.popup,
            }),
            select_all: Callback::new(move |()| root.select_all()),
            done: Callback::new(move |()| root.rest()),
        }
    }

    fn of(part: &str) -> Self {
        use_context().unwrap_or_else(|| {
            panic!("a `{part}` is placed in a `Collection` that several are selected in")
        })
    }
}

/// What a [`CollectionSelection`]'s face is drawn from.
#[derive(Clone, Copy)]
pub struct CollectionSelectionHandle {
    /// How many items are selected.
    pub count: Memo<usize>,
    /// Whether what is selected has a menu, for a [`CollectionSelectionMenuButton`].
    pub has_menu: Memo<bool>,
    pub select_all: Callback<()>,
    /// Lets go of what is selected, as Escape and back do.
    pub done: Callback<()>,
}

/// Says what is selected, and what to do with it, while taps put the items of the `Collection` it is
/// placed in into what is selected or take them out: once a finger was held on one of them.
#[component]
pub fn CollectionSelection(
    #[prop(children)] face: RenderFn<CollectionSelectionHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let SelectionRoot {
        selecting,
        count,
        has_menu,
        select_all,
        done,
        ..
    } = SelectionRoot::of("CollectionSelection");
    view! {
        <Show value={selecting}>|| {
            let has_menu = create_memo(move || has_menu.call(()));
            let shown = face.call(CollectionSelectionHandle { count, has_menu, select_all, done });
            view! {
                <Selecting done>{shown}</Selecting>
            }
        }</Show>
    }
}

#[component]
fn Selecting(done: Callback<()>, children: NodeId) -> NodeId {
    on_back(true, move |gesture| {
        if gesture == BackGesture::Invoked {
            done.call(());
        }
    });
    children
}

/// A button opening the menu of what is selected, that of any one of several.
#[component]
pub fn CollectionSelectionMenuButton(
    #[prop(children)] face: Render<ButtonHandle, NodeId>,
) -> NodeId {
    let menu = SelectionRoot::of("CollectionSelectionMenuButton")
        .menu
        .expect("a `CollectionSelectionMenuButton` is placed where what is selected has a menu");
    view! {
        <MoreButton menu tab_stop=true face />
    }
}
