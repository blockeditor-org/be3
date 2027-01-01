use std::hash::Hash;

use super::{CollectionEntryMenuButton, RenameField, highlight, mute, part_id};
use crate::card;
use crate::frame::{ColorRole, Frame};
use crate::list::List;
use crate::scroll::Scroll;
use crate::text::use_text_room;
use crate::tokens::{Length, Padding, Size, Space, TileSize};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{CollectionEntriesHandle, CollectionEntryHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Direction, Vec2};

const TILE_SPACING: Space = Space::Lg;
const FOOT_PADDING: Padding = Padding {
    left: Space::Lg,
    top: Space::Sm,
    right: Space::Xs,
    bottom: Space::Sm,
};

/// The [`Collection`](super::Collection) it is placed in as cards in rows that wrap, a file
/// manager's pictures: the face of unstyled's `CollectionGrid`, which says how they are walked. A
/// card shows its `leading` as a picture from side to side, and beneath it its `content` and the
/// button for its menu, if it has one. As many lie in a row as have the room that their `size`
/// wants, and they share it.
/// It owns its `Scroll`, with `padding` inside (by default enough for the focus rings of the cards
/// at its edges). What is `above` the cards scrolls away with them.
#[component]
pub fn CollectionGrid<K>(
    keys: Prop<Vec<K>>,
    #[prop(default = None)] container: Prop<Option<K>>,
    size: Prop<TileSize>,
    #[prop(default = Padding::all(Space::Xs))] padding: Prop<Padding>,
    entry_test_id: Option<Func<K, String>>,
    above: Option<BuildFn<NodeId>>,
    leading: RenderFn<CollectionEntryHandle<K>, Children<ListItem>>,
    #[prop(children)] content: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let entry_test_id = entry_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    let size = size.memo();
    view! {
        <Scroll>
            <Frame padding>
                <List spacing=Space::None>
                    {above.map(|above| above.call())}
                    <unstyled::CollectionGrid keys container>|tiles: CollectionEntriesHandle<K>|
                        <unstyled::Container>|room: ReadSignal<Vec2>| {
                            let width = card_width(size, room);
                            view! {
                                <List
                                    direction=Direction::Horizontal
                                    wrap=true
                                    spacing=TILE_SPACING
                                >
                                    <ForEach value={tiles.keys} handle={tiles.entries}>|key: K|
                                        <unstyled::CollectionEntry
                                            entry_key={key}
                                        >|handle: CollectionEntryHandle<K>| {
                                            let named = create_memo(move || handle.key.with(|key| entry_test_id.call(key.clone())));
                                            view! {
                                                <Tile handle named size width leading content />
                                            }
                                        }</unstyled::CollectionEntry>
                                    </ForEach>
                                </List>
                            }
                        }</unstyled::Container>
                    </unstyled::CollectionGrid>
                </List>
            </Frame>
        </Scroll>
    }
}

/// How wide each card is for a row of them to fill `room`.
fn card_width(size: Memo<TileSize>, room: ReadSignal<Vec2>) -> Memo<Size> {
    let wanted = use_text_room(create_memo(move || size.get().width()));
    let least = use_text_room(create_memo(move || size.get().least_width()));
    create_memo(move || {
        let (room, gap) = (room.get().x, TILE_SPACING.px());
        let fit = |width: Size| ((room + gap) / (width.px() + gap)).floor();
        // Two beside each other rather than one alone, where they have to be narrower for that.
        let across = fit(wanted.get()).max(fit(least.get()).min(2.0));
        match across >= 1.0 {
            // Whole, or what rounding adds to them would wrap the last.
            true => Size::Custom(((room + gap) / across - gap).floor().max(0.0)),
            false => least.get(),
        }
    })
}

#[component]
fn Tile<K>(
    handle: CollectionEntryHandle<K>,
    named: Memo<String>,
    size: Memo<TileSize>,
    width: Memo<Size>,
    leading: RenderFn<CollectionEntryHandle<K>, Children<ListItem>>,
    content: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + 'static,
{
    mute(&handle);
    let (focused, editing, has_menu) = (handle.focused, handle.editing, handle.has_menu);
    let (fill, landing) = highlight(&handle);
    let fill = create_memo(move || match fill.get() {
        ColorRole::None => ColorRole::Surface,
        fill => fill,
    });
    let border = create_memo(move || Some(landing.get().unwrap_or(card::BORDER)));
    let height = create_memo(move || size.get().picture());
    view! {
        <Frame
            @test_id={part_id(named, "row")}
            width
            radius=card::RADIUS
            fill
            border
            focus={focused}
            clip=true
        >
            <unstyled::CollectionEntryArea>
                <List spacing=Space::None>
                    <Frame height fill=ColorRole::Control>
                        <List spacing=Space::None>{leading.call(handle)}</List>
                    </Frame>
                    <Frame padding=FOOT_PADDING>
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=Space::Xs
                        >
                            <ListItem grow=1.0>
                                <Show value={editing} fallback={move || content.call(handle)}>
                                    <Frame width=Length::FILL>
                                        <RenameField
                                            @test_id={part_id(named, "rename")}
                                            height={use_text_room(Size::Row)}
                                            padding=Space::Xs
                                        />
                                    </Frame>
                                </Show>
                            </ListItem>
                            {has_menu.then(|| view! {
                                <CollectionEntryMenuButton @test_id={part_id(named, "more")} />
                            })}
                        </List>
                    </Frame>
                </List>
            </unstyled::CollectionEntryArea>
        </Frame>
    }
}
