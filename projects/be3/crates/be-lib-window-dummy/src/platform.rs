use std::error::Error;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use be_lib_geometry::Vec2;
use be_lib_window_system::app::{App, SafeArea, Waker};
use be_lib_window_system::platform::{Platform, Running};
use be_lib_window_system::window::WindowSize;

use crate::Simulation;

/// The display it paces frames to, as a 60 Hz screen would.
const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

/// A platform with no screen: one window of `window`'s size and scale, drawn offscreen
/// (`Surface::Offscreen`), that grows to `screen` in fullscreen.
pub struct Dummy {
    pub window: WindowSize,
    pub screen: Option<Vec2>,
}

impl Platform for Dummy {
    fn name(&self) -> &'static str {
        "headless"
    }

    fn run(self: Box<Self>, app: Box<dyn App>) -> Running {
        Box::pin(async move { run(*self, app) })
    }
}

fn run(dummy: Dummy, mut app: Box<dyn App>) -> Result<(), Box<dyn Error>> {
    let mut window = Simulation::new(dummy.window, dummy.screen, app.reports().clone());
    app.reports().refreshes_every(FRAME_INTERVAL);
    let (sender, receiver) = mpsc::channel();
    window.wake_with(Waker::new(move || {
        let _ = sender.send(());
    }));
    app.resumed(&mut window)?;
    loop {
        let started = Instant::now();
        let next = match app.frame(&mut window, SafeArea::default()) {
            Some(frame) => {
                let presenting = app.present();
                match frame.next(presenting) {
                    Some(Duration::ZERO) if frame.unpaced => Some(started),
                    Some(Duration::ZERO) => Some(started + FRAME_INTERVAL),
                    Some(wait) => started.checked_add(wait),
                    None => None,
                }
            }
            None if app.exited() => break,
            None => None,
        };
        let woken = match next {
            Some(at) => match receiver.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => true,
                Err(RecvTimeoutError::Disconnected) => false,
            },
            None => receiver.recv().is_ok(),
        };
        if !woken {
            break;
        }
        while receiver.try_recv().is_ok() {}
    }
    Ok(app.outcome()?)
}
