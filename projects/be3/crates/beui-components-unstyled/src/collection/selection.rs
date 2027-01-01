use std::hash::Hash;

use super::CollectionRoot;
use super::entry::MoreButton;
use crate::button::ButtonHandle;
use crate::layer_stack::on_back;
use crate::menu::MenuItem;
use crate::roving::{ItemContextMenu, ItemMenu};
use crate::status::Status;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::BackGesture;
use beui_view::types::icons::ICON_SQUARE_CHECK;

/// What the parts of a `Collection` say of what a finger is selecting, whatever its keys are.
#[derive(Clone, Copy)]
pub(super) struct SelectionRoot {
    selecting: ReadSignal<bool>,
    said: Memo<String>,
    /// Scrolls to the entry last selected.
    reveal: Callback<()>,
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
            said: create_memo(move || format!("{} selected", root.picked.with(Vec::len))),
            reveal: Callback::new(move |()| {
                let last = root.range.get_untracked().map(|range| range.to);
                if let Some((arranged, last)) = root.arranged.get_untracked().zip(last) {
                    arranged.reveal(&last);
                }
            }),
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
            done: Callback::new(move |()| root.selecting.set(false)),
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
    /// How many items are selected, in words, which a screen reader is told as they change.
    pub said: Memo<String>,
    /// Whether what is selected has a menu, for a [`CollectionSelectionMenuButton`].
    pub has_menu: Memo<bool>,
    pub select_all: Callback<()>,
    /// Ends it, as Escape and back do, with what is selected left so.
    pub done: Callback<()>,
}

/// Says what is selected, and what to do with it, while taps put the items of the `Collection` it is
/// placed in into what is selected or take them out: once a finger was held on one of them.
#[component]
pub fn CollectionSelection(
    #[prop(children)] face: RenderFn<CollectionSelectionHandle, NodeId>,
) -> NodeId {
    let SelectionRoot {
        selecting,
        said,
        reveal,
        has_menu,
        select_all,
        done,
        ..
    } = SelectionRoot::of("CollectionSelection");
    view! {
        <List spacing=0.0>
            <Status
                said={move || match selecting.get() {
                    true => said.get(),
                    false => String::new(),
                }}
            />
            <Show value={selecting}>|| {
                let has_menu = create_memo(move || has_menu.call(()));
                let shown = face.call(CollectionSelectionHandle { said, has_menu, select_all, done });
                view! {
                    <Selecting done reveal>{shown}</Selecting>
                }
            }</Show>
        </List>
    }
}

#[component]
fn Selecting(done: Callback<()>, reveal: Callback<()>, children: NodeId) -> NodeId {
    on_back(true, move |gesture| {
        if gesture == BackGesture::Invoked {
            done.call(());
        }
    });
    // What it is laid out beside gives way to it, which may leave the entry held out of view.
    let measured = measure(children);
    let placed = create_memo(move || measured.with(Option::is_some));
    create_effect(move || {
        if placed.get() {
            untrack(|| reveal.call(()));
        }
    });
    children
}

/// The items of an entry's `menu`, after one that starts selecting, which a finger does by holding
/// the entry: a pen is never held still as a finger is, and a screen reader holds nothing. Not where
/// there are keys to hold Ctrl on.
#[component]
pub(super) fn SelectingItems(
    selecting: Signal<bool>,
    select: Callback<()>,
    menu: ItemMenu,
) -> Children<MenuItem> {
    let offered = !untrack(keys_at_hand) && !selecting.get_untracked();
    view! {
        {offered.then(|| view! {
            <MenuItem
                label="Select"
                glyph=ICON_SQUARE_CHECK
                @test_id="collection.select"
                on_click={select}
            />
        })}
        {menu.build()}
    }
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
