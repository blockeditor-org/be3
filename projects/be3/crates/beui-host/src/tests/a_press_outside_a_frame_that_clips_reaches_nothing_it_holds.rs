use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// Nor is what it cuts off reported as cut off by mistake.
#[test]
fn a_press_outside_a_frame_that_clips_reaches_nothing_it_holds() {
    let _root = crate::reactive::RootScope::new();
    let pressed = create_signal(0);
    let document = build_node(move || {
        let press = crate::styled::Press::new()
            .on_click(move || pressed.update(|pressed| *pressed += 1));
        view! {
            <List direction=Direction::Vertical align=Align::Start spacing=0.0>
                <Frame clip=true radius=10.0 width=40.0 height=40.0>
                    <List direction=Direction::Horizontal align=Align::Start spacing=0.0>
                        <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                            <Frame width=100.0 height=40.0 />
                        </Interactive>
                    </List>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    harness.click(pos2(20.0, 20.0));
    assert_eq!(pressed.get_untracked(), 1);
    harness.click(pos2(60.0, 20.0));
    assert_eq!(pressed.get_untracked(), 1, "it shows nothing there");
    assert!(harness.document().overflows().is_empty());
}
