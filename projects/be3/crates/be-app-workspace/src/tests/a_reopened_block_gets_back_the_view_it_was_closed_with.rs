use super::*;

#[test]
fn a_reopened_block_gets_back_the_view_it_was_closed_with() {
    let (mut fixture, opened) = profiled(None);
    show(&mut fixture, opened, None);
    let view = profile(&mut fixture)
        .stored(SavedLayout::ID)
        .expect("saved")
        .references()[0];

    fixture.close_active_tab();

    let info = fixture
        .test
        .store()
        .block(view)
        .expect("the view was a block");
    assert!(
        matches!(info.parent, Some(BlockParent::Block(_))),
        "a closed tab's view stays in the session, holding what its editor kept there, such as \
         where a text was scrolled to"
    );
    let layout = profile(&mut fixture)
        .stored(SavedLayout::ID)
        .cloned()
        .expect("saved");
    assert!(
        layout.references().is_empty(),
        "no tab's view is referenced"
    );
    let closed = profile(&mut fixture)
        .stored(ClosedViews::ID)
        .cloned()
        .expect("the closed views are saved");
    assert_eq!(
        closed.references(),
        vec![view],
        "the session lists it among its closed views"
    );

    show(&mut fixture, opened, None);
    let layout = profile(&mut fixture)
        .stored(SavedLayout::ID)
        .cloned()
        .expect("saved");
    assert_eq!(
        layout.references(),
        vec![view],
        "opening the block again, as from the files list after going back, uses that view"
    );
    let closed = profile(&mut fixture)
        .stored(ClosedViews::ID)
        .cloned()
        .expect("saved");
    assert!(
        closed.references().is_empty(),
        "an open view is not a closed one"
    );
}
