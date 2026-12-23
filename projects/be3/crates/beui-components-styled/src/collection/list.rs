use std::hash::Hash;

use super::groups::Header;
use super::{RenameField, highlight, part_id};
use crate::Length;
use crate::frame::{Frame, Radius};
use crate::list::List;
use crate::row::{RowLabel, RowSize};
use crate::text::TextColor;
use crate::tokens::{Padding, Size, Space};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{CollectionEntriesHandle, CollectionEntryHandle};
use beui_view::primitives::VirtualList;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Direction};

/// The [`Collection`](super::Collection) it is placed in as rows down a column: the face of
/// unstyled's `CollectionList`, which says how they are walked. A row is `size` large and shows its
/// `leading`, boxed as large as a row's icon, and its `content`, or without one its item's label
/// over its description. It has no `Scroll` of its own: it goes among other things in one. Given an
/// `item_size`, about how tall a row is, it builds only the rows in view, for a list too long to
/// build whole.
#[component]
pub fn CollectionList<K>(
    keys: Prop<Vec<K>>,
    #[prop(default = RowSize::Compact)] size: RowSize,
    #[prop(default = Space::None)] spacing: Prop<Space>,
    item_size: Option<f32>,
    entry_test_id: Option<Func<K, String>>,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    #[prop(children)] content: Option<RenderFn<CollectionEntryHandle<K>, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let entry_test_id = entry_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    let spacing = create_memo(move || spacing.get());
    // A row of a `VirtualList` has the space beneath it as its own.
    let margin = item_size.map(|_| spacing);
    view! {
        <unstyled::CollectionList keys>|rows: CollectionEntriesHandle<K>| {
            let row = RenderFn::new(move |key: Prop<K>| view! {
                <Row key entry_test_id size margin leading content />
            });
            view! {
                <Rows rows spacing item_size row />
            }
        }</unstyled::CollectionList>
    }
}

/// The rows of an arrangement down a column, `row` for each: all of them, `spacing` apart, or with an
/// `item_size`, which is about how tall one is, those in view.
#[component]
pub(super) fn Rows<K>(
    rows: CollectionEntriesHandle<K>,
    spacing: Prop<Space>,
    item_size: Option<f32>,
    row: RenderFn<Prop<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let CollectionEntriesHandle {
        keys,
        entries,
        virtual_list,
        room,
    } = rows;
    let shown = match item_size {
        None => view! {
            <List spacing>
                <ForEach value={keys} handle={entries}>|key: K| {
                    row.call(Prop::Static(key))
                }</ForEach>
            </List>
        },
        Some(item_size) => view! {
            <VirtualList
                @node_ref=&virtual_list
                value={keys}
                handle={entries}
                item_size
                overscan=item_size
            >|key: ReadSignal<K>| {
                row.call(key.into_prop())
            }</VirtualList>
        },
    };
    view! {
        <List spacing=Space::None>
            <Show value={room}>|room: ReadSignal<f32>|
                <Frame height={move || Length::Size(Size::Custom(room.get()))} />
            </Show>
            {shown}
        </List>
    }
}

#[component]
pub(super) fn Row<K>(
    key: Prop<K>,
    entry_test_id: Func<K, String>,
    size: RowSize,
    /// The space beneath the row that is its own, if any.
    #[prop(default = None)]
    margin: Option<Memo<Space>>,
    /// What an expandable item is drawn as.
    header: Option<RenderFn<CollectionEntryHandle<K>, NodeId>>,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    content: Option<RenderFn<CollectionEntryHandle<K>, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let named = key.clone().map(move |key| entry_test_id.call(key));
    view! {
        <unstyled::CollectionEntry
            entry_key={key}
            @test_id={named}
        >|handle: CollectionEntryHandle<K>| {
            if let Some(header) = header
                && handle.item.with_untracked(|item| item.expandable)
            {
                return view! {
                    <Header handle header />
                };
            }
            let renaming = part_id(&entry_test_id.call(handle.key.clone()), "rename");
            let face = view! {
                <EntryFace handle renaming size leading content />
            };
            match margin {
                None => face,
                Some(margin) => view! {
                    <Frame padding={move || Padding::ZERO.bottom(margin.get())}>{face}</Frame>
                },
            }
        }</unstyled::CollectionEntry>
    }
}

#[component]
fn EntryFace<K>(
    handle: CollectionEntryHandle<K>,
    renaming: String,
    size: RowSize,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    content: Option<RenderFn<CollectionEntryHandle<K>, NodeId>>,
) -> NodeId
where
    K: Clone + 'static,
{
    let (focused, editing) = (handle.focused, handle.editing);
    let (fill, border) = highlight(&handle);
    let renaming = store(renaming);
    let leading = leading.map(|leading| leading.call(handle.clone()).into_run());
    view! {
        <unstyled::CollectionEntryArea>
            <Frame
                height={size.height()}
                padding={size.padding()}
                radius=Radius::Md
                fill={fill}
                border={border}
                focus={focused}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing={size.spacing()}>
                    {leading.map(|leading| {
                        let shown = leading.clone();
                        view! {
                            <Show value={move || !shown.is_empty()}>|| {
                                let leading = Children::from(leading.clone());
                                view! {
                                    <Frame width={size.leading()}>
                                        <List spacing=Space::None align=Align::Center>
                                            {leading}
                                        </List>
                                    </Frame>
                                }
                            }</Show>
                        }
                    })}
                    <ListItem grow=1.0>
                        <Show
                            value={editing}
                            fallback={move || match content {
                                Some(content) => content.call(handle.clone()),
                                None => {
                                    let item = handle.item;
                                    let color = create_memo(|| TextColor::Default);
                                    view! {
                                        <RowLabel
                                            size
                                            label={move || item.with(|item| item.label.clone())}
                                            detail={move || item.with(|item| item.description.clone())}
                                            color
                                        />
                                    }
                                }
                            }}
                        >
                            <RenameField
                                @test_id={renaming.with(String::clone)}
                                height=Size::Row
                                padding=Space::Xs
                            />
                        </Show>
                    </ListItem>
                </List>
            </Frame>
        </unstyled::CollectionEntryArea>
    }
}
