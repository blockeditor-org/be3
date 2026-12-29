use super::*;
use crate::dock::{DockOpensIn, DockPane, DockTab, DockingLayout};
use crate::reactive::*;

/// Another document is asked for beside the one shown, by a row of the switcher and by a swipe past
/// the last, but by none to the side of the first, nor on a tab that takes none.
#[test]
fn a_stacked_dock_asks_for_a_document_to_add_from_its_switcher_and_past_the_last() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let added = create_signal(Vec::new());
    let open = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={layout} focus=10u64>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="Files">
                            <Frame />
                        </DockTab>
                        <DockTab
                            id=10u64
                            title="First"
                            on_add={move || added.update(|added| added.push(10))}
                        >
                            <Frame />
                        </DockTab>
                        <ForEach value={open}>|id: u64|
                            <DockTab
                                id
                                title="Last"
                                opens_in={Some(DockOpensIn::After(dock::DockId::of(&10u64)))}
                                on_add={move || added.update(|added| added.push(11))}
                            >
                                <Frame />
                            </DockTab>
                        </ForEach>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, PHONE_VIEWPORT);
    harness.settle();
    let swipe = |harness: &mut Harness, by: f32| {
        let titles = harness.document().find_test_ids("dock.switch");
        let from = harness.center(*titles.last().expect("the bar has a title"));
        harness.touch(TouchPhase::Start, from);
        let mut at = from;
        for _ in 0..4 {
            at += vec2(by / 4.0, 0.0);
            harness.touch(TouchPhase::Move, at);
        }
        harness.touch(TouchPhase::End, at);
        harness.settle();
    };
    open.set(vec![11u64]);
    layout.show(&11);
    harness.settle();
    swipe(&mut harness, -120.0);
    assert_eq!(added.get_untracked(), [11], "past the last");
    swipe(&mut harness, 120.0);
    swipe(&mut harness, 120.0);
    assert_eq!(added.get_untracked(), [11], "not before the first");

    harness.click(harness.center(harness.find("dock.switch")));
    harness.settle();
    harness.click(harness.center(harness.find("dock.switcher.add")));
    harness.settle();
    assert_eq!(added.get_untracked(), [11, 10], "beside the one shown");

    layout.show(&1);
    harness.settle();
    swipe(&mut harness, -120.0);
    harness.click(harness.center(harness.find("dock.switch")));
    harness.settle();
    assert!(
        harness
            .document()
            .find_test_id("dock.switcher.add")
            .is_none()
    );
    assert_eq!(added.get_untracked(), [11, 10], "the files take none");
}
