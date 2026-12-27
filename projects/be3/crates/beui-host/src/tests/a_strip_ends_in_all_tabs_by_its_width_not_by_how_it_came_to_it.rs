use super::*;

/// A strip as wide as its tabs need shows no menu of them, also as its pane widened to it, with
/// the menu taking room, and a lone tab has none however narrow its pane.
#[test]
fn a_strip_ends_in_all_tabs_by_its_width_not_by_how_it_came_to_it() {
    let widths: Vec<f32> = (50..140).map(|step| step as f32 * 10.0).collect();
    let lists = |harness: &mut Harness, width: f32| {
        harness.resize(Vec2::new(width, 800.0));
        harness.settle();
        let id = harness.document().find_test_id("dock.tabs.all-tabs");
        id.is_some()
    };
    let dock = |tabs: u64| {
        let document = build_node(move || {
            let layout = dock::DockingLayout::<u64>::new();
            view! {
                <dock_host::styled::DockHost>
                    <dock::Docking layout>
                        <dock::DockPane id="tabs">
                            <ForEach value={(1..=tabs).collect::<Vec<u64>>()}>|id: u64|
                                <dock::DockTab id title={format!("Tab {id}")}>
                                    <Frame />
                                </dock::DockTab>
                            </ForEach>
                        </dock::DockPane>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        });
        Harness::sized(document, WIDE_VIEWPORT)
    };
    let _root = crate::reactive::RootScope::new();
    let mut many = dock(20);
    let narrowing: Vec<bool> = (widths.iter().rev())
        .map(|width| lists(&mut many, *width))
        .collect();
    let widening: Vec<bool> = (widths.iter())
        .map(|width| lists(&mut many, *width))
        .collect();
    assert!(
        narrowing.contains(&true) && narrowing.contains(&false),
        "{narrowing:?}"
    );
    assert!(
        narrowing.iter().rev().eq(&widening),
        "narrowing to the left: {narrowing:?}, widening: {widening:?}"
    );
    let mut lone = dock(1);
    assert!(!widths.iter().any(|width| lists(&mut lone, *width)));
}
