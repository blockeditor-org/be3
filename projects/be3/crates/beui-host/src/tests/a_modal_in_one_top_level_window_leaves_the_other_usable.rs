use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::reactive::*;
use crate::top_level_placement;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId, WindowPlacement};
use be_lib_window_system::window::WindowSize;

/// A dialog that blocks its window blocks that one alone: the program's other window beside it
/// takes presses as before.
#[test]
fn a_modal_in_one_top_level_window_leaves_the_other_usable() {
    let _root = RootScope::new();
    let window = WindowId::next();
    let presses = create_signal((0, 0));
    let document = build_node(move || {
        let top_level = top_level_placement();
        view! {
            <List spacing=0.0>
                <crate::unstyled::Button
                    @test_id="main"
                    on_click={move || presses.update(|presses| presses.0 += 1)}
                >|_: crate::unstyled::ButtonHandle|
                    <Frame width={100.0} height={100.0} />
                </crate::unstyled::Button>
                <Window
                    id={window}
                    size={vec2(10.0, 10.0)}
                    placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
                >|_: WindowHandle|
                    <List spacing=0.0>
                        <crate::unstyled::Button
                            @test_id="blocked"
                            on_click={move || presses.update(|presses| presses.1 += 1)}
                        >|_: crate::unstyled::ButtonHandle|
                            <Frame width={100.0} height={100.0} />
                        </crate::unstyled::Button>
                        <Window size={vec2(40.0, 40.0)} blocks=true at={pos2(200.0, 120.0)}>
                            |_: WindowHandle|
                            <Frame width={40.0} height={40.0} />
                        </Window>
                    </List>
                </Window>
            </List>
        }
    });
    let mut stepped = Stepped::with_top_levels(
        context(),
        Showing(document),
        WindowSize {
            size: vec2(300.0, 200.0),
            scale: 1.0,
        },
    );
    stepped.click("blocked");
    assert_eq!(presses.get_untracked(), (0, 0), "the dialog blocks its window");
    stepped.simulate(|system, app| system.focus(app, WindowId::MAIN));
    stepped.click("main");
    assert_eq!(presses.get_untracked(), (1, 0), "and no other");
}
