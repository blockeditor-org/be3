use beui_components_styled::frame::{Border, ColorRole, Frame, Radius};
use beui_components_styled::row::RowSize;
use beui_components_styled::text::{Icon, Text, TextColor};
use beui_components_styled::tokens::{Size, Space};
use beui_components_styled::{
    Collection, CollectionEntryHandle, CollectionItem, CollectionList, CollectionOpen,
};
use beui_dock::TabId;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::TextAlign;

use crate::unstyled::DockSwitchHandle;

const PANEL_WIDTH: Size = Size::Dialog;
const PANEL_PADDING: Space = Space::Sm;
const ROW_SPACING: Space = Space::Xs2;

#[component]
pub(crate) fn DockSwitchPanel(handle: DockSwitchHandle) -> NodeId {
    let DockSwitchHandle {
        tabs,
        chosen,
        test_key,
        title,
        icon,
        pick,
    } = handle;
    view! {
        <Frame
            width=PANEL_WIDTH
            radius=Radius::Lg
            fill=ColorRole::Surface
            border={Border::DEFAULT}
            padding=PANEL_PADDING
        >
            <Collection
                label="Recent tabs"
                item={move |tab: TabId| CollectionItem {
                    label: title.call(tab),
                    ..CollectionItem::default()
                }}
                current={chosen}
                on_open={move |CollectionOpen { key: tab, .. }: CollectionOpen<TabId>| pick.call(tab)}
            >||
                <CollectionList
                    keys={tabs}
                    size=RowSize::Large
                    spacing=ROW_SPACING
                    entry_test_id={move |tab: TabId| format!("dock.switch.{}", test_key.call(tab))}
                    leading={move |row: CollectionEntryHandle<TabId>| {
                        let glyph = create_memo(move || icon.call(row.key));
                        let some = create_memo(move || glyph.with(Option::is_some));
                        let shown = view! {
                            <Show value={some}>
                                <Text color=TextColor::Accent align=TextAlign::Center>
                                    <Icon glyph={glyph} />
                                </Text>
                            </Show>
                        };
                        Children::from(shown)
                    }}
                />
            </Collection>
        </Frame>
    }
}
