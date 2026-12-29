use super::*;
use beui::Rect;
use beui::dock::{
    DockGroup, DockPane, DockSplit, DockTab, DockWindow, DockWindowOpening, Docking, DockingLayout,
};
use beui::dock_host::styled::DockHost;
use beui_host::native::testing::Target;

/// The tab in the window holds Notes and Budget side by side, and is all there is in it. Carried off its
/// row, the window goes along with both pages in it, and over the page of Files they are seen there.
#[test]
fn a_window_of_one_tab_of_two_documents_shows_both_as_it_is_carried() {
    let at = Rect::from_min_size(pos2(360.0, 200.0), Vec2::new(420.0, 300.0));
    let document = build(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <Root>
                <DockHost>
                    <Docking layout>
                        <DockPane id="main">
                            <DockTab id=1u64 title="Files">
                                <Frame padding=Space::Lg>
                                    <Text>"The page of files"</Text>
                                </Frame>
                            </DockTab>
                        </DockPane>
                        <DockWindow id="window" opens={DockWindowOpening::At(at)}>
                            <DockPane id="tabs">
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
                        </DockWindow>
                    </Docking>
                </DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(900.0, 600.0));
    test.settle();
    let tab = at.min + Vec2::new(70.0, 16.0);
    test.down(Target::point(tab), beui::PointerButton::Primary);
    let over = |test: &mut DocumentTest, held: beui::Modifiers, to: Pos2, name: &str| {
        test.frame(vec![Input::Modifiers(held), Input::PointerMoved(to)]);
        test.settle();
        test.frame(vec![Input::PointerMoved(to + Vec2::new(1.0, 0.0))]);
        test.settle();
        test.snapshot(name);
    };
    over(
        &mut test,
        beui::Modifiers::ALT,
        pos2(300.0, 320.0),
        "a_window_of_one_tab_of_two_documents_shows_both_as_it_is_carried",
    );
    over(
        &mut test,
        beui::Modifiers::NONE,
        pos2(150.0, 330.0),
        "a_tab_of_two_documents_carried_onto_a_page_is_seen_in_it",
    );
}
