use std::time::Instant;

use super::*;

#[test]
fn an_animation_woken_before_the_next_refresh_waits_for_it() {
    let size = Vec2::new(800.0, 600.0);
    let dummy = Dummy {
        window: WindowSize { size, scale: 1.0 },
        screen: None,
        displays: Vec::new(),
        epaper: false,
    };
    let mut frames = 0;
    let app = Scripted {
        windows: vec![AppWindow::new(
            WindowId::MAIN,
            WindowPlacement::AtPointer,
            size,
        )],
        resumed: |_: &Setup| None,
        frame: move |_: &[AppWindow], platform: &mut dyn PlatformHandle| {
            platform.waker().expect("it has a waker").wake();
            frames += 1;
            (frames < 5).then(|| {
                next_in(match frames % 2 {
                    0 => Duration::ZERO,
                    _ => FRAME_INTERVAL,
                })
            })
        },
        exited: false,
    };
    let started = Instant::now();
    let mut running = Box::new(dummy).run(Box::new(app));
    assert!(
        running
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_ready()
    );
    let ran = started.elapsed();
    assert!(ran >= 4 * FRAME_INTERVAL, "five frames ran in {ran:?}");
}
