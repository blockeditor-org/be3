use std::error::Error;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use beui_core::program::{SafeArea, Setup, Waker};
use beui_core::window::WindowSize;
use beui_renderer_wgpu::offscreen::OffscreenSurface;
use beui_renderer_wgpu::present::OpenDevice;
use beui_runner::renderer::{Loaded, NoRenderer, Renderer};
use beui_runner::{Launch, Platform, Runner, Running};
use beui_types::Vec2;

use crate::Simulation;

const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

pub struct Headless {
    pub window: WindowSize,
    pub screen: Option<Vec2>,
    pub open_device: OpenDevice,
    pub render: bool,
    pub pinned_clock: bool,
    /// Whether a frame for a wake alone waits until a refresh after the last frame started, as
    /// beui-platform-winit paces one, rather than running at once: a display's pacing, to measure
    /// how many frames work spread over threads costs.
    pub vsync: bool,
}

impl Platform for Headless {
    fn name(&self) -> &'static str {
        "headless"
    }

    fn run(self: Box<Self>, launch: Launch) -> Running {
        Box::pin(async move { run(*self, launch) })
    }
}

fn run(headless: Headless, launch: Launch) -> Result<(), Box<dyn Error>> {
    if headless.pinned_clock {
        beui_core::timer::pin_wall_clock(Some((Instant::now(), beui_core::timer::TEST_WALL_CLOCK)));
    }
    let mut runner = Runner::new(launch);
    runner.set_occluded(true);
    let mut window = Simulation::new(headless.window, headless.screen, runner.reports().clone());
    runner.reports().refreshes_every(FRAME_INTERVAL);
    let (width, height) = window.physical();
    let renderer: Box<dyn Renderer> = match headless.render {
        true => Box::new(pollster::block_on(OffscreenSurface::new(
            width,
            height,
            headless.open_device,
        ))?),
        false => Box::new(NoRenderer::new(width, height)),
    };
    let (sender, receiver) = mpsc::channel();
    let setup = Setup::new(Waker::new(move || {
        let _ = sender.send(());
    }));
    runner.start(
        Loaded {
            renderer,
            fonts: None,
        },
        setup,
    )?;
    loop {
        let started = Instant::now();
        let next = match runner.frame(&mut window, SafeArea::default()) {
            Some(frame) => {
                let presenting = runner.present();
                match frame.next(presenting) {
                    Some(Duration::ZERO) if frame.unpaced => Some(started),
                    Some(Duration::ZERO) => Some(started + FRAME_INTERVAL),
                    Some(wait) => started.checked_add(wait),
                    None => None,
                }
            }
            None if runner.exited() => break,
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
        // Paced, wakes that land within a refresh of the last frame's start share the next.
        if headless.vsync && !runner.context().clock_stopped() {
            let paced = started + FRAME_INTERVAL;
            while let Some(left) = paced.checked_duration_since(Instant::now()) {
                if let Err(RecvTimeoutError::Disconnected) = receiver.recv_timeout(left) {
                    break;
                }
            }
        }
        while receiver.try_recv().is_ok() {}
    }
    runner.finish()
}
