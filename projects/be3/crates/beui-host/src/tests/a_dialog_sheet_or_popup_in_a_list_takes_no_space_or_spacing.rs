use super::*;
use crate::primitives::Frame;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::{Detent, Dialog, ModalSheet};
use crate::unstyled::{Anchored, PopupHandle};

/// What floats takes nothing of the list it is built in, closed or open, as on the web, where it
/// has no box.
#[test]
fn a_dialog_sheet_or_popup_in_a_list_takes_no_space_or_spacing() {
    let _root = RootScope::new();
    let anchor = NodeRef::new();
    let dialog = create_signal(false);
    let sheet = create_signal(false);
    let popup = create_signal(false);
    let document = build_node(move || {
        view! {
            <List spacing=10.0>
                <Dialog open={dialog} title="Dialog" on_dismiss={move || dialog.set(false)}>
                    <Frame height=20.0 />
                </Dialog>
                <Frame @test_id="a" @node_ref=&anchor height=20.0 />
                <Dialog open={dialog} title="Another" on_dismiss={move || dialog.set(false)}>
                    <Frame height=20.0 />
                </Dialog>
                <ModalSheet open={sheet} detent=Detent::Fit on_dismiss={move || sheet.set(false)}>
                    <Frame height=20.0 />
                </ModalSheet>
                <Anchored anchor placement=Placement::BELOW_START open={popup}>|_: PopupHandle|
                    <Frame height=20.0 />
                </Anchored>
                <Frame @test_id="b" height=20.0 />
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    for open in [None, Some(dialog), Some(sheet), Some(popup)] {
        if let Some(open) = open {
            open.set(true);
            harness.settle();
        }
        assert_eq!(top_of(&harness, "a"), 0.0);
        assert_eq!(top_of(&harness, "b"), 30.0);
        if let Some(open) = open {
            open.set(false);
            harness.settle();
        }
    }
}
