use super::*;
use crate::unstyled::Window;
use beui::WindowHandle;

#[test]
fn a_press_beside_the_owner_of_a_window_that_blocks_it_reaches_what_is_there() {
    let _root = crate::reactive::RootScope::new();
    let owner = NodeRef::new();
    let owned = create_signal(None::<NodeId>);
    let owner_pressed = create_signal(0_u32);
    let beside_pressed = create_signal(0_u32);
    let dismissed = create_signal(0_u32);
    let document = build_node(move || {
        let press = beui::styled::Press::new()
            .on_press(move |_: PointerPress| owner_pressed.update(|n| *n += 1));
        let press_2 = beui::styled::Press::new()
            .on_press(move |_: PointerPress| beside_pressed.update(|n| *n += 1));
        view! {
            <List spacing=0.0>
                <Interactive
                    @node_ref=&owner
                    presses={press.presses()}
                    on_pointer={press.on_pointer()}
                >
                    <Frame width=200.0 height=100.0 />
                </Interactive>
                <Interactive presses={press_2.presses()} on_pointer={press_2.on_pointer()}>
                    <Frame width=200.0 height=100.0 />
                </Interactive>
                <Window
                    size={vec2(80.0, 40.0)}
                    own_window=false
                    owner={owned}
                    blocks=true
                    at={pos2(300.0, 300.0)}
                    on_dismiss={move |_: Dismiss| dismissed.update(|n| *n += 1)}
                >|_: WindowHandle|
                    <Frame />
                </Window>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    owned.set(Some(owner.get()));
    harness.frame(Vec::new());
    harness.frame(Vec::new());

    harness.click(pos2(50.0, 150.0));
    harness.frame(Vec::new());
    assert_eq!(
        beside_pressed.get_untracked(),
        1,
        "a window that blocks its owner leaves what is beside the owner live"
    );
    assert_eq!(
        dismissed.get_untracked(),
        0,
        "and a press there asks it nothing"
    );

    harness.click(pos2(50.0, 50.0));
    harness.frame(Vec::new());
    assert_eq!(owner_pressed.get_untracked(), 0, "its owner is shut out");
    assert_eq!(
        dismissed.get_untracked(),
        1,
        "and a press on it asks the window to close"
    );
}
