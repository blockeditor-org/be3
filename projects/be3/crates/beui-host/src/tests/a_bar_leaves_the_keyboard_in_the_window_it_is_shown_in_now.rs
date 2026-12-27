use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId};

#[test]
fn a_bar_leaves_the_keyboard_in_the_window_it_is_shown_in_now() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let shown_in = create_signal(None);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Frame height=60.0 />
                <Window id={window} size={vec2(300.0, 200.0)}>|_: WindowHandle|
                    <Frame height=60.0 />
                </Window>
                <Overlay
                    anchor={OverlayAnchor::Point(pos2(10.0, 10.0))}
                    shown_in={shown_in}
                    open=true
                >||
                    <Interactive @test_id="bar" press_focus=false>
                        <Frame width=80.0 height=20.0 />
                    </Interactive>
                </Overlay>
            </List>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    let mut kept_in = || {
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        let bar = harness.rect(harness.find("bar"));
        let keeps = |window| harness.document().press_keeps_focus(window) == vec![bar];
        (keeps(WindowId::MAIN), keeps(window))
    };
    assert_eq!(kept_in(), (true, false));
    shown_in.set(Some(window));
    assert_eq!(kept_in(), (false, true));
    shown_in.set(None);
    assert_eq!(kept_in(), (true, false));
}
