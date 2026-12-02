use super::*;

#[test]
fn a_paste_an_editor_asks_for_is_read_only_while_it_has_the_keyboard() {
    let mut instances = placed();
    let screens = instances.next_screens(PASS).screens;
    instances.announce(screens);
    let _ = be_host_base::host::finish();

    // Without the keyboard its ask is refused: the platform would hand what it reads to the
    // view that has the keyboard, another editor's.
    instances.shell_message(INSTANCE, ShellMessage::Paste);
    assert!(
        be_host_base::host::finish().pastes.is_empty(),
        "an editor without the keyboard has the clipboard read for no one"
    );

    instances.forward(
        INSTANCE,
        REGION,
        &forwarded(vec![beui::Forwarded::Focus(true)], None, true),
        &|_, _| beui::Aim::Own,
        &|_| None,
    );
    instances.shell_message(INSTANCE, ShellMessage::Paste);
    assert!(
        !be_host_base::host::finish().pastes.is_empty(),
        "with the keyboard, its ask has the platform read the clipboard for it"
    );
}
