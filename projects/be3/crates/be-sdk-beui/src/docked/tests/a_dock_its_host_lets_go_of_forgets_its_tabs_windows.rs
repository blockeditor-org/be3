use super::*;

#[test]
fn a_dock_its_host_lets_go_of_forgets_its_tabs_windows() {
    let tabs = DockedTabs::default();
    let window = tabs.window_id(4);
    tabs.heard_hosted(ViewId::MAIN, None);
    assert_eq!(
        tabs.window_id(4),
        window,
        "a dock not hosted yet keeps its tabs' windows"
    );

    tabs.heard_hosted(ViewId::MAIN, Some(vec![TabId::new(4)]));
    assert_eq!(
        tabs.window_id(4),
        window,
        "a tab the dock holds keeps its window"
    );
    let other = tabs.window_id(5);
    tabs.heard_hosted(ViewId::MAIN, Some(vec![TabId::new(4)]));
    assert_ne!(
        tabs.window_id(5),
        other,
        "a tab that left the dock lets its window go"
    );

    tabs.heard_hosted(ViewId::MAIN, None);
    assert_ne!(
        tabs.window_id(4),
        window,
        "a dock its host lets go of holds no tab: each tab's window goes"
    );
}
