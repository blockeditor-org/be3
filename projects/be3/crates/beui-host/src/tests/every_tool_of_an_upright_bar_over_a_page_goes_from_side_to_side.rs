use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};
use dock::styled::{DockBarGrip, DockBarSurface};

/// One with a name makes the bar wider, and the icons beside it as wide. A chosen one that can't be
/// used now still says that it is chosen.
#[test]
fn every_tool_of_an_upright_bar_over_a_page_goes_from_side_to_side() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <Frame />
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=9
                        parent=FILES
                        placement={DockBarPlacement::Over(DockEdge::Left, DockAlign::Center)}
                    >
                        <DockBarSurface label="Tools" @test_id="bar">||
                            <Frame @test_id="grip">
                                <DockBarGrip />
                            </Frame>
                            <styled::ToggleButton
                                @test_id="chosen"
                                icon_only=true
                                glyph={crate::icons::ICON_X}
                                label="Chosen"
                                pressed={create_signal(true)}
                                disabled=true
                            />
                            <styled::Button @test_id="named" label="As large as it is" />
                        </DockBarSurface>
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_hosted_effect(crate::WindowId::MAIN, Some(be_lib_glass_look::NAME));
    harness.frame(Vec::new());
    harness.settle();
    let rect = |name: &str| harness.rect(harness.find(name));
    let bar = rect("bar");
    assert!(bar.width() > 60.0, "{bar:?} is as wide as the name");
    for tool in ["grip", "chosen", "named"] {
        let tool = rect(tool);
        assert_eq!((tool.min.x, tool.max.x), (bar.min.x, bar.max.x), "{tool:?}");
    }
    let panes = harness.document().effect_panes(crate::WindowId::MAIN);
    let chosen = rect("chosen");
    assert!(panes.iter().any(|(.., pane)| pane.rect == chosen));
}
