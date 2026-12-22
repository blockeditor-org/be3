use std::hash::Hash;

use crate::context_menu::MenuFace;
use crate::focus_ring::FocusRing;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::scroll::{Bleed, Scroll};
use crate::tokens::{Movement, Padding, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ItemMenu, PopupHandle, TileHandle, TileItem};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::ClipItem;

const TILE_PADDING: Space = Space::Xs;
const OUTLINE_WIDTH: Stroke = Stroke::Hairline;

/// What a tile's content is drawn from.
pub struct TileFace<K> {
    pub key: K,
    pub item: Memo<TileItem>,
    pub selected: Memo<bool>,
    pub focused: ReadSignal<bool>,
    pub hovered: ReadSignal<bool>,
}

/// Tiles that wrap into rows, a file manager's icons: the tree's sibling, with its props for
/// the same things (unstyled `TileGrid` has the keys). Each tile draws `content` on a
/// highlight that follows `selected` and the pointer, in a focus ring. It owns its `Scroll`,
/// with `padding` inside (by default enough for the rings of the tiles at its edges) and the
/// tree's `bleed`. `spacing`, between the tiles, is fixed when it is built. As the tree's
/// rows, `drag` gives what a tile lifts and `drops` what lands into a tile, which is outlined,
/// or among the tiles, which part for it.
#[component]
pub fn TileGrid<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<unstyled::TileGridApi<K>>,
    keys: Prop<Vec<K>>,
    item: Func<K, TileItem>,
    selected: Prop<Option<K>>,
    #[prop(default = Space::Sm)] spacing: Space,
    #[prop(default = Space::Xs)] padding: Prop<Space>,
    #[prop(default = Bleed::NONE)] bleed: Bleed,
    tile_test_id: Option<Func<K, String>>,
    menu: Option<Func<K, Option<ItemMenu>>>,
    drag: Option<unstyled::RowDrag<K>>,
    #[prop(default = Vec::new())] drops: Vec<unstyled::RowDrops<K>>,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_select: Callback<K>,
    on_open: Callback<K>,
    on_edit: Callback<K>,
    #[prop(children)] content: Option<RenderFn<TileFace<K>, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let content = content.expect("a tile grid requires a `content` builder");
    let spacing = spacing.px();
    view! {
        <Scroll bleed>
            <Frame padding={padding.map(Padding::all)}>
                <unstyled::TileGrid
                    api
                    keys
                    item
                    selected
                    spacing
                    tile_test_id
                    menu={menu.map(|menu| unstyled::ItemMenus::new(
                        RenderFn::new(|popup: PopupHandle| view! {
                            <MenuFace popup />
                        }),
                        menu,
                    ))}
                    parts={Movement::Settle.spring()}
                    drag
                    drops={drops.clone()}
                    pastes
                    on_paste={on_paste}
                    on_select={on_select}
                    on_open={on_open}
                    on_edit={on_edit}
                >|handle: TileHandle<K>| {
                    let TileHandle { key, item, selected, landing, focused, hovered, .. } = handle;
                    let fill = create_memo(move || match (selected.get(), hovered.get()) {
                        (true, _) => ColorRole::AccentSoft,
                        (false, true) => ColorRole::Hover,
                        (false, false) => ColorRole::None,
                    });
                    let border = create_memo(move || {
                        landing.get().then_some(Border::new(ColorRole::Accent).width(OUTLINE_WIDTH))
                    });
                    let face = content.call(TileFace { key, item, selected, focused, hovered });
                    view! {
                        <FocusRing focused={focused} radius=Radius::Md>
                            <Frame
                                padding={Padding::all(TILE_PADDING)}
                                radius=Radius::Md
                                fill={fill}
                                border={border}
                            >
                                {face}
                            </Frame>
                        </FocusRing>
                    }
                }</unstyled::TileGrid>
            </Frame>
        </Scroll>
    }
}
