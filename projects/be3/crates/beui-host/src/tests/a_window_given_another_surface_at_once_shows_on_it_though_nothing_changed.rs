use std::rc::Rc;

use super::drawn_surfaces::{Surfaces, recorded};
use super::*;
use crate::WindowId;
use be_lib_window_dummy::Simulation;
use be_lib_window_system::app::App;
use be_lib_window_system::window::WindowSize;

/// An activity started as the one before it closes hands its surface over before the app was ever
/// away: no one tells the app that it comes back, and nothing it shows is another than before.
#[test]
fn a_window_given_another_surface_at_once_shows_on_it_though_nothing_changed() {
    let _root = crate::reactive::RootScope::new();
    let size = WindowSize {
        size: vec2(40.0, 30.0),
        scale: 1.0,
    };
    let document = build_node(move || {
        view! {
            <Frame fill={Color32::from_rgb(0, 0, 255)} width={40.0} height={30.0} />
        }
    });
    let surfaces = Surfaces::default();
    let mut app = recorded(document, &surfaces);
    let mut platform = Simulation::new(size, None, app.windows()[0].reports.clone());
    platform.wake_with(Waker::new(|| {}));
    app.resumed(&mut platform).expect("the renderer loads");
    let app = &mut *app;
    let frame = |platform: &mut Simulation, app: &mut dyn App| {
        app.frame(platform);
        app.present();
    };
    for _ in 0..3 {
        frame(&mut platform, app);
    }

    let drawn = || {
        let surfaces = surfaces.borrow();
        Rc::clone(surfaces.last().expect("the window has a surface"))
    };
    *drawn().borrow_mut() = Default::default();
    platform.cover(app, WindowId::MAIN);
    platform.uncover(app, WindowId::MAIN);
    frame(&mut platform, app);
    assert_eq!(drawn().borrow().middle, [0, 0, 255]);
}
