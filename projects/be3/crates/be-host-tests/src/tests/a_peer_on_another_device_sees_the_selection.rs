use super::*;

/// A text open on two devices of one account shows each the other's selection: the laptop
/// selects words, the phone with its own caret in the text is told so (the text's description,
/// which a screen reader reads) and paints them in the laptop's colour beside its caret, and
/// follows when the laptop widens the selection.
#[test]
fn a_peer_on_another_device_sees_the_selection() {
    let server = server();
    let dev = server.account("Dev");
    let mut laptop = HostTest::device(&dev);
    let mut phone = laptop.another_device();

    add_to_my_files(&mut laptop, "Text");
    laptop.click("#text.surface");
    laptop.type_text("brave new world");
    laptop.synced();

    phone.synced();
    // A text is named by its first line.
    phone.click("#file-tree.files > TreeItem \"brave new world\"");
    phone.wait("MultilineTextInput value=\"brave new world\"");
    phone.click("#text.surface");
    phone.key("ctrl+End");

    laptop.key("ctrl+Home");
    laptop.key("ctrl+shift+Right");
    phone.wait("description=\"Another person selects \u{201c}brave\u{201d}\"");
    laptop.key("ctrl+shift+Right");
    phone.wait("description=\"Another person selects \u{201c}brave new\u{201d}\"");
    phone.crop("#text.surface");
    phone.snapshot("a_peer_on_another_device_sees_the_selection");
    phone.close();
    laptop.close();
}
