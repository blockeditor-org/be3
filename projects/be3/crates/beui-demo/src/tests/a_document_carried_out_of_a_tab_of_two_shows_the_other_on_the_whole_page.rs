use super::*;
use beui::dock::{DockGroup, DockPane, DockSplit, DockTab, Docking, DockingLayout};
use beui::dock_host::styled::DockHost;
use beui_host::native::testing::Target;

/// Notes and Budget share a tab, each in a pane. Budget is carried over the page of Files, beside it.
#[test]
fn a_document_carried_out_of_a_tab_of_two_shows_the_other_on_the_whole_page() {
    let document = build(|| {
        let layout = DockingLayout::<u64>::new();
        view! {
            <Root>
                <DockHost>
                    <Docking layout>
                        <DockSplit id="split">
                            <DockPane id="left">
                                <DockTab id=1u64 title="Files">
                                    <Frame padding=Space::Lg>
                                        <Text>"The page of files"</Text>
                                    </Frame>
                                </DockTab>
                            </DockPane>
                            <DockPane id="right">
                                <DockGroup id="both">
                                    <DockSplit id="beside">
                                        <DockPane id="notes">
                                            <DockTab id=2u64 title="Notes">
                                                <Frame padding=Space::Lg>
                                                    <Text>"The page of notes"</Text>
                                                </Frame>
                                            </DockTab>
                                        </DockPane>
                                        <DockPane id="budget">
                                            <DockTab id=3u64 title="Budget">
                                                <Frame padding=Space::Lg>
                                                    <Text>"The page of budget"</Text>
                                                </Frame>
                                            </DockTab>
                                        </DockPane>
                                    </DockSplit>
                                </DockGroup>
                            </DockPane>
                        </DockSplit>
                    </Docking>
                </DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(900.0, 600.0));
    test.settle();
    test.down("dock.tab.3", beui::PointerButton::Primary);
    test.frame(vec![Input::PointerMoved(pos2(220.0, 560.0))]);
    test.settle();
    test.hover(Target::point(pos2(221.0, 560.0)));
    test.settle();
    test.snapshot("a_document_carried_out_of_a_tab_of_two_shows_the_other_on_the_whole_page");
}
