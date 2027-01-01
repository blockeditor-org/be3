use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, NamedBlock, Search, SearchResults};

use super::*;

/// Enter links the file of just the name typed, but not one without a name, which is called what
/// its kind is, nor makes a kind that only holds what is typed inside a word.
#[test]
fn a_file_named_just_as_typed_comes_before_a_kind_so_called() {
    let named = Uuid::new_v4();
    let note = TEMPLATE_TYPE;
    for (typed, block_type, name, links) in [
        ("note", SHOWN_TYPE, "Note", true),
        ("note", note, "Note", false),
        ("not", SHOWN_TYPE, "Notary", false),
        ("ote", SHOWN_TYPE, "Otero", true),
    ] {
        let (mut fixture, _) = editor();
        fixture.test.catalog(catalog());
        let mut fixture = picking(&fixture, filter(), BlockParent::Root);
        fixture.settle();
        fixture.host.set_search(
            Search {
                text: typed.to_owned(),
                most: 50,
                ..Search::default()
            },
            SearchResults {
                names: vec![NamedBlock {
                    block_id: named,
                    block_type,
                    name: name.to_owned(),
                    parent: Some(BlockParent::Root),
                    folders: Vec::new(),
                    can_edit: true,
                }],
                searched: true,
                ..SearchResults::default()
            },
        );
        fixture.test.type_text(typed);
        fixture.settle();
        fixture.test.key(Key::Enter, Modifiers::NONE);
        fixture.settle();
        fixture.settle();
        let picked = fixture.test.take_picked().pop();
        let picked = picked.and_then(|picked| picked.ok().flatten());
        let linked = picked.is_some_and(|picked| picked.linked && picked.block_id == named);
        assert_eq!(linked, links, "{typed} with {name}");
    }
}
