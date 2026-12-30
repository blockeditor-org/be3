use std::cell::RefCell;

use be_host_base::host::{self, Frame, PickSlot, SaveSlot};
use be_lib_window_system::file_picker::FilePickId;
use be_lib_window_system::file_saver::FileSaveId;

thread_local! {
    static WAITING: RefCell<Waiting> = RefCell::new(Waiting::default());
}

#[derive(Default)]
struct Waiting {
    picks: Vec<(FilePickId, PickSlot)>,
    saves: Vec<(FileSaveId, SaveSlot)>,
}

pub(crate) fn begin(context: &beui::native::Context) {
    let mut picked = Vec::new();
    let mut saved = Vec::new();
    WAITING.with(|waiting| {
        let mut waiting = waiting.borrow_mut();
        waiting
            .picks
            .retain_mut(|(id, slot)| match context.requests().take_file_pick(*id) {
                Some(pick) => {
                    picked.extend(slot.take().map(|deliver| (deliver, pick)));
                    false
                }
                None => true,
            });
        for (id, deliver) in std::mem::take(&mut waiting.saves) {
            match context.requests().take_file_save(id) {
                Some(save) => saved.push((deliver, save)),
                None => waiting.saves.push((id, deliver)),
            }
        }
    });
    for (deliver, pick) in picked {
        deliver(pick);
    }
    for (deliver, save) in saved {
        deliver(save);
    }
    let mut frame = Frame {
        now: Some(context.clock().now()),
        wall: Some(beui::reactive::wall_clock()),
        seen: context.pacing().seen(),
        clock_stopped: context.clock().stopped(),
        presents_late: context.drive().presents_late(),
        held: context.drive().held(),
        ..Frame::default()
    };
    frame.screen_scale = context.simulation().screen_scale();
    frame.pixels_per_point = context.pixels_per_point() * frame.screen_scale;
    frame.opens_windows = context.windows().opens_windows();
    // The frame's clock, and the letters waiting for it.
    host::start(frame);
}

/// What the host says of the device: the preferences the platform has, and those its inspector
/// sets, which the root puts the person's between, whether the host draws effects, and whether
/// the device shows notifications.
pub(crate) fn device(
    context: &beui::native::Context,
    effects: be_lib_ui_types::effect::HostEffects,
) -> be_lib_ui_types::HostDevice {
    let layers = context.preferences().layers();
    be_lib_ui_types::HostDevice {
        system: layers.layer(beui::PreferenceSource::System),
        developer: layers.layer(beui::PreferenceSource::Developer),
        effects,
        push: be_host_base::push_device::state(),
    }
}

/// Opens the file dialogs asked for in a frame (`host::pick_file`, `host::save_file`), each
/// answered at the start of the frame after the person closes it (`begin`): be-host's own apps'
/// editors', and those the root asks for.
pub(crate) fn open_file_dialogs(
    context: &beui::native::Context,
    picks: Vec<(be_sdk_api::FileFilter, host::PickSlot)>,
) {
    for (filter, slot) in picks {
        let id = context.requests().pick_file(filter);
        WAITING.with(|waiting| waiting.borrow_mut().picks.push((id, slot)));
    }
    for (file, deliver) in host::take_unsent_saves() {
        let id = context.requests().save_file(file);
        WAITING.with(|waiting| waiting.borrow_mut().saves.push((id, deliver)));
    }
}
