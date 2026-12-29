use std::cell::Cell;
use std::rc::Rc;

use be_sdk_api::DialogAnswer;
use be_sdk_api::shell_types::ShellMessage;

use super::*;
use crate::surface::Surface;

#[test]
fn a_dismissal_goes_to_the_callbacks_set_or_closes_the_dialog() {
    let host = Host::default();
    let owner = crate::testing::open(&host, Uuid::nil());
    let surface = Surface::of(*owner);
    let heard = Rc::new(Cell::new(0));
    let listen = || {
        let heard = Rc::clone(&heard);
        surface.on_dismiss(move |()| heard.set(heard.get() + 1))
    };
    let dismiss = || {
        host.request_dismiss();
        host.tell_happened(|| {});
        host.take_told()
    };

    let (first, second) = (listen(), listen());
    assert!(dismiss().is_empty());
    assert_eq!(heard.replace(0), 2);
    drop(first);
    assert!(host.said().handles_dismiss, "the other still listens");
    drop(second);
    assert!(!host.said().handles_dismiss);

    assert_eq!(
        dismiss(),
        [ShellMessage::CloseDialog(DialogAnswer::Dismissed)],
        "asked of a callback that is gone"
    );
    let _later = listen();
    assert_eq!(heard.get(), 0, "and never kept for the next");
}
