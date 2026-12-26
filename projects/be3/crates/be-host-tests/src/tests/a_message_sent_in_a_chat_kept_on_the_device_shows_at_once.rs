use super::*;

/// An account kept on this device has no server to tell its editors what was appended to a
/// chat's log: the device tells them itself.
#[test]
fn a_message_sent_in_a_chat_kept_on_the_device_shows_at_once() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Chat");
    host.click("#chat.draft");
    host.type_text("Hello");
    host.click("#chat.send");
    host.wait("\"Hello\"");
    host.gone("Heading \"No messages yet\"");
    host.close();
}
