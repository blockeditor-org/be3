use accesskit::Role;

use super::*;
use crate::reactive::*;
use crate::styled::*;

/// What else can be done with what a row is of is a button beside the row, never one within it,
/// and pressing it does not press the row.
#[test]
fn an_action_row_and_its_controls_are_buttons_beside_each_other() {
    let _root = crate::reactive::RootScope::new();
    let (opened, dismissed) = (create_signal(0), create_signal(0));
    let (notice, dismiss) = (NodeRef::new(), NodeRef::new());
    let (document, [_row]) = toolbar_of(move || {
        [view! {
            <RowWithControls
                controls={move || view! {
                    <Button
                        @node_ref=&dismiss
                        label="Dismiss"
                        on_click={move || dismissed.update(|dismissed| *dismissed += 1)}
                    />
                }}
            >
                <ActionRow
                    @node_ref=&notice
                    label="Notice"
                    on_click={move || opened.update(|opened| *opened += 1)}
                />
            </RowWithControls>
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let buttons: Vec<_> = harness
        .accessible()
        .into_iter()
        .filter(|node| node.role() == Role::Button)
        .collect();
    assert_eq!(
        buttons.iter().map(|node| node.label()).collect::<Vec<_>>(),
        [Some("Notice"), Some("Dismiss")]
    );

    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    let heard = || (opened.get_untracked(), dismissed.get_untracked());
    assert_eq!(heard(), (0, 1));
    harness.click(harness.center(dismiss.get()));
    assert_eq!(heard(), (0, 2), "a click on the control is the control's");
    harness.click(harness.center(notice.get()));
    assert_eq!(heard(), (1, 2), "and one on the row the row's");
}
