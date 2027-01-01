use std::error::Error;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use be_lib_geometry::{Pos2, Vec2};
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
use be_lib_window_services::stopping::Stopping;
use be_lib_window_system::app::{App, Waker};
use be_lib_window_system::display::{Display, Displays};
use be_lib_window_system::event::Event;
use be_lib_window_system::opened::Openings;
use be_lib_window_system::platform::{Platform, Running};
use be_lib_window_system::window::WindowSize;

use crate::Simulation;

/// The display it paces frames to, as a 60 Hz screen would.
const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

/// A platform with no screen: one window of `window`'s size and scale, drawn offscreen
/// (`Surface::Offscreen`), that grows to `screen` in fullscreen. With `displays`, which it hands
/// the app through `Setup` (`Displays`), the main window is the first's, and a window the app
/// places on another opens offscreen at that display's size, scale and place.
pub struct Dummy {
    pub window: WindowSize,
    pub screen: Option<Vec2>,
    pub displays: Vec<Display>,
    /// Whether it opens top-level windows on request, each offscreen at the main window's size
    /// (`TopLevels`), as a phone does.
    pub top_levels: bool,
    /// Whether it stands in for an e-paper tablet: a touchscreen with no keyboard, whose app is
    /// handed an `Epaper`.
    pub epaper: bool,
}

/// Displays of `sizes`, laid left to right from the desktop's origin, named by their places.
pub fn side_by_side(sizes: &[WindowSize]) -> Vec<Display> {
    let mut left = 0.0;
    sizes
        .iter()
        .enumerate()
        .map(|(index, size)| {
            let display = Display {
                id: format!("headless-{index}"),
                name: format!("Headless {}", index + 1),
                position: Pos2::new(left, 0.0),
                size: size.size,
                scale: size.scale,
            };
            left += size.size.x;
            display
        })
        .collect()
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
    let mut window = Simulation::new(dummy.window, dummy.screen, app.windows()[0].reports.clone());
    if !dummy.displays.is_empty() {
        window.show_displays(Displays::new(dummy.displays));
    }
    if dummy.top_levels {
        window.open_top_levels();
    }
    if dummy.epaper {
        window.be_epaper();
    }
    app.windows()[0].reports.refreshes_every(FRAME_INTERVAL);
    let (sender, receiver) = mpsc::channel();
    let waker = Waker::new(move || {
        let _ = sender.send(());
    });
    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    let stopping = Stopping::listen(waker.clone());
    let openings = Openings::listen(waker.clone());
    window.wake_with(waker);
    app.resumed(&mut window)?;
    loop {
        let started = Instant::now();
        #[cfg(not(target_arch = "wasm32"))]
        window.set_utc_offset(be_lib_window_services::time_zone::utc_offset());
        let (next, held) = match app.frame(&mut window) {
            Some(frame) => {
                let presenting = app.present();
                let next = frame.next(presenting);
                let after = next.map(|wait| paced(wait, frame.unpaced));
                (
                    after.and_then(|after| started.checked_add(after)),
                    frame.holds_wakes(presenting, FRAME_INTERVAL),
                )
            }
            None if app.exited() => break,
            None => (None, false),
        };
        // A window the app placed on a display in that frame opens there at once, and the
        // next frame takes in what it reported.
        let next = match window.place(&mut *app) {
            true => Some(started),
            false => next,
        };
        if held && let Some(at) = next {
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
        }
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
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        if let Some(left) = stopping.take() {
            app.stopped(left);
        }
        for opened in openings.take() {
            app.event(Event::Opened(opened));
        }
    }
    Ok(app.outcome()?)
}

/// How long after a frame began the next does, which it asked for in `wait`: a refresh at least.
fn paced(wait: Duration, unpaced: bool) -> Duration {
    match unpaced {
        true => wait,
        false => wait.max(FRAME_INTERVAL),
    }
}
