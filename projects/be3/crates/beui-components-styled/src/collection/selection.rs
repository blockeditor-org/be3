use super::MenuButtonFace;
use crate::border::Separator;
use crate::button::Button;
use crate::frame::{ColorRole, Frame};
use crate::list::List;
use crate::text::Text;
use crate::theme::{Density, provide_density};
use crate::tokens::{Padding, Space};
use crate::toolbar::Toolbar;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ButtonHandle, CollectionSelectionHandle, ToolbarRoom};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Overflow;
use beui_view::types::icons::ICON_X;

const PADDING: Padding = Padding::symmetric(Space::Md, Space::Xs);

/// How many items a finger selected, and what to do with them.
#[component]
pub(super) fn SelectionBar(selection: CollectionSelectionHandle) -> NodeId {
    // It is there for fingers, whatever the device.
    provide_density(create_memo(|| Density::Comfortable));
    let CollectionSelectionHandle {
        count,
        has_menu,
        select_all,
        done,
    } = selection;
    let said = create_memo(move || format!("{} selected", count.get()));
    view! {
        <List spacing=Space::None>
            <Separator />
            <Frame fill=ColorRole::Surface padding=PADDING>
                <Toolbar label="Selection" room=ToolbarRoom::Phone spacing=Space::Md>||
                    <Button
                        icon_only=true
                        glyph=ICON_X
                        label="Stop selecting"
                        @test_id="collection.selection.done"
                        on_click={done}
                    />
                    <ListItem grow=1.0>
                        <Text overflow=Overflow::Ellipsis @test_id="collection.selection.count">
                            {said}
                        </Text>
                    </ListItem>
                    <Button
                        label="Select all"
                        @test_id="collection.selection.all"
                        on_click={select_all}
                    />
                    <Show value={has_menu}>
                        <unstyled::CollectionSelectionMenuButton
                            @test_id="collection.selection.menu"
                        >|handle: ButtonHandle|
                            <MenuButtonFace handle />
                        </unstyled::CollectionSelectionMenuButton>
                    </Show>
                </Toolbar>
            </Frame>
        </List>
    }
}
