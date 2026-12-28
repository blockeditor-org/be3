use super::*;

/// An app that animates and wakes itself in its first frame, and keeps what it was called for.
struct Animating {
    windows: Vec<AppWindow>,
    called: Rc<RefCell<Vec<&'static str>>>,
}

impl App for Animating {
    fn app_id(&self) -> Option<String> {
        None
    }

    fn windows(&self) -> &[AppWindow] {
        &self.windows
    }

    fn resumed(&mut self, _platform: &mut dyn PlatformHandle) -> Result<(), String> {
        Ok(())
    }

    fn suspended(&mut self) {}

    fn event(&mut self, _event: Event) {}

    fn has_events(&self) -> bool {
        false
    }

    fn frame(&mut self, platform: &mut dyn PlatformHandle, _safe_area: SafeArea) -> Option<Frame> {
        self.called.borrow_mut().push("frame");
        platform.waker().expect("it can be woken").wake();
        (!self.exited()).then_some(Frame {
            pending: false,
            deferred: false,
            repaint: true,
            repaint_after: Duration::MAX,
            animating: true,
            unpaced: false,
        })
    }

    fn woken(&mut self) {
        self.called.borrow_mut().push("woken");
    }

    fn present(&mut self) -> bool {
        false
    }

    fn lifecycle(&mut self, _change: Lifecycle) {}

    fn close_requested(&mut self) -> bool {
        true
    }

    fn accessibility(&mut self, _request: AccessibilityRequest) {}

    fn refresh_interval(&self) -> Option<Duration> {
        None
    }

    fn exit(&mut self) {}

    fn exited(&self) -> bool {
        self.called.borrow().len() > 2
    }

    fn outcome(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// The frame after one that animates waits for the display, and what wakes the app meanwhile does
/// not wait with it.
#[test]
fn an_app_woken_while_its_next_frame_waits_goes_on_before_it() {
    let size = WindowSize {
        size: Vec2::new(800.0, 600.0),
        scale: 1.0,
    };
    let dummy = Dummy {
        window: size,
        screen: None,
        displays: Vec::new(),
        epaper: false,
    };
    let called = Rc::new(RefCell::new(Vec::new()));
    let app = Animating {
        windows: vec![AppWindow::new(
            WindowId::MAIN,
            WindowPlacement::AtPointer,
            size.size,
        )],
        called: called.clone(),
    };
    let mut running = Box::new(dummy).run(Box::new(app));
    let Poll::Ready(outcome) = running
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!("the dummy runs to its end in one poll");
    };
    outcome.unwrap();
    assert_eq!(*called.borrow(), ["frame", "woken", "frame"]);
}
