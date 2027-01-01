use crate::place::Place;
use std::hash::Hash;

use super::groups::Header;
use super::{RenameField, highlight, mute, part_id};
use crate::Length;
use crate::frame::{ColorRole, Frame, Radius};
use crate::list::List;
use crate::row::{RowLabel, RowSize};
use crate::text::{TextColor, use_text_room};
use crate::tokens::{Padding, Size, Space};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{CollectionEntriesHandle, CollectionEntryHandle};
use beui_view::primitives::VirtualList;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Direction};

/// The [`Collection`](super::Collection) it is placed in as rows along `direction`, down a column
/// or side by side: the face of unstyled's `CollectionList`, which says how they are walked. A row
/// is as tall as an [`ActionRow`](crate::action_row::ActionRow) and shows its `leading`, boxed as
/// large as a row's icon, and its `content`, or without one its item's label over its description.
/// It has no `Scroll` of its own: it goes among other things in one. Given an `item_size`, about how
/// long a row is along `direction` with a mouse and text of the usual size, it builds only the rows
/// in view, for a list too long to build whole. As `cards` each row lies on a fill of its own, and the
/// current one is filled as a selected one is.
#[component]
pub fn CollectionList<K>(
    keys: Prop<Vec<K>>,
    #[prop(default = Direction::Vertical)] direction: Prop<Direction>,
    #[prop(default = Space::None)] spacing: Prop<Space>,
    item_size: Option<f32>,
    #[prop(default = false)] cards: bool,
    entry_test_id: Option<Func<K, String>>,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    #[prop(children)] content: Option<RenderFn<CollectionEntryHandle<K>, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let entry_test_id = entry_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    let direction = direction.memo();
    let spacing = spacing.memo();
    let size = RowSize::here();
    let about = item_size.map(|length| {
        let tall = RowSize::about(size, length);
        create_memo(move || match direction.get() {
            Direction::Vertical => tall.get(),
            Direction::Horizontal => length,
        })
    });
    // A row of a `VirtualList` has the space after it as its own.
    let margin = item_size.map(|_| {
        create_memo(move || match direction.get() {
            Direction::Vertical => Padding::ZERO.bottom(spacing.get()),
            Direction::Horizontal => Padding::ZERO.right(spacing.get()),
        })
    });
    view! {
        <unstyled::CollectionList keys direction={direction}>|rows: CollectionEntriesHandle<K>| {
            let row = RenderFn::new(move |key: Prop<K>| view! {
                <Row key entry_test_id size={size} margin cards leading content />
            });
            view! {
                <Rows
                    rows
                    direction={direction}
                    spacing
                    item_size={about.map(IntoProp::into_prop)}
                    row
                />
            }
        }</unstyled::CollectionList>
    }
}

/// The rows of an arrangement along `direction`, `row` for each: all of them, `spacing` apart, or
/// with an `item_size`, which is about how long one is, those in view.
#[component]
pub(super) fn Rows<K>(
    rows: CollectionEntriesHandle<K>,
    #[prop(default = create_memo(|| Direction::Vertical))] direction: Memo<Direction>,
    spacing: Prop<Space>,
    item_size: Option<Prop<f32>>,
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
    // Rows of a column are as wide as it, and those beside each other as tall as each is.
    let align = create_memo(move || match direction.get() {
        Direction::Vertical => Align::Stretch,
        Direction::Horizontal => Align::Start,
    });
    let shown = match item_size {
        None => view! {
            <List direction={direction} align={align} spacing>
                <ForEach value={keys} handle={entries}>|key: K| {
                    row.call(Prop::Static(key))
                }</ForEach>
            </List>
        },
        Some(item_size) => view! {
            <VirtualList
                direction={direction}
                @node_ref=&virtual_list
                value={keys}
                handle={entries}
                item_size={item_size.clone()}
                overscan={item_size}
            >|key: ReadSignal<K>| {
                row.call(key.into_prop())
            }</VirtualList>
        },
    };
    view! {
        <List direction={direction} spacing=Space::None>
            <Show value={room}>|room: ReadSignal<f32>| {
                let along = move |way| match direction.get() == way {
                    true => Length::Size(Size::Custom(room.get())),
                    false => Length::INTRINSIC,
                };
                view! {
                    <Frame
                        width={move || along(Direction::Horizontal)}
                        height={move || along(Direction::Vertical)}
                    />
                }
            }</Show>
            {shown}
        </List>
    }
}

#[component]
pub(super) fn Row<K>(
    key: Prop<K>,
    entry_test_id: Func<K, String>,
    size: Prop<RowSize>,
    /// The space after the row that is its own, if any.
    #[prop(default = None)]
    margin: Option<Memo<Padding>>,
    #[prop(default = false)] cards: bool,
    /// What a heading is drawn as.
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
                && handle.item.with_untracked(|item| item.heading)
            {
                return view! {
                    <Header handle header />
                };
            }
            let named = create_memo(move || handle.key.with(|key| entry_test_id.call(key.clone())));
            let renaming = part_id(named, "rename");
            let face = view! {
                <EntryFace handle renaming size cards leading content />
            };
            match margin {
                None => face,
                Some(margin) => view! {
                    <Frame padding={margin}>{face}</Frame>
                },
            }
        }</unstyled::CollectionEntry>
    }
}

#[component]
fn EntryFace<K>(
    handle: CollectionEntryHandle<K>,
    renaming: Memo<String>,
    size: Prop<RowSize>,
    cards: bool,
    leading: Option<RenderFn<CollectionEntryHandle<K>, Children<ListItem>>>,
    content: Option<RenderFn<CollectionEntryHandle<K>, NodeId>>,
) -> NodeId
where
    K: Clone + 'static,
{
    Place::Row.provide();
    mute(&handle);
    let (focused, editing) = (handle.focused, handle.editing);
    let (fill, border) = highlight(&handle);
    let fill = create_memo(move || match (cards, fill.get()) {
        (true, ColorRole::None) => ColorRole::Control,
        (true, ColorRole::Control) => ColorRole::Picked,
        (_, fill) => fill,
    });
    let size = size.memo();
    let leads = RowSize::leading(size);
    let leading = leading.map(|leading| leading.call(handle).into_run());
    view! {
        <unstyled::CollectionEntryArea>
            <Frame
                height={move || size.get().height()}
                padding={move || size.get().padding()}
                radius=Radius::Row
                fill={fill}
                border={border}
                focus={focused}
            >
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing={move || size.get().spacing()}
                >
                    {leading.map(|leading| {
                        let shown = leading.clone();
                        view! {
                            <Show value={move || !shown.is_empty()}>|| {
                                let leading = Children::from(leading.clone());
                                view! {
                                    <Frame width={leads}>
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
                                Some(content) => content.call(handle),
                                None => {
                                    let item = handle.item;
                                    let color = create_memo(move || match item.with(|item| item.disabled) {
                                        true => TextColor::Muted,
                                        false => TextColor::Default,
                                    });
                                    view! {
                                        <RowLabel
                                            size={size}
                                            label={move || item.with(|item| item.label.clone())}
                                            detail={move || item.with(|item| item.description.clone())}
                                            color
                                        />
                                    }
                                }
                            }}
                        >
                            <RenameField
                                @test_id={renaming}
                                height={use_text_room(Size::Row)}
                                padding=Space::Xs
                            />
                        </Show>
                    </ListItem>
                </List>
            </Frame>
        </unstyled::CollectionEntryArea>
    }
}
