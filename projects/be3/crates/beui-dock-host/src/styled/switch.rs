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
use beui_view::types::{Overflow, TextAlign};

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
        hidden,
        pick,
    } = handle;
    let named = title.clone();
    let shade = {
        let hidden = hidden.clone();
        Func::new(
            move |(tab, shown): (TabId, TextColor)| match hidden.call(tab) {
                true => TextColor::Muted,
                false => shown,
            },
        )
    };
    let glyph_shade = shade.clone();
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
                    description: match hidden.call(tab) {
                        true => "Hidden".to_owned(),
                        false => String::new(),
                    },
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
                        let shade = glyph_shade.clone();
                        let color = create_memo(move || shade.call((row.key, TextColor::Accent)));
                        let shown = view! {
                            <Show value={some}>
                                <Text color={color} align=TextAlign::Center>
                                    <Icon glyph={glyph} />
                                </Text>
                            </Show>
                        };
                        Children::from(shown)
                    }}
                >|row: CollectionEntryHandle<TabId>| {
                    let (named, shade) = (named.clone(), shade.clone());
                    let label = create_memo(move || named.call(row.key));
                    let color = create_memo(move || shade.call((row.key, TextColor::Default)));
                    view! {
                        <Text color={color} align=TextAlign::Start overflow=Overflow::Ellipsis>
                            {label}
                        </Text>
                    }
                }</CollectionList>
            </Collection>
        </Frame>
    }
}
