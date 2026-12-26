use std::cell::RefCell;

use be_lib_ui_types::{DisplayConfig, DisplayMode, ScreenInputState, WatchedScreen};
use be_lib_window_system::display::{Display, Displays};
use be_lib_window_system::epaper::Epaper;
use be_sdk_api::HostDisplay;
use beui_platform_drm::{DisplayControl, Monitor, ScreenInput};

use super::Screen;

thread_local! {
    static CONTROL: RefCell<Option<DisplayControl>> = const { RefCell::new(None) };
    static EPAPER: RefCell<Option<Epaper>> = const { RefCell::new(None) };
    static MONITORS: RefCell<Vec<Monitor>> = const { RefCell::new(Vec::new()) };
    static DISPLAYS: RefCell<Vec<Display>> = const { RefCell::new(Vec::new()) };
    static SCREEN_INPUT: RefCell<Option<ScreenInput>> = const { RefCell::new(None) };
}

pub(crate) fn start(setup: &be_lib_window_system::app::Setup) {
    let control = setup.get::<DisplayControl>().cloned();
    CONTROL.with(|slot| slot.borrow_mut().clone_from(&control));
    if let Some(control) = &control {
        control.on_monitors(|monitors| {
            MONITORS.with(|held| *held.borrow_mut() = monitors.to_vec());
            publish();
            super::set_screens(monitors.iter().map(screen).collect());
            be_host_base::host::wake();
        });
    }
    if let Some(displays) = setup.get::<Displays>().cloned() {
        let watched = displays.clone();
        let follow = move || {
            let shown = watched.displays();
            DISPLAYS.with(|held| *held.borrow_mut() = shown);
            publish();
        };
        follow();
        displays.watch(follow);
    }
    let epaper = setup.get::<Epaper>().cloned();
    if epaper.is_some() {
        be_host_base::watches::publish::<be_sdk_api::EpaperWatch>(&true);
    }
    EPAPER.with(|slot| *slot.borrow_mut() = epaper);
    let input = setup.get::<ScreenInput>().cloned();
    if let Some(input) = &input {
        input.watch(be_host_base::host::wake);
    }
    SCREEN_INPUT.with(|slot| *slot.borrow_mut() = input);
}

pub(crate) fn epaper() -> bool {
    EPAPER.with(|slot| slot.borrow().is_some())
}

pub(crate) fn stop() {
    let control = CONTROL.with(|slot| slot.borrow_mut().take());
    drop(control);
    let epaper = EPAPER.with(|slot| slot.borrow_mut().take());
    drop(epaper);
    let input = SCREEN_INPUT.with(|slot| slot.borrow_mut().take());
    drop(input);
}

/// What happened at the root's walls and regions, where the platform moves the pointer itself.
pub(crate) fn screen_input() -> Option<ScreenInputState> {
    SCREEN_INPUT.with(|slot| Some(slot.borrow().as_ref()?.state()))
}

/// Hands the root's walls and regions to the platform.
pub(crate) fn watch_screen(watched: WatchedScreen) {
    SCREEN_INPUT.with(|slot| {
        if let Some(held) = slot.borrow().as_ref() {
            held.set(watched);
        }
    });
}

pub(crate) fn run_epaper() {
    let requests = be_host_base::watches::take_calls(be_sdk_api::requested::epaper_refresh);
    if requests.is_empty() {
        return;
    }
    EPAPER.with(|epaper| {
        if let Some(epaper) = epaper.borrow().as_ref() {
            epaper.refresh();
        }
    });
}

/// Sets the platform's displays up as `config` says, if it is the host that does.
pub(super) fn apply(config: &DisplayConfig) -> bool {
    CONTROL.with(|control| {
        let control = control.borrow();
        if let Some(control) = control.as_ref() {
            control.set(config.clone());
        }
        control.is_some()
    })
}

/// Scales the platform's displays `zoom` times their own scales, if it is the host that does.
pub(crate) fn zoom(zoom: f32) -> bool {
    CONTROL.with_borrow(|control| {
        control
            .as_ref()
            .map(|control| control.set_zoom(zoom))
            .is_some()
    })
}

fn screen(monitor: &Monitor) -> Screen {
    Screen {
        id: monitor.id.clone(),
        modes: monitor.modes.clone(),
        default: monitor.default,
        preferred: monitor.preferred,
    }
}

/// Lists the monitors, or the displays of a platform that drives none (headless).
fn publish() {
    if CONTROL.with(|control| control.borrow().is_none()) {
        let displays =
            DISPLAYS.with(|shown| shown.borrow().iter().map(simulated).collect::<Vec<_>>());
        be_host_base::watches::publish::<be_sdk_api::DisplaysWatch>(&displays);
        return;
    }
    let displays = MONITORS.with(|monitors| {
        DISPLAYS.with(|shown| {
            let shown = shown.borrow();
            monitors
                .borrow()
                .iter()
                .map(|monitor| {
                    host_display(
                        monitor,
                        shown.iter().find(|display| display.id == monitor.id),
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    be_host_base::watches::publish::<be_sdk_api::DisplaysWatch>(&displays);
}

fn simulated(display: &Display) -> HostDisplay {
    let pixels = display.size * display.scale;
    let mode = DisplayMode {
        width: pixels.x.round() as u32,
        height: pixels.y.round() as u32,
        refresh_millihertz: 60_000,
    };
    HostDisplay {
        id: display.id.clone(),
        name: display.name.clone(),
        connector: display.id.clone(),
        modes: vec![mode],
        default: mode,
        current: mode,
        rotation: Default::default(),
        rect: display.rect(),
        scale: display.scale,
        default_scale: display.scale,
    }
}

fn host_display(monitor: &Monitor, shown: Option<&Display>) -> HostDisplay {
    HostDisplay {
        id: monitor.id.clone(),
        name: monitor.name.clone(),
        connector: monitor.connector.clone(),
        modes: monitor.modes.clone(),
        default: monitor.default,
        current: monitor.current,
        rotation: monitor.rotation,
        rect: shown.map_or(beui::Rect::ZERO, Display::rect),
        scale: shown.map_or(monitor.default_scale, |display| display.scale),
        default_scale: monitor.default_scale,
    }
}
