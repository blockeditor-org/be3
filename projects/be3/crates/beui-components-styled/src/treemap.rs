use crate::place::{AtPlace, Place};
use crate::state_shade::StateShade;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{TreemapHandle, TreemapItem, TreemapTileHandle, TreemapTileKey};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_CORNER_LEFT_UP;
use beui_view::types::{Align, Direction, Overflow, TextAlign};
use std::hash::Hash;

use crate::button::Button;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::text::{Text, TextColor, TextSize, use_text_room};
use crate::tokens::{Length, Size, Space, Stroke};

const SPACING: Space = Space::Sm;
/// Around each tile, so neighbours stand twice this apart.
const TILE_MARGIN: Space = Space::Custom(1.0);
const TILE_PADDING: Space = Space::Xs;
const LABEL_WIDTH: Size = Size::Xl;
const LABEL_HEIGHT: Size = Size::Md;
const DETAIL_HEIGHT: Size = Size::Xl;

/// A treemap with a bar above it: a button back out, the level's name, and the
/// name and size of the tile pointed at or focused. Tiles that open are tinted
/// apart from those that do not, and show their name, then their size, where
/// they fit. Give it its room: it fills what it is given.
#[component]
pub fn Treemap<K>(
    items: Prop<Vec<TreemapItem<K>>>,
    path: Binding<Vec<TreemapItem<K>>>,
    /// Says a size in words.
    format: Func<u64, String>,
    /// The name of the top level.
    #[prop(default = String::new())]
    label: Prop<String>,
    #[prop(default = String::from("treemap.tile"))] tile_test_id: String,
    #[prop(default = String::from("treemap.up"))] up_test_id: String,
) -> NodeId
where
    K: Clone + Eq + Hash + std::fmt::Display + 'static,
{
    let top = label.clone();
    view! {
        <unstyled::Treemap
            items
            path
            describe=format
            label
            tile_test_id
            tile={move |handle: TreemapTileHandle<K>| view! {
                <TreemapTileFace handle format />
            }}
        >|handle: TreemapHandle<K>| {
            let TreemapHandle { tiles, path, up, shown, total, .. } = handle;
            let top = top.clone();
            let at_top = create_memo(move || path.with(Vec::is_empty));
            let level = create_memo(move || {
                path.with(|path| path.last().map(|item| item.label.clone()))
                    .unwrap_or_else(|| top.get())
            });
            let caption = create_memo(move || match shown.get() {
                Some(tile) => format!("{} · {}", tile.label, format.call(tile.size)),
                None => format.call(total.get()),
            });
            view! {
                <List spacing=SPACING>
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        <AtPlace place=Place::Row>||
                            <Button
                                @test_id={up_test_id.clone()}
                                label="Up"
                                glyph=ICON_CORNER_LEFT_UP
                                icon_only=true
                                disabled={at_top}
                                on_click={up}
                            />
                        </AtPlace>
                        <ListItem shrink=1.0>
                            <Text size=TextSize::Small overflow=Overflow::Ellipsis>{level}</Text>
                        </ListItem>
                        <ListItem grow=1.0 shrink=1.0>
                            <Text
                                size=TextSize::Small
                                color=TextColor::Muted
                                align={Some(TextAlign::End)}
                                overflow=Overflow::Ellipsis
                            >
                                {caption}
                            </Text>
                        </ListItem>
                    </List>
                    <ListItem grow=1.0>{tiles}</ListItem>
                </List>
            }
        }</unstyled::Treemap>
    }
}

#[component]
fn TreemapTileFace<K>(handle: TreemapTileHandle<K>, format: Func<u64, String>) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let TreemapTileHandle {
        tile,
        size,
        focused,
        hovered,
        active,
    } = handle;
    let opens = create_memo(move || tile.with(|tile| tile.opens));
    let rest = create_memo(move || tile.with(|tile| tile.key == TreemapTileKey::Rest));
    let fill =
        create_memo(
            move || match (opens.get(), rest.get(), active.get() || hovered.get()) {
                (_, true, false) => ColorRole::Shade,
                (_, true, true) => ColorRole::State(StateShade::Hover),
                (true, _, false) => ColorRole::AccentSoft,
                (false, _, false) => ColorRole::Control,
                (_, _, true) => ColorRole::State(StateShade::Hover),
            },
        );
    let border = move || {
        Border::new(ColorRole::Border).width(match opens.get() {
            true => Stroke::Focus,
            false => Stroke::Hairline,
        })
    };
    let [label_width, label_height, detail_height] =
        [LABEL_WIDTH, LABEL_HEIGHT, DETAIL_HEIGHT].map(use_text_room);
    let holds = |room: f32, least: Memo<Size>| room >= least.get().px() + 2.0 * TILE_MARGIN.px();
    let labelled = create_memo(move || {
        size.get()
            .is_some_and(|size| holds(size.x, label_width) && holds(size.y, label_height))
    });
    let detailed = create_memo(move || {
        labelled.get() && size.get().is_some_and(|size| holds(size.y, detail_height))
    });
    let label = create_memo(move || tile.with(|tile| tile.label.clone()));
    let detail = create_memo(move || format.call(tile.with(|tile| tile.size)));
    view! {
        <Frame width=Length::FILL height=Length::FILL padding=TILE_MARGIN>
            <Frame
                width=Length::FILL
                height=Length::FILL
                fill
                border
                focus={focused}
                radius=Radius::Inner
                padding=TILE_PADDING
            >
                <List spacing=Space::None>
                    <Show value={labelled}>
                        <Text size=TextSize::Small overflow=Overflow::Ellipsis>{label}</Text>
                    </Show>
                    <Show value={detailed}>
                        <Text
                            size=TextSize::Small
                            color=TextColor::Muted
                            overflow=Overflow::Ellipsis
                        >
                            {detail}
                        </Text>
                    </Show>
                </List>
            </Frame>
        </Frame>
    }
}
