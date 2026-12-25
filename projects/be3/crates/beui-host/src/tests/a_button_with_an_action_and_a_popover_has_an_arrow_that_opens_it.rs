use super::*;
use crate::reactive::*;
use crate::styled::Text;
use crate::styled::*;

#[test]
fn a_button_with_an_action_and_a_popover_has_an_arrow_that_opens_it() {
    let _root = crate::reactive::RootScope::new();
    let clicks = create_signal(0);
    let open = create_signal(false);
    let (document, [split]) = toolbar_of(|| {
        [view! {
            <Button
                label="Share"
                menu_label="Share with"
                open
                on_click={move || clicks.update(|clicks| *clicks += 1)}
            >|_: PopupHandle|
                <Text>"People"</Text>
            </Button>
        }]
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.frame(Vec::new());
    let halves = harness.document().focusables_within(split);
    let &[share, arrow] = halves.as_slice() else {
        panic!("a button and its arrow: {halves:?}");
    };

    harness.click(harness.center(share));
    harness.settle();
    assert_eq!((clicks.get_untracked(), open.get_untracked()), (1, false));

    harness.click(harness.center(arrow));
    harness.settle();
    assert_eq!((clicks.get_untracked(), open.get_untracked()), (1, true));
}
