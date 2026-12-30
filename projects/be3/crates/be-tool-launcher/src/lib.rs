#[cfg(target_os = "android")]
mod android;
mod apps;
mod builds;
mod commits;
mod detail;
mod device;
mod github;
mod markdown;
mod model;
mod net;
mod pictures;
mod tasks;
mod time;
mod view;
mod viewer;

#[cfg(test)]
mod tests;

use std::sync::mpsc::Receiver;

use be_lib_window_system::app::{Lifecycle, Setup};
use beui::Rect;
use beui::native::{Context, Document, Program};
use beui::reactive::*;
use beui::styled::*;
use beui_host::native::build;

use model::Model;
use tasks::{Event, Tasks};
use view::Launcher;

/// Runs the launcher on this machine, where it installs nothing, to look at it and drive it.
#[cfg(not(target_os = "android"))]
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::{Arc, mpsc};

    let (sender, events) = mpsc::channel();
    let tasks = Tasks::new(
        std::env::temp_dir().join("be3-launcher"),
        Arc::new(net::Network),
        Arc::new(device::Desktop),
        sender,
    );
    beui_host_window::block_on(beui_host_window::run_program(
        beui_host_window::RunOptions::default(),
        LauncherProgram::new(tasks, events),
    ))
}

struct LauncherProgram {
    document: Document,
    model: Model,
    tasks: Tasks,
    events: Receiver<Event>,
}

impl LauncherProgram {
    fn new(tasks: Tasks, events: Receiver<Event>) -> Self {
        let mut exported = None;
        let document = build(|| {
            let model = Model::new(tasks.clone());
            exported = Some(model);
            view! {
                <Root title="be3 launcher">
                    <Launcher model />
                </Root>
            }
        });
        let model = exported.expect("build ran the view");
        model.refresh();
        Self {
            document,
            model,
            tasks,
            events,
        }
    }
}

impl Program for LauncherProgram {
    fn setup(&mut self, setup: &Setup) {
        self.tasks.set_waker(setup.waker.clone());
    }

    fn update(&mut self, context: &Context, rect: Rect) {
        for event in self.events.try_iter() {
            self.model.receive(event);
        }
        self.document.show(context, rect);
    }

    fn lifecycle(&mut self, change: Lifecycle) {
        match change {
            Lifecycle::Background { .. } => self.model.seen(false),
            Lifecycle::Foreground => self.model.seen(true),
            Lifecycle::NetworkChanged => self.model.reconnected(),
            Lifecycle::Focused => {}
        }
    }
}
