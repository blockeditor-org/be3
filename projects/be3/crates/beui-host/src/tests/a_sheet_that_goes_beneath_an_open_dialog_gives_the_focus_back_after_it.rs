use super::*;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_sheet_that_goes_beneath_an_open_dialog_gives_the_focus_back_after_it() {
    let _root = RootScope::new();
    let (open, asks) = (create_signal(false), create_signal(false));
    let (opener, ask, field) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
    let (document, _) = toolbar_of(|| {
        [view! {
            <List spacing=8.0>
                <Button @node_ref=&opener label="Pick" on_click={move || open.set(true)} />
                <ModalSheet open={open} on_dismiss={move || open.set(false)}>
                    <List spacing=8.0>
                        <Button @node_ref=&ask label="Delete" on_click={move || asks.set(true)} />
                        <Dialog open={asks} title="Delete it?" on_dismiss={move || asks.set(false)}>
                            <TextInput @node_ref=&field value="" focused={asks} />
                        </Dialog>
                    </List>
                </ModalSheet>
            </List>
        }]
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.settle();
    for closes_first in [false, true] {
        let at = harness.center(opener.get());
        harness.click(at);
        harness.settle();
        let at = harness.center(ask.get());
        harness.click(at);
        harness.settle();
        assert!(harness.document().focus_is_within(field.get()));

        open.set(false);
        harness.frame(Vec::new());
        assert!(
            harness.document().focus_is_within(field.get()),
            "the dialog keeps the focus as the sheet beneath it begins to go"
        );
        if closes_first {
            asks.set(false);
            harness.frame(Vec::new());
        }
        harness.settle();
        assert!(
            harness.document().focus_is_within(opener.get()),
            "what opened the sheet has the focus again, dialog closed first: {closes_first}"
        );
        asks.set(false);
        harness.settle();
    }
}
