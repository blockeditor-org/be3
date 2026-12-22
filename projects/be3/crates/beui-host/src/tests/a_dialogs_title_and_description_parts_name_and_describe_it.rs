use accesskit::Role;

use super::*;
use crate::text::Phrase;
use crate::unstyled::{
    DialogContent, DialogContentHandle, DialogDescription, DialogKind, DialogTitle,
};

#[test]
fn a_dialogs_title_and_description_parts_name_and_describe_it() {
    let _root = crate::reactive::RootScope::new();
    let described = create_signal(true);
    let document = build_node(move || {
        view! {
            <DialogContent kind=DialogKind::Alert actions={Vec::new()}>|_: DialogContentHandle|
                <List spacing=0.0>
                    <DialogTitle text="Delete drafts?">|title: Memo<Phrase>|
                        <Text>{title}</Text>
                    </DialogTitle>
                    <Show value={described}>
                        <DialogDescription text="They cannot be brought back.">|said: Memo<Phrase>|
                            <Text>{said}</Text>
                        </DialogDescription>
                    </Show>
                </List>
            </DialogContent>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let alert = |harness: &Harness| {
        harness
            .accessible()
            .iter()
            .find(|node| node.role() == Role::AlertDialog)
            .map(|node| {
                (
                    node.label().map(str::to_owned),
                    node.description().map(str::to_owned),
                )
            })
    };
    assert_eq!(
        alert(&harness),
        Some((
            Some("Delete drafts?".to_owned()),
            Some("They cannot be brought back.".to_owned())
        ))
    );
    described.set(false);
    harness.settle();
    assert_eq!(
        alert(&harness),
        Some((Some("Delete drafts?".to_owned()), None)),
        "a description that is gone describes nothing"
    );
}
