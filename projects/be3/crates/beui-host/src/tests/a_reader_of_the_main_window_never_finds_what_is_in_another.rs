use super::phone::{Phone, found};
use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::reactive::*;
use crate::top_level_placement;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId, WindowPlacement};
use be_lib_window_system::app::{AccessibilityRequest, App};

/// A screen reader that listened to the main window before another opened finds only what is in it,
/// while the other opens, stands and closes.
#[test]
fn a_reader_of_the_main_window_never_finds_what_is_in_another() {
    let _root = RootScope::new();
    let open = create_signal(false);
    let document = build_node(move || {
        let top_level = top_level_placement();
        view! {
            <List spacing=0.0>
                <Text>"In the main window"</Text>
                <Show value={open}>
                    <Window
                        size={vec2(10.0, 10.0)}
                        placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
                    >|_: WindowHandle|
                        <Text>"In the other"</Text>
                    </Window>
                </Show>
            </List>
        }
    });
    let phone = Phone::default();
    let trees = phone.trees;
    let size = vec2(300.0, 200.0);
    let mut stepped = Stepped::on(context(), Showing(document), size, phone);
    let listened = AccessibilityRequest::InitialTree;
    App::accessibility(stepped.runner(), WindowId::MAIN, listened);
    for opens in [false, true, false] {
        open.set(opens);
        for _ in 0..3 {
            stepped.frame(Vec::new());
            assert_eq!(found(trees, WindowId::MAIN), ["In the main window"]);
        }
    }
}
