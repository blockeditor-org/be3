use be_sdk_beui::PagePlace;

use super::*;

const PAGE_EDITOR: Uuid = Uuid::from_u128(0x3a_0201);

/// The view of each child that shows `block` in the page's editor.
fn pages(fixture: &Fixture, block: Uuid) -> Vec<Option<Uuid>> {
    let children = fixture.test.children();
    let views = children.iter().filter_map(|placed| match placed.content {
        ChildContent::Block {
            block_id,
            view_block,
            editor: Some(PAGE_EDITOR),
            ..
        } if block_id == block => Some(view_block),
        _ => None,
    });
    views.collect()
}

#[test]
fn a_page_over_another_shares_its_view_and_is_in_none_of_the_tabs_shown_last() {
    let (mut fixture, opened) = profiled_sized(Some(Vec2::new(1100.0, 720.0)), None);
    let info = be_sdk_beui::BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    fixture.test.store().add_block(info);
    show(&mut fixture, opened, None);
    let own = child_of(&fixture, opened);
    let view = view_of(&mut fixture, opened);

    for _ in 0..2 {
        show_page(
            &mut fixture,
            opened,
            PAGE_EDITOR,
            PagePlace::Over,
            Some(own),
        );
        assert_eq!(pages(&fixture, opened), [Some(view)], "once, on its view");
        assert_eq!(recent(&mut fixture), [vec![opened]]);
        assert_eq!(fixture.focused(), Some(opened), "the document is the focus");
        assert_eq!(fixture.open_tabs(), 1, "one tab holds both");
        show(&mut fixture, opened, None);
        fixture.test.settle();
        assert_eq!(
            pages(&fixture, opened),
            [],
            "the document opened again goes back to it"
        );
    }

    show_page(&mut fixture, opened, PAGE_EDITOR, PagePlace::Tab, Some(own));
    let [Some(another)] = pages(&fixture, opened)[..] else {
        panic!("the page shows in a tab of its own");
    };
    assert_ne!(another, view, "which has a view of its own");
    assert_eq!(fixture.open_tabs(), 2);
    show(&mut fixture, opened, None);
    let own = child_of(&fixture, opened);
    show_page(
        &mut fixture,
        opened,
        PAGE_EDITOR,
        PagePlace::Over,
        Some(own),
    );
    assert_eq!(
        pages(&fixture, opened),
        [Some(view)],
        "and is another page than the one over the document"
    );
}
