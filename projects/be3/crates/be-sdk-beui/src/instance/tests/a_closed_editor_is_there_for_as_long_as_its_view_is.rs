use beui::reactive::{OwnedSignal, component, create_effect, view};
use beui::styled::{Frame, Root};

use super::*;
use crate::Editor;

thread_local! {
    static NEWS: OwnedSignal<u32> = OwnedSignal::new(0);
    static HEARD: Cell<u32> = const { Cell::new(0) };
}

struct Following;

#[component]
impl BeuiRoot for Following {
    #[component]
    fn View(editor: Editor) -> Root {
        let news = NEWS.with(OwnedSignal::handle);
        create_effect(move || {
            news.get();
            editor.editable().current();
            HEARD.set(HEARD.get() + 1);
        });
        view! {
            <Root>
                <Frame />
            </Root>
        }
    }
}

/// An app of several editors goes on when one closes, whose view stays until the next frame. What
/// its effects hear until then finds the editor there.
#[test]
fn a_closed_editor_is_there_for_as_long_as_its_view_is() {
    let mut session = session::<Following>(Uuid::new_v4());
    frame(&mut session, None, TopBar::Hidden);
    session.frame(&[ViewId::MAIN]);
    let app = session.host().module().expect("an editor is an app's");
    let module = app.local(Module::default);
    drop(session);
    let heard = HEARD.get();
    let mut document = module.document.borrow_mut();
    let document = document.as_mut().expect("the app drew its first frame");
    beui::native::with_reactive_scope(document, || NEWS.with(|news| news.handle().set(1)));
    assert_eq!(HEARD.get(), heard + 1, "its view is still there");
}
