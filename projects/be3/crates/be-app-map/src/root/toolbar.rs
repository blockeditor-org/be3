use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::dock::styled::{DockBarGrip, DockBarSurface};
use be_sdk_beui::beui::icons::{
    ICON_FILE_PLUS_CORNER, ICON_REFRESH_CW, ICON_SCAN, ICON_TRIANGLE_ALERT,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

use super::state::MapState;

#[component]
pub(crate) fn MapToolbar(state: MapState) -> NodeId {
    let error = state.last_error;
    let add = NodeRef::new();

    view! {
        <DockBarSurface label="Map" spacing=Space::Md @test_id={"map.toolbar"}>||
            <Frame @test_id={"map.toolbar.grip"}>
                <DockBarGrip />
            </Frame>
            <Button
                icon_only=true
                @node_ref={&add}
                glyph=ICON_FILE_PLUS_CORNER
                label="Add a point of interest at the centre of the view"
                @test_id={"map.add-point"}
                on_click={move || state.open_picker(None, add)}
            />
            <Button
                icon_only=true
                glyph=ICON_SCAN
                label="Zoom to the preview region"
                disabled={move || state.preview_region.with(Option::is_none)}
                @test_id={"map.zoom-region"}
                on_click={move || state.show_preview_region()}
            />
            <Button
                icon_only=true
                glyph=ICON_REFRESH_CW
                label="Reload tiles"
                @test_id={"map.reload"}
                on_click={move || state.reload_tiles()}
            />
            <Show value={error}>|reason: ReadSignal<String>|
                <Button
                    icon_only=true
                    label="Map error"
                    leading={view! {
                        <Text color=TextColor::Danger>
                            <Icon glyph=ICON_TRIANGLE_ALERT />
                        </Text>
                    }}
                    @test_id={"map.error"}
                >|_: PopupHandle|
                    <Text @test_id={"map.error.reason"}>{reason}</Text>
                </Button>
            </Show>
        </DockBarSurface>
    }
}
