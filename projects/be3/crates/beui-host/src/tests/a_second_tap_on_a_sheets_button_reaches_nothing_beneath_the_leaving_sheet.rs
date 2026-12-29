use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::{Button, Detent, ModalSheet};

fn tap(harness: &mut Harness, at: Pos2) {
    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
}

#[test]
fn a_second_tap_on_a_sheets_button_reaches_nothing_beneath_the_leaving_sheet() {
    let _root = RootScope::new();
    let (deleted, cancelled) = (create_signal(0), create_signal(0));
    let open = create_signal(false);
    let (beneath, cancel) = (NodeRef::new(), NodeRef::new());
    let press =
        crate::unstyled::Press::new().on_click(move || deleted.update(|deleted| *deleted += 1));
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Interactive
                        @node_ref=&beneath
                        presses={press.presses()}
                        on_pointer={press.on_pointer()}
                    >
                        <Frame />
                    </Interactive>
                </ListItem>
                <ModalSheet open={open} detent=Detent::Fit on_dismiss={move || open.set(false)}>
                    <Frame height=300.0>
                        <Button
                            @node_ref=&cancel
                            label="Cancel"
                            on_click={move || {
                                cancelled.update(|cancelled| *cancelled += 1);
                                open.set(false);
                            }}
                        />
                    </Frame>
                </ModalSheet>
            </List>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    open.set(true);
    harness.settle();

    let at = harness.center(cancel.get());
    let above = Pos2::new(200.0, 60.0);
    // Where an editor embedded beneath is kept from its presses.
    let covered = |harness: &Harness, at: Pos2| {
        let covers = harness.document().overlay_rects(crate::WindowId::MAIN);
        covers.iter().any(|cover| cover.contains(at))
    };
    assert!(covered(&harness, at) && covered(&harness, above));
    tap(&mut harness, at);
    harness.frame(Vec::new());
    assert!(
        harness.rect(cancel.get()).contains(at),
        "the button is still under the finger as the sheet sets out"
    );
    assert!(covered(&harness, at), "the leaving sheet covers its panel");
    assert!(!covered(&harness, above), "and nothing beside it");
    tap(&mut harness, at);
    assert_eq!(
        cancelled.get_untracked(),
        1,
        "the leaving sheet hears no second tap"
    );
    assert_eq!(deleted.get_untracked(), 0, "and neither does what it hides");

    tap(&mut harness, above);
    assert_eq!(
        deleted.get_untracked(),
        1,
        "one beside the sheet lands on what shows there"
    );
    harness.settle();
    tap(&mut harness, at);
    assert_eq!(
        deleted.get_untracked(),
        2,
        "and once it is gone one lands anywhere"
    );
}
