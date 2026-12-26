use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId};
use be_lib_window_system::display::Displays;
use be_lib_window_system::platform::{PlatformHandle, Surface};
use be_lib_window_system::window::WindowSize;

/// A program handed two displays opens a window on the second: the window opens there at that
/// display's size and scale, drawn to a surface of its own, while the main window keeps the
/// first's.
#[test]
fn a_window_placed_on_a_second_display_opens_there_at_its_size_and_scale() {
    let _root = crate::reactive::RootScope::new();
    let first = WindowSize {
        size: vec2(400.0, 300.0),
        scale: 1.0,
    };
    let second = WindowSize {
        size: vec2(320.0, 200.0),
        scale: 2.0,
    };
    let placement =
        Displays::new(be_lib_window_dummy::side_by_side(&[first, second])).placement("headless-1");
    let window = WindowId::next();
    let document = build_node(move || {
        view! {
            <Window
                id={window}
                size={vec2(100.0, 100.0)}
                placement={placement.clone()}
            >|_: WindowHandle|
                <Text>"On the second display"</Text>
            </Window>
        }
    });
    let mut stepped = Stepped::on_displays(context(), Showing(document), &[first, second]);
    stepped.frame(Vec::new());
    let output = stepped.frame(Vec::new());

    let main = output.main();
    assert_eq!((main.size, main.pixels_per_point), (first.size, 1.0));
    let placed = output.window(window).expect("the placed window draws");
    assert_eq!(
        (placed.size, placed.pixels_per_point),
        (second.size, 2.0),
        "it takes the second display's size and scale"
    );
    let simulation = stepped.simulation().expect("the window is simulated");
    let surfaces = [WindowId::MAIN, window].map(|id| match simulation.surface(id) {
        Some(Surface::Offscreen { width, height }) => Some((width, height)),
        _ => None,
    });
    assert_eq!(
        surfaces,
        [Some((400, 300)), Some((640, 400))],
        "each window has a surface of its own, at its display's pixels"
    );
}
