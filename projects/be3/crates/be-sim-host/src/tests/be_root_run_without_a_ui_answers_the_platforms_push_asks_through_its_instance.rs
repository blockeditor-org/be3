use be_wasm_root_api::{PushAnswer, PushAskKind};

use super::*;

/// be-root run without a UI (`host.background`: Android's push receiver), signed in to its
/// server through the stack's instance it spawns: it makes no surface, and the platform's push
/// asks reach the instance, which asks the server for its key and registers the distributor's
/// address with the keys it makes; `settle` waits until each is answered. Its resident memory as
/// it answered is printed, for the plan's record.
#[test]
fn be_root_run_without_a_ui_answers_the_platforms_push_asks_through_its_instance() {
    let mut running = in_host_as(
        be_host::BE_ROOT,
        Setup::default(),
        true,
        Some(vec![
            PushAskKind::Key,
            PushAskKind::Address(Some(
                "https://fcm.googleapis.com/fcm/send/device".to_owned(),
            )),
        ]),
    );
    let host = &mut running.host;
    host.drive(&["settle"]);
    let mut answers = host.program_mut().take_push_answers();
    answers.sort_by_key(|(id, _)| *id);
    assert!(
        matches!(
            answers.as_slice(),
            [
                (_, PushAnswer::Key(Ok(key))),
                (_, PushAnswer::Done(Ok(()))),
            ] if !key.is_empty()
        ),
        "the instance answers the server's key and registers the address: {answers:?}"
    );
    let tree = host.drive(&["tree"]);
    assert!(
        !tree.contains("Button"),
        "the root makes no surface, so nothing of it is in the window's tree:\n{tree}"
    );
    if let Some(resident) = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with("VmRSS:"))
                .map(str::to_owned)
        })
    {
        eprintln!("be-root without a UI, its instance signed in: {resident}");
    }
    for (guest, bytes) in be_wasm_host::memories() {
        eprintln!("  wasm memory of {guest}: {} KiB", bytes / 1024);
    }
}
