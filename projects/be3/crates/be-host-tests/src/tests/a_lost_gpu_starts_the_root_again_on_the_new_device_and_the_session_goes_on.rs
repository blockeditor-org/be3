use super::*;

/// The device the window draws with is lost (`drive lose-gpu`, which destroys it as
/// be-wasm-gpu-host's tests do): the renderer opens a new one, and the root, whose instances drew
/// on the lost one, starts again on it (projects/be3/plans/host_as_platform_adapter.md, step 11). The block
/// stack's instance it spawns opens what it keeps again, so the session goes on: its files list
/// the document, its tab shows again what was typed into it and takes what is typed next, and
/// be-host closes cleanly. The strip over the root marks reports as before.
#[test]
fn a_lost_gpu_starts_the_root_again_on_the_new_device_and_the_session_goes_on() {
    let mut host = HostTest::start(Options {
        gpu: true,
        reports: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("MultilineTextInput");
    host.type_text("before");
    host.wait("value=\"before\"");
    // The open tab is kept once the tabs are still.
    host.pause(1_000);
    host.synced();
    // A menu of the root's own, which nothing keeps: gone only once the root started again.
    files_does(&mut host, "host-menu");
    host.wait("#host.menu.status");

    host.run(&["lose-gpu"]);
    host.gone("#host.menu.status");
    // Listed by what it says, as a text that was typed in is, and open again in its tab.
    host.wait("TreeItem \"before\"");
    host.wait("Pane \"Text\"");
    host.wait("value=\"before\"");
    host.click("MultilineTextInput");
    host.key("End");
    host.type_text(" and after");
    host.wait("value=\"before and after\"");
    host.run(&["tap", "#reports.mark"]);
    host.wait("Marked ");
    let (width, _, rgba) = host.shot();
    assert!(
        rgba.chunks(4).any(|pixel| pixel != &rgba[..4]) && width > 0,
        "the window draws on the new device"
    );
    host.close();
}
