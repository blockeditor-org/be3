use be_sdk_root_testing::{SECOND_COLOR, SECOND_WINDOW, WINDOW_CLOSED};

use super::*;

/// The root built on be-sdk-root that embeds the triangle (projects/be3/crates/be-sdk-root-testing), staged as
/// an app.
const ROOT: &str = be_sdk_root_testing::ENTRY;

/// Whether the host's window shows anything of the root's second window: a pixel of
/// `SECOND_COLOR`, which nothing else draws.
fn shows_second(host: &mut HostTest) -> bool {
    let (_width, _height, rgba) = host.shot();
    rgba.chunks_exact(4).any(|pixel| {
        pixel[..3]
            .iter()
            .zip(&SECOND_COLOR[..3])
            .all(|(shown, second)| shown.abs_diff(*second) <= 4)
    })
}

/// The root opens a window of its own beside the host's (be3:root's `frame-done.window-requests`),
/// draws its layer list into it, and closes it; one it asks open by the host's own window's id
/// the host closes again at once, and says so.
#[test]
fn a_root_opens_a_window_of_its_own_draws_into_it_and_closes_it() {
    let mut host = HostTest::root(
        ROOT,
        Options {
            // It reads what the root draws in its window, on the window's device.
            gpu: true,
            ..Options::default()
        },
    );
    host.run(&["settle"]);
    assert!(!shows_second(&mut host), "the root opened no window yet");

    host.key("F11");
    host.run(&["settle"]);
    assert!(
        shows_second(&mut host),
        "the root's window shows the layer it drew into it"
    );

    host.key("F11");
    host.run(&["settle"]);
    host.wait(&format!("{WINDOW_CLOSED}{SECOND_WINDOW}"));
    assert!(!shows_second(&mut host), "the closed window shows no more");

    host.key("F1");
    host.wait(&format!("{WINDOW_CLOSED}0"));
    host.close();
}
