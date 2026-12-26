use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout, dock_menu};
use crate::reactive::*;
use crate::styled::TextInput;

const TAB: u64 = 1;

#[test]
fn a_pin_of_a_stacked_dock_bar_leaves_the_focus_in_the_text() {
    let _root = crate::reactive::RootScope::new();
    let ran = create_signal(0);
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=TAB>
                    <DockPane id="tabs">
                        <DockTab
                            id=TAB
                            title="Text"
                            content={move || {
                                let act = Action::new("bold", "Bold", move || ran.set(1))
                                    .pin(Pin::Icon)
                                    .detached();
                                dock_menu(create_memo(move || vec![MenuNode::action(&act)]));
                                view! {
                                    <TextInput @test_id="text" value="" label="Text" />
                                }
                            }}
                        />
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    harness.click(harness.center(harness.find("text")));
    let editing = harness.document().input().focused();
    assert!(editing.is_some(), "a press on the text focuses it");
    harness.click(harness.center(harness.find("dock.pin.bold")));
    harness.settle();
    assert_eq!(ran.get_untracked(), 1);
    assert_eq!(
        harness.document().input().focused(),
        editing,
        "a press on the pin leaves the keyboard in the text"
    );
}
