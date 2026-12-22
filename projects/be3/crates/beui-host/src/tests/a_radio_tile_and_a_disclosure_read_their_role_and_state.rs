use accesskit::{Role, Toggled};

use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_radio_tile_and_a_disclosure_read_their_role_and_state() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(false);
    let (document, [_tile, _disclosure]) = toolbar_of(move || {
        [
            view! {
                <TileButton label="Blue" radio=true selected=true>
                    <Text>"B"</Text>
                </TileButton>
            },
            view! {
                <Disclosure title="Options" open={open}>
                    <Text>"Inside"</Text>
                </Disclosure>
            },
        ]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let find = |harness: &Harness, role: Role| {
        harness
            .accessible()
            .into_iter()
            .find(|node| node.role() == role)
            .unwrap_or_else(|| panic!("no {role:?} in the accessibility tree"))
    };

    let tile = find(&harness, Role::RadioButton);
    assert_eq!(tile.label(), Some("Blue"));
    assert_eq!(tile.toggled(), Some(Toggled::True));

    let disclosure = find(&harness, Role::DisclosureTriangle);
    assert_eq!(disclosure.is_expanded(), Some(false));
    assert_eq!(disclosure.toggled(), None);

    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Tab, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    assert!(open.get_untracked());
    assert_eq!(
        find(&harness, Role::DisclosureTriangle).is_expanded(),
        Some(true)
    );
}
