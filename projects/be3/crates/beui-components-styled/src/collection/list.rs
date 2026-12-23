use std::hash::Hash;

use super::{RenameField, highlight, part_id};
use crate::frame::{Frame, Radius};
use crate::list::List;
use crate::row::{RowLabel, RowSize};
use crate::text::TextColor;
use crate::tokens::{Size, Space};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{CollectionEntriesHandle, CollectionEntryHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Direction};

/// The [`Collection`](super::Collection) it is placed in as rows down a column: the face of
/// unstyled's `CollectionList`, which says how they are walked. A row is `size` large and shows its
/// `leading`, boxed as large as a row's icon, and its `content`, or without one its item's label
/// over its description. It has no `Scroll` of its own: it goes among other things in one.
#[component]
pub fn CollectionList<K>(
    keys: Prop<Vec<K>>,
    #[prop(default = RowSize::Compact)] size: RowSize,
    #[prop(default = Space::None)] spacing: Prop<Space>,
    entry_test_id: Option<Func<K, String>>,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    #[prop(children)] content: Option<RenderFn<CollectionEntryHandle<K>, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let entry_test_id = entry_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    view! {
        <unstyled::CollectionList keys>|rows: CollectionEntriesHandle<K>|
            <List spacing>
                <ForEach value={rows.keys} handle={rows.entries}>|key: K|
                    <Row key={key} entry_test_id size leading content />
                </ForEach>
            </List>
        </unstyled::CollectionList>
    }
}

#[component]
fn Row<K>(
    key: K,
    entry_test_id: Func<K, String>,
    size: RowSize,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    content: Option<RenderFn<CollectionEntryHandle<K>, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let named = entry_test_id.call(key.clone());
    let renaming = part_id(&named, "rename");
    view! {
        <unstyled::CollectionEntry
            entry_key={key}
            @test_id={named}
        >|handle: CollectionEntryHandle<K>|
            <EntryFace handle renaming size leading content />
        </unstyled::CollectionEntry>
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
