use super::*;

#[test]
fn a_window_placed_on_the_second_display_opens_there_at_its_size() {
    let first = WindowSize {
        size: Vec2::new(800.0, 600.0),
        scale: 1.0,
    };
    let second = WindowSize {
        size: Vec2::new(640.0, 480.0),
        scale: 2.0,
    };
    let seen = Rc::new(RefCell::new(Vec::new()));
    let told = seen.clone();
    let act = move |windows: &mut Vec<AppWindow>, call: Call<'_>| match call {
        Call::Woken => None,
        // Opens a window on the second display it is handed.
        Call::Resumed(platform) => {
            let mut setup = Setup::new(be_lib_window_system::app::Waker::new(|| {}));
            platform.provide(&mut setup);
            let displays = setup.get::<Displays>().expect("it has displays");
            let second = &displays.displays()[1];
            windows.push(AppWindow::new(
                WindowId::from_raw(7),
                displays.placement(&second.id),
                second.size,
            ));
            None
        }
        // Keeps what each window was reported and given until the second has its size.
        Call::Frame(platform) => {
            let mut told = told.borrow_mut();
            for window in windows {
                let size = window.reports.take_size();
                let scale = window.reports.take_scale();
                let origin = window.reports.take_origin();
                if size.is_some() || scale.is_some() || origin.is_some() {
                    let surface = match platform.surface(window.id) {
                        Some(Surface::Offscreen { width, height }) => Some((width, height)),
                        _ => None,
                    };
                    told.push(Seen {
                        window: window.id,
                        size,
                        scale,
                        origin,
                        surface,
                    });
                }
            }
            let ends = told.iter().any(|seen| seen.window != WindowId::MAIN);
            (!ends).then_some(STILL)
        }
    };
    runs(first, side_by_side(&[first, second]), act);
    assert_eq!(
        *seen.borrow(),
        vec![
            Seen {
                window: WindowId::MAIN,
                size: Some((800, 600)),
                scale: Some(1.0),
                origin: None,
                surface: Some((800, 600)),
            },
            Seen {
                window: WindowId::from_raw(7),
                size: Some((1280, 960)),
                scale: Some(2.0),
                origin: Some(Pos2::new(800.0, 0.0)),
                surface: Some((1280, 960)),
            },
        ]
    );
}
