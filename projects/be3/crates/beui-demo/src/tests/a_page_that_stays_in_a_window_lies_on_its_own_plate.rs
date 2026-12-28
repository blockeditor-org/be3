use super::*;
use beui::dock::{
    self, DockPane, DockTab, DockWindow, DockWindowOpening, DockingLayout, dock_opening,
};
use beui::{Rect, dock_host};
use std::cell::Cell;
use std::rc::Rc;

#[component]
fn Opening() -> NodeId {
    dock_opening(create_memo(|| true));
    view! {
        <Text>"What opens, and is covered"</Text>
    }
}

/// While the next tab opens the page before it stays over that one, on a plate as large and of the
/// same corners, so that nothing of what opens shows.
#[test]
fn a_page_that_stays_in_a_window_lies_on_its_own_plate() {
    let built = Rc::new(Cell::new(None));
    let handle = Rc::clone(&built);
    let at = Rect::from_min_size(pos2(80.0, 60.0), Vec2::new(420.0, 300.0));
    let document = build(move || {
        let layout = DockingLayout::<u64>::new();
        handle.set(Some(layout));
        view! {
            <Root>
                <dock_host::styled::DockHost>
                    <dock::Docking layout>
                        <DockPane id="main">
                            <DockTab id=1u64 title="Main">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockWindow id="window" opens={DockWindowOpening::At(at)}>
                            <DockPane id="tabs">
                                <DockTab id=2u64 title="Before">
                                    <Frame padding=Space::Lg>
                                        <List spacing=Space::Md>
                                            <Text>"The page that stays"</Text>
                                            <Text>"on its own plate"</Text>
                                        </List>
                                    </Frame>
                                </DockTab>
                                <DockTab id=3u64 title="After">
                                    <Opening />
                                </DockTab>
                            </DockPane>
                        </DockWindow>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(900.0, 600.0));
    test.settle();
    let layout = built.get().expect("the dock was built");
    layout.show(&3);
    test.frame(Vec::new());
    test.snapshot("a_page_that_stays_in_a_window_lies_on_its_own_plate");
}
