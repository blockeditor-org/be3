use super::*;
use crate::dock::TabId;
use crate::dock_host::unstyled::DockApi;

#[test]
fn a_windows_only_tab_carried_home_through_a_panes_edge_shows_in_the_bar() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = dock_of(3);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    let tab =
        |harness: &Harness, title: &str| harness.center(dock_tab(harness.document(), dock, title));
    let first = tab(&harness, "Tab 1");
    let middle = pos2(WIDE_VIEWPORT.x / 2.0, WIDE_VIEWPORT.y / 2.0);
    drag_with(&mut harness, first, middle, Modifiers::ALT);
    harness.frames_to_settle();

    let (carried, onto) = (tab(&harness, "Tab 1"), tab(&harness, "Tab 2"));
    let corners = [
        carried,
        carried + vec2(0.0, 60.0),
        pos2(middle.x, 200.0),
        onto,
    ];
    harness.down(carried, PointerButton::Primary);
    for ends in corners.windows(2) {
        for step in 1..=30 {
            harness.hover(ends[0] + (ends[1] - ends[0]) * (step as f32 / 30.0));
        }
    }
    harness.up(onto, PointerButton::Primary);
    harness.frames_to_settle();

    let state = harness.document().api::<DockApi>(dock).state();
    assert!(state.windows().is_empty(), "its window goes");
    assert!(state.surface_tabs(state.main()).contains(&TabId::new(1)));
    let shown = harness.rect(dock_tab(harness.document(), dock, "Tab 1"));
    assert!(shown.width() > 20.0, "the tab shows in the bar: {shown:?}");
}
