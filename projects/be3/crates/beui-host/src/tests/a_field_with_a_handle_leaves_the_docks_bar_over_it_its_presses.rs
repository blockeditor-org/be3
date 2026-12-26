use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab};
use crate::reactive::*;
use crate::styled::{Button, Frame, Space, TextInput};

#[test]
fn a_field_with_a_handle_leaves_the_docks_bar_over_it_its_presses() {
    let _root = crate::reactive::RootScope::new();
    let layout = dock::DockingLayout::<u64>::new();
    let field = NodeRef::new();
    let pressed = create_signal(0_u32);
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=1u64>
                    <DockPane id="stage" bare=true>
                        <DockTab id=1u64 title="Stage">
                            <Frame padding=Space::Xl>
                                <TextInput @node_ref=&field value="Hello world" />
                            </Frame>
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=9u64
                        parent=1u64
                        placement={DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center)}
                    >
                        <Button
                            @test_id="in-bar"
                            label="Tool"
                            on_click={move || pressed.update(|pressed| *pressed += 1)}
                        />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let (field, tool) = (field.get(), harness.find("in-bar"));
    let at = harness.center(field);
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
    harness.settle();
    let input = harness.document().api::<unstyled::TextInputApi>(field);
    let (area, text) = (input.area(), input.text());
    assert_eq!(text_handles(&mut harness, area).len(), 1, "a handle shows");
    let document = harness.document();
    assert!(
        document.paint_order(text) < document.paint_order(tool),
        "the bar is drawn over the field"
    );

    let at = harness.center(tool);
    harness.click(at);
    assert_eq!(pressed.get_untracked(), 1, "and takes the press on it");
}
