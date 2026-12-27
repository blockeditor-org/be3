use super::*;
use crate::dock::{DockId, DockOpensIn, DockPane, DockTab, DockingLayout};
use crate::reactive::*;
use crate::styled::TextInput;

const FIRST: u64 = 1;
const SECOND: u64 = 2;

#[test]
fn a_swipe_on_a_stacked_docks_title_leaves_the_focus_in_the_text_until_it_rests() {
    let _root = crate::reactive::RootScope::new();
    let linked = create_signal(false);
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FIRST>
                    <DockPane id="tabs">
                        <DockTab id=FIRST title="First">
                            <TextInput @test_id="text" value="" label="Text" />
                        </DockTab>
                        <Show value={linked}>
                            <DockTab
                                id=SECOND
                                title="Second"
                                opens_in={DockOpensIn::After(DockId::of(&FIRST))}
                            >
                                <Frame @test_id="second" />
                            </DockTab>
                        </Show>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    linked.set(true);
    harness.settle();
    layout.show(&FIRST);
    harness.settle();
    harness.click(harness.center(harness.find("text")));
    let editing = harness.document().input().focused();
    assert!(editing.is_some(), "a press on the text focuses it");

    let title = harness.center(harness.find("dock.switch"));
    let drag = |harness: &mut Harness, steps: &[f32]| {
        harness.touch(TouchPhase::Start, title);
        let mut at = title;
        for step in steps {
            at.x += step;
            harness.touch(TouchPhase::Move, at);
            assert_eq!(harness.document().input().focused(), editing);
        }
        harness.touch(TouchPhase::End, at);
        assert_eq!(harness.document().input().focused(), editing);
    };
    drag(&mut harness, &[-40.0, -40.0, 40.0, 40.0]);
    harness.settle();
    assert_eq!(harness.document().input().focused(), editing, "turned back");

    drag(&mut harness, &[-40.0, -40.0, -40.0, -40.0]);
    harness.settle();
    assert!(harness.document().find_test_id("second").is_some());
    assert_ne!(harness.document().input().focused(), editing);
}
