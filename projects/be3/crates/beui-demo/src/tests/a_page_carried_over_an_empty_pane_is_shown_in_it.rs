use super::*;
use beui::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout};
use beui::dock_host::styled::DockHost;
use beui_host::native::testing::Target;

#[test]
fn a_page_carried_over_an_empty_pane_is_shown_in_it() {
    let document = build(|| {
        let layout = DockingLayout::<u64>::new();
        view! {
            <Root>
                <DockHost>
                    <Docking layout>
                        <DockSplit id="split">
                            <DockPane id="left">
                                <DockTab id=1u64 title="Notes">
                                    <Text>"Notes"</Text>
                                </DockTab>
                                <DockTab id=2u64 title="Budget">
                                    <Text>"Budget"</Text>
                                </DockTab>
                            </DockPane>
                            <DockPane
                                id="right"
                                hide_empty_bar=true
                                empty={|| view! {
                                    <Text>"Open a file from the list to see it here"</Text>
                                }}
                            />
                        </DockSplit>
                    </Docking>
                </DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(900.0, 600.0));
    test.settle();
    test.down("dock.tab.2", beui::PointerButton::Primary);
    test.frame(vec![Input::PointerMoved(pos2(600.0, 220.0))]);
    test.settle();
    test.hover(Target::point(pos2(601.0, 220.0)));
    test.settle();
    test.snapshot("docking_into_an_empty_pane");
}
