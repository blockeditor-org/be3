use crate::border::Separator;
use crate::button::{Button, ButtonFace};
use crate::frame::{ColorRole, Frame};
use crate::list::List;
use crate::text::Text;
use crate::tokens::{Padding, Space};
use crate::toolbar::Toolbar;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{ButtonHandle, CollectionSelectionHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Overflow;
use beui_view::types::icons::{ICON_ELLIPSIS, ICON_X};

const PADDING: Padding = Padding::horizontal(Space::Md);

/// How many items a finger selected, and what to do with them.
#[component]
pub(super) fn SelectionBar(selection: CollectionSelectionHandle) -> NodeId {
    let CollectionSelectionHandle {
        said,
        has_menu,
        select_all,
        done,
    } = selection;
    let more = create_memo(|| Some(ICON_ELLIPSIS));
    view! {
        <List spacing=Space::None>
            <Separator />
            <Frame fill=ColorRole::Surface padding=PADDING>
                <Toolbar label="Selection" spacing=Space::Md>||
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
                            <ButtonFace handle={ButtonHandle { glyph: more, ..handle }} />
                        </unstyled::CollectionSelectionMenuButton>
                    </Show>
                </Toolbar>
            </Frame>
        </List>
    }
}
