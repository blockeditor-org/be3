use super::*;

/// A browser asks the person whether the page may read the clipboard, in a prompt that takes the
/// window's focus, and answers the read as the prompt goes: before the window has the focus again,
/// or with it. What it brings lands where the paste was asked for either way.
#[test]
fn a_paste_a_permission_prompt_held_up_lands_once_the_window_has_the_focus_again() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("one ");
    host.run(&["clipboard", "two "]);
    host.run(&["pastes", "hold"]);
    // What it reads waits, so nothing settles until it lets the read go.
    host.run(&["--no-settle", "key", "ctrl+v"]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "blur"]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "pastes", "now"]);
    host.run(&["--no-settle", "focus"]);
    host.wait("one two");

    // The next goes in at once, and typing goes on after it.
    host.type_text("three ");
    host.run(&["clipboard", "four"]);
    host.key("ctrl+v");
    host.wait("one two three four");
    host.close();
}
