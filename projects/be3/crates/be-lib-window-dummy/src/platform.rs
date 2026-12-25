use std::error::Error;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use be_lib_geometry::{Pos2, Vec2};
use be_lib_window_system::app::{App, SafeArea, Waker};
use be_lib_window_system::display::{Display, Displays};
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
    if dummy.epaper {
        window.be_epaper();
    }
    app.windows()[0].reports.refreshes_every(FRAME_INTERVAL);
    let (sender, receiver) = mpsc::channel();
    window.wake_with(Waker::new(move || {
        let _ = sender.send(());
    }));
    app.resumed(&mut window)?;
    loop {
        let started = Instant::now();
        let (next, held) = match app.frame(&mut window, SafeArea::default()) {
            Some(frame) => {
                let next = frame.next(app.present());
                let after = next.map(|wait| paced(wait, frame.unpaced));
                (
                    after.and_then(|after| started.checked_add(after)),
                    holds_wakes(next, frame.unpaced),
                )
            }
            None if app.exited() => break,
            None => (None, false),
        };
        // A window the app placed on a display in that frame opens there at once, and the
        // next frame takes in what it reported.
        let next = match window.place(app.windows()) {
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
    }
    Ok(app.outcome()?)
}

/// How long after a frame began the next does, which it asked for in `wait`.
fn paced(wait: Duration, unpaced: bool) -> Duration {
    match wait.is_zero() && !unpaced {
        true => FRAME_INTERVAL,
        false => wait,
    }
}

/// Whether a wake before the next frame, due in `next`, waits for it: an animation's is the
/// display's next, and what an app answers the last with is for that one too.
pub(crate) fn holds_wakes(next: Option<Duration>, unpaced: bool) -> bool {
    !unpaced && next.is_some_and(|wait| wait <= FRAME_INTERVAL)
}
