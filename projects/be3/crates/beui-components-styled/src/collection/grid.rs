use std::hash::Hash;

use super::{OUTLINE_WIDTH, RenameField, highlight, mute, part_id};
use crate::frame::{Frame, Radius};
use crate::list::List;
use crate::scroll::Scroll;
use crate::text::use_text_room;
use crate::tokens::{Length, Padding, Size, Space, TileSize};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{CollectionEntriesHandle, CollectionEntryHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Direction, Justify};

const TILE_SPACING: Space = Space::Sm;
const TILE_PADDING: Space = Space::Xs;
const RENAME_HEIGHT: Size = Size::Custom(Size::Row.px() - 2.0 * OUTLINE_WIDTH.px());

/// The [`Collection`](super::Collection) it is placed in as tiles in rows that wrap, a file
/// manager's icons: the face of unstyled's `CollectionGrid`, which says how they are walked. A tile
/// is `size` large and shows its `leading` as a picture, with its `content` beneath, on a highlight.
/// It owns its `Scroll`, with `padding` inside (by default enough for the focus rings of the tiles
/// at its edges). What is `above` the tiles scrolls away with them.
#[component]
pub fn CollectionGrid<K>(
    keys: Prop<Vec<K>>,
    #[prop(default = None)] container: Prop<Option<K>>,
    size: Prop<TileSize>,
    #[prop(default = Space::Xs)] padding: Prop<Space>,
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
            <Frame padding={padding.map(Padding::all)}>
                <List spacing=Space::None>
                    {above.map(|above| above.call())}
                    <unstyled::CollectionGrid keys container>|tiles: CollectionEntriesHandle<K>|
                        <List direction=Direction::Horizontal wrap=true spacing=TILE_SPACING>
                            <ForEach value={tiles.keys} handle={tiles.entries}>|key: K|
                                <unstyled::CollectionEntry
                                    entry_key={key}
                                >|handle: CollectionEntryHandle<K>| {
                                    let named = create_memo(move || handle.key.with(|key| entry_test_id.call(key.clone())));
                                    view! {
                                        <Tile handle named size leading content />
                                    }
                                }</unstyled::CollectionEntry>
                            </ForEach>
                        </List>
                    </unstyled::CollectionGrid>
                </List>
            </Frame>
        </Scroll>
    }
}

#[component]
fn Tile<K>(
    handle: CollectionEntryHandle<K>,
    named: Memo<String>,
    size: Memo<TileSize>,
    leading: RenderFn<CollectionEntryHandle<K>, Children<ListItem>>,
    content: RenderFn<CollectionEntryHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + 'static,
{
    mute(&handle);
    let (focused, editing) = (handle.focused, handle.editing);
    let (fill, border) = highlight(&handle);
    let width = use_text_room(create_memo(move || size.get().width()));
    let height = use_text_room(create_memo(move || size.get().height()));
    let picture = use_text_room(create_memo(move || size.get().picture()));
    let leading = leading.call(handle);
    view! {
        <unstyled::CollectionEntryArea>
            <Frame
                @test_id={part_id(named, "row")}
                padding={Padding::all(TILE_PADDING)}
                radius=Radius::Group
                fill={fill}
                border={border}
                focus={focused}
            >
                <Frame width height>
                    <List align=Align::Center justify=Justify::Center spacing=Space::Xs>
                        <Frame width={picture} height={picture} align=Align2::CENTER>
                            <List spacing=Space::None>{leading}</List>
                        </Frame>
                        <Show value={editing} fallback={move || content.call(handle)}>
                            <Frame width=Length::FILL>
                                <RenameField
                                    @test_id={part_id(named, "rename")}
                                    height={use_text_room(RENAME_HEIGHT)}
                                    padding=Space::Xs
                                />
                            </Frame>
                        </Show>
                    </List>
                </Frame>
            </Frame>
        </unstyled::CollectionEntryArea>
    }
}
