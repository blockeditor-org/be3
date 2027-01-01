use std::rc::Rc;

use super::drawn_surfaces::{Surfaces, recorded};
use super::*;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId};
use be_lib_window_dummy::{Simulation, side_by_side};
use be_lib_window_system::display::Displays;
use be_lib_window_system::window::WindowSize;

/// On a platform with two displays, each window draws to a surface of its own at its display's
/// pixels, and a change in one redraws only that one.
#[test]
fn a_window_placed_on_a_second_display_is_drawn_to_its_own_surface() {
    let _root = crate::reactive::RootScope::new();
    let first = WindowSize {
        size: vec2(40.0, 30.0),
        scale: 1.0,
    };
    let second = WindowSize {
        size: vec2(32.0, 20.0),
        scale: 2.0,
    };
    let displays = Displays::new(side_by_side(&[first, second]));
    let placement = displays.placement("headless-1");
    let color = create_signal(Color32::from_rgb(255, 0, 0));
    let document = build_node(move || {
        view! {
            <Frame fill={Color32::from_rgb(0, 0, 255)} width={40.0} height={30.0}>
                <Window
                    id={WindowId::next()}
                    size={vec2(32.0, 20.0)}
                    placement={placement.clone()}
                >|_: WindowHandle|
                    <Frame fill={color} width={32.0} height={20.0} />
                </Window>
            </Frame>
        }
    });
    let surfaces = Surfaces::default();
    let mut app = recorded(document, &surfaces);
    let mut platform = Simulation::new(first, None, app.windows()[0].reports.clone());
    platform.show_displays(displays);
    platform.wake_with(Waker::new(|| {}));
    app.resumed(&mut platform).expect("the renderer loads");

    let mut frame = || {
        app.frame(&mut platform);
        platform.place(&mut *app);
        app.present();
    };
    frame();
    assert_eq!(surfaces.borrow().len(), 1, "the second window is not open");
    frame();
    frame();
    let (main, other) = {
        let surfaces = surfaces.borrow();
        assert_eq!(surfaces.len(), 2, "each window has one surface");
        (Rc::clone(&surfaces[0]), Rc::clone(&surfaces[1]))
    };
    assert_eq!(
        (main.borrow().size, main.borrow().middle),
        ((40, 30), [0, 0, 255])
    );
    assert_eq!(
        (other.borrow().size, other.borrow().middle),
        ((64, 40), [255, 0, 0]),
        "the second window is drawn at its display's pixels"
    );

    color.set(Color32::from_rgb(0, 255, 0));
    frame();
    assert_eq!(other.borrow().middle, [0, 255, 0]);
    assert_eq!(
        (
            main.borrow().changed.last().copied(),
            other.borrow().changed.last().copied()
        ),
        (Some(false), Some(true)),
        "only the window that changed is redrawn"
    );
}
