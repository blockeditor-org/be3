use accesskit::Role;

use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

/// A `ListRow` reports `on_activate` on a double press and on Enter, never on Space, which
/// clicks; its node is a list box option, selected while the row is.
#[test]
fn a_list_row_activates_on_a_double_press_and_enter_and_reads_as_a_selected_option() {
    let _root = crate::reactive::RootScope::new();
    let clicks = create_signal(0);
    let activations = create_signal(0);
    let (document, [row]) = toolbar_of(move || {
        [view! {
            <ListRow
                label="Notes"
                selected=true
                on_click={move || clicks.update(|clicks| *clicks += 1)}
                on_activate={move || activations.update(|activations| *activations += 1)}
            >||
                <Text color=Color32::WHITE>"Notes"</Text>
            </ListRow>
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let option = harness
        .accessible()
        .into_iter()
        .find(|node| node.role() == Role::ListBoxOption)
        .expect("the row is a list box option");
    assert_eq!(option.label(), Some("Notes"));
    assert_eq!(option.is_selected(), Some(true));

    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Space, Modifiers::NONE);
    assert_eq!(
        (clicks.get_untracked(), activations.get_untracked()),
        (1, 0),
        "Space clicks"
    );
    harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(activations.get_untracked(), 1, "Enter activates");

    let at = harness.center(row);
    harness.click(at);
    harness.click(at);
    harness.frame(Vec::new());
    assert_eq!(activations.get_untracked(), 2, "a double press activates");
}
