use std::rc::Rc;

use super::drawn_surfaces::{Surfaces, recorded};
use super::*;
use crate::top_level_placement;
use crate::unstyled::Window;
use crate::{WindowHandle, WindowId, WindowPlacement};
use be_lib_window_dummy::Simulation;
use be_lib_window_system::app::App;
use be_lib_window_system::window::WindowSize;

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];

fn color([red, green, blue]: [u8; 3]) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

/// Where the platform opens top-level windows, each of two draws to a surface of its own. One that
/// is covered lets go of it and is drawn no more, the main one as any other, while the other draws
/// on; shown again, it shows what it is by then.
#[test]
fn a_covered_window_lets_go_of_its_surface_and_the_others_draw_on() {
    let _root = crate::reactive::RootScope::new();
    let size = WindowSize {
        size: vec2(40.0, 30.0),
        scale: 1.0,
    };
    let window = WindowId::next();
    let main_color = create_signal(color(BLUE));
    let other_color = create_signal(color(RED));
    let document = build_node(move || {
        let top_level = top_level_placement();
        view! {
            <Frame fill={main_color} width={40.0} height={30.0}>
                <Window
                    id={window}
                    size={vec2(10.0, 10.0)}
                    placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
                >|_: WindowHandle|
                    <Frame fill={other_color} width={40.0} height={30.0} />
                </Window>
            </Frame>
        }
    });
    let surfaces = Surfaces::default();
    let mut app = recorded(document, &surfaces);
    let mut platform = Simulation::new(size, None, app.windows()[0].reports.clone());
    platform.open_top_levels();
    platform.wake_with(Waker::new(|| {}));
    app.resumed(&mut platform).expect("the renderer loads");
    let frame = |platform: &mut Simulation, app: &mut dyn App| {
        for _ in 0..3 {
            app.frame(platform);
            platform.place(app);
            app.present();
        }
    };
    let app = &mut *app;
    frame(&mut platform, app);
    let surface = |index: usize| Rc::clone(&surfaces.borrow()[index]);
    let middle = |index: usize| surface(index).borrow().middle;
    let frames = |index: usize| surface(index).borrow().changed.len();
    assert_eq!(surfaces.borrow().len(), 2, "each window has one surface");
    assert_eq!([middle(0), middle(1)], [BLUE, RED]);

    platform.cover(app, window);
    main_color.set(color(WHITE));
    other_color.set(color(GREEN));
    let covered = frames(1);
    frame(&mut platform, app);
    assert_eq!(middle(0), WHITE, "the main window draws on");
    assert_eq!(frames(1), covered, "the covered one costs nothing");

    platform.uncover(app, window);
    frame(&mut platform, app);
    assert_eq!(surfaces.borrow().len(), 3, "it has another surface");
    assert_eq!(middle(2), GREEN, "it shows what it is by now");

    platform.cover(app, WindowId::MAIN);
    main_color.set(color(RED));
    other_color.set(color(WHITE));
    frame(&mut platform, app);
    assert_eq!(middle(2), WHITE, "the other draws on without the main one");

    platform.cover(app, window);
    assert!(
        app.frame(&mut platform).is_none(),
        "nothing is left to draw"
    );

    platform.uncover(app, WindowId::MAIN);
    frame(&mut platform, app);
    assert_eq!(middle(0), RED);
}
