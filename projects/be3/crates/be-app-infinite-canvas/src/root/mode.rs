use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::dock::styled::{DockBarGrip, DockBarSurface};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

use super::actions::CanvasActions;

pub(crate) const MODE: &str = "mode";

#[component]
pub(crate) fn ModeBar(open: Memo<bool>) -> NodeId {
    let actions = use_context::<CanvasActions>().expect("the canvas provides its actions");
    let content = Render::new(move |()| {
        let actions = actions.clone();
        view! {
            <DockBarSurface label="Mode" @test_id={"infinite-canvas.mode"}>||
                <Frame @test_id={"infinite-canvas.mode.grip"}>
                    <DockBarGrip />
                </Frame>
                <ToggleButton
                    icon_only=true
                    action={actions.prototyping}
                    @test_id={"infinite-canvas.mode.prototyping"}
                />
                <ToggleButton
                    icon_only=true
                    action={actions.vector}
                    @test_id={"infinite-canvas.mode.vector"}
                />
                <ToggleButton
                    icon_only=true
                    action={actions.raster_profile}
                    @test_id={"infinite-canvas.mode.raster"}
                />
            </DockBarSurface>
        }
    })
    .once();
    view! {
        <List spacing=Space::None>
            <KeepAlive>
                <Show value={open}>
                    <Kept>{content.call(())}</Kept>
                </Show>
            </KeepAlive>
        </List>
    }
}
