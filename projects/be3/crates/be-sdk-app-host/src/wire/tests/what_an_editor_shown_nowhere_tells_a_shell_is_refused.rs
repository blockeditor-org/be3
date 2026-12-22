use std::{cell::RefCell, rc::Rc};

use be_sdk_api::ops::guest::{Executor, Serve, spawn};
use be_sdk_api::shell::guest as shell;
use be_sdk_api::shell_types::ShellMessage;

use super::*;

const SHOWN: EditorInstanceId = EditorInstanceId(3);
const HEADLESS: EditorInstanceId = EditorInstanceId(4);

/// An editor the host shows nowhere has no shell around it: what it tells one is refused, and
/// what one the host shows tells it is heard.
#[test]
fn what_an_editor_shown_nowhere_tells_a_shell_is_refused() {
    let mut wire = Wire::default();
    wire.open(SHOWN, "shown".to_owned(), true);
    wire.open(HEADLESS, "headless".to_owned(), false);
    let guest = Executor::new(Box::new(|_, _| Serve::Resource {
        instance: Rc::new(()),
        on_drop: Box::new(|| Box::pin(async {})),
    }));
    let answered = Rc::new(RefCell::new(Vec::new()));
    let answers = Rc::clone(&answered);
    guest.enter(|| {
        spawn(async move {
            for editor in [SHOWN, HEADLESS] {
                let told = shell::tell(editor, vec![ShellMessage::Details]).await;
                answers.borrow_mut().push((editor, told));
            }
        });
    });
    let mut heard = Vec::new();
    for _ in 0..3 {
        let mut sent = Vec::new();
        guest
            .step(wire.take_outbound(), &mut sent)
            .expect("the host's frames decode");
        for frame in sent {
            wire.receive(&frame, &mut heard)
                .expect("the app's frames decode");
        }
    }
    assert!(
        matches!(&heard[..], [Heard::Told(SHOWN, messages)] if messages.len() == 1),
        "{heard:?}"
    );
    assert_eq!(
        *answered.borrow(),
        [(SHOWN, Ok(())), (HEADLESS, Err(OpError::Denied))]
    );
}
