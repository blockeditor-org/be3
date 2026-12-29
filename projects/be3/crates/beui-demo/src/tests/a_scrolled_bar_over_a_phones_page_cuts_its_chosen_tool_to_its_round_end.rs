use super::*;
use beui::dock::styled::{DockBarGrip, DockBarSurface};
use beui::dock::{
    DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab, Docking, DockingLayout,
};
use beui::dock_host::styled::DockHost;
use beui::icons::ICON_X;
use beui::primitives::Frame;
use beui::reactive::*;
use beui::styled::ToggleButton;

const STAGE: u64 = 1;
const TOOLS: usize = 16;

/// The bar holds more tools than its page is wide: whichever of them shows at its end ends as it
/// does, though it isn't the last.
#[test]
fn a_scrolled_bar_over_a_phones_page_cuts_its_chosen_tool_to_its_round_end() {
    let size = Vec2::new(390.0, 300.0);
    let document = build(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <DockHost>
                <Docking layout focus=STAGE>
                    <DockPane id="stage">
                        <DockTab id=STAGE title="Stage">
                            <Frame />
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=9_u64
                        parent=STAGE
                        placement={DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center)}
                    >
                        <DockBarSurface label="Tools" @test_id="bar">||
                            <DockBarGrip />
                            <ForEach value={(0..TOOLS).collect::<Vec<_>>()}>|tool: usize|
                                <ToggleButton
                                    icon_only=true
                                    glyph=ICON_X
                                    label={format!("Tool {tool}")}
                                    pressed={create_signal(true)}
                                    @test_id={format!("tool.{tool}")}
                                />
                            </ForEach>
                        </DockBarSurface>
                    </DockBar>
                </Docking>
            </DockHost>
        }
    });
    let mut test = DocumentTest::new(document, size);
    pointed_at(&mut test, size);
    test.settle();
    let bar = test.rect_of("bar");
    test.scroll(bar.center(), Vec2::new(100.0, 0.0));
    test.settle();
    assert_eq!(test.rect_of("bar"), bar);
    let first = test.rect_of("tool.0");
    assert!(first.min.x < bar.min.x, "it scrolled: {first:?} in {bar:?}");
    test.snapshot("a_scrolled_bar_over_a_phones_page_cuts_its_chosen_tool_to_its_round_end");
}
