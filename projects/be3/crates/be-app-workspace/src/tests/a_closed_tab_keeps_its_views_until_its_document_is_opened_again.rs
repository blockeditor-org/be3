use super::*;

#[test]
fn a_closed_tab_keeps_its_views_until_its_document_is_opened_again() {
    let (mut fixture, opened) = profiled(None);
    let second = Uuid::new_v4();
    show(&mut fixture, opened, None);
    show(&mut fixture, second, None);
    assert_eq!(recent(&mut fixture), [vec![second], vec![opened]]);
    let view = view_of(&mut fixture, second);

    close_tab(&mut fixture, "3");
    assert_eq!(
        recent(&mut fixture),
        [vec![opened], vec![second]],
        "a closed tab comes after the open ones"
    );
    assert_eq!(view_of(&mut fixture, second), view);
    let info = fixture.test.store().block(view);
    assert!(
        matches!(
            info.expect("the view was a block").parent,
            Some(BlockParent::Block(_))
        ),
        "its view stays in the session, holding what its editor kept there, such as where a text \
         was scrolled to"
    );
    let layout = profile(&mut fixture).stored(SavedLayout::ID).cloned();
    assert!(
        !layout.expect("saved").references().contains(&view),
        "the layout has it no more"
    );

    show(&mut fixture, second, None);
    let layout = profile(&mut fixture).stored(SavedLayout::ID).cloned();
    assert!(
        layout.expect("saved").references().contains(&view),
        "opened again, as from the files, it has that view"
    );
    assert_eq!(recent(&mut fixture), [vec![second], vec![opened]]);
}
