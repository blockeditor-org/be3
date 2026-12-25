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
    let dummy = Dummy {
        window: first,
        screen: None,
        displays: side_by_side(&[first, second]),
        epaper: false,
    };
    let seen = Rc::new(RefCell::new(Vec::new()));
    let seen_in = seen.clone();
    let app = Scripted {
        windows: vec![AppWindow::new(
            WindowId::MAIN,
            WindowPlacement::AtPointer,
            first.size,
        )],
        resumed: |setup: &Setup| {
            let displays = setup.get::<Displays>().expect("it has displays");
            let second = &displays.displays()[1];
            Some(AppWindow::new(
                WindowId::from_raw(7),
                displays.placement(&second.id),
                second.size,
            ))
        },
        // Until the second window has its size.
        frame: move |windows: &[AppWindow], platform: &mut dyn PlatformHandle| {
            for window in windows {
                let size = window.reports.take_size();
                let scale = window.reports.take_scale();
                let origin = window.reports.take_origin();
                if size.is_some() || scale.is_some() || origin.is_some() {
                    let surface = match platform.surface(window.id) {
                        Some(Surface::Offscreen { width, height }) => Some((width, height)),
                        _ => None,
                    };
                    seen_in.borrow_mut().push(Seen {
                        window: window.id,
                        size,
                        scale,
                        origin,
                        surface,
                    });
                }
            }
            let opened = seen_in
                .borrow()
                .iter()
                .any(|seen| seen.window != WindowId::MAIN);
            (!opened).then(|| next_in(Duration::MAX))
        },
        exited: false,
    };
    let mut running = Box::new(dummy).run(Box::new(app));
    let Poll::Ready(outcome) = running
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!("the dummy runs to its end in one poll");
    };
    outcome.unwrap();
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
