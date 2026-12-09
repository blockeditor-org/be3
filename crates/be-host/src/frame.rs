use std::cell::RefCell;

use be_host_base::host::{self, Frame, PickSlot, SaveSlot};
use beui::native::{FilePickId, FileSaveId};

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
    be_host_stack::hold_clock(context.clock_stopped().then(|| context.now()));
    be_host_stack::pin_wall_clock(
        beui::reactive::wall_clock_is_pinned().then(beui::reactive::wall_clock),
    );
    let mut frame = Frame {
        now: Some(context.now()),
        wall: Some(beui::reactive::wall_clock()),
        seen: context.pacing().seen(),
        clock_stopped: context.clock_stopped(),
        presents_late: context.drive().presents_late(),
        held: context.drive().held(),
        ..Frame::default()
    };
    frame.preferences = context.preferences();
    let layers = context.preference_layers();
    be_host_base::watches::publish::<be_sdk_api::PreferenceSourcesWatch>(
        &be_sdk_api::HostPreferenceSources {
            system: layers.layer(beui::PreferenceSource::System),
            developer: layers.layer(beui::PreferenceSource::Developer),
        },
    );
    frame.screen_scale = context.simulation().screen_scale();
    frame.pixels_per_point = context.pixels_per_point() * frame.screen_scale;
    frame.opens_windows = context.windows().opens_windows();
    // What the block stack's worker handed over since the last frame, then the frame's clock
    // and the letters waiting for it.
    #[cfg(not(target_arch = "wasm32"))]
    if frame.clock_stopped {
        be_host_stack::finish_commands(be_sdk_app_host::pacing::STOPPED_CLOCK_FRAME_BUDGET);
    }
    be_host_stack::take_updates_in_frame();
    host::start(frame);
}

/// Opens the file dialogs asked for in a frame (`host::pick_file`, `host::save_file`), each
/// answered at the start of the frame after the person closes it (`begin`): be-host's own apps'
/// editors', a root's editors' it serves, and the root's for the stack's instance's.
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
