use super::*;
use crate::native::{enter, with_document};
use crate::primitives::*;
use crate::reactive::*;
use std::cell::Cell;

#[test]
fn an_embed_taken_out_between_frames_lets_its_listener_ask_for_the_document() {
    let _root = crate::reactive::RootScope::new();
    let slot = EmbedSlot::new();
    let shown = create_signal(true);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Dynamic value={shown}>|shown: bool| {
                    match shown {
                        true => {
                            let slot = slot;
                            view! {
                                <Frame height=100.0>
                                    <Embed slot={slot} />
                                </Frame>
                            }
                        }
                        false => view! {
                            <Frame height=100.0 />
                        },
                    }
                }</Dynamic>
            </List>
        }
    });
    let told = Rc::new(Cell::new(None));
    let telling = Rc::clone(&told);
    slot.on_place(move |placement| {
        let zone = with_document(|document| document.zone());
        telling.set(Some((placement.is_some(), zone)));
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    told.set(None);

    enter(harness.document_mut(), || shown.set(false));

    let zone = harness.document_mut().zone();
    assert_eq!(told.get(), Some((false, zone)));
}
