use super::*;

#[test]
fn a_tab_another_device_wrote_over_is_kept_as_it_is_closed() {
    let (mut fixture, opened) = profiled(None);
    let second = Uuid::new_v4();
    show(&mut fixture, opened, None);
    show(&mut fixture, second, None);
    let view = view_of(&mut fixture, second);
    let parent = |fixture: &Fixture| {
        let info = fixture.test.store().block(view);
        info.expect("the view was a block").parent
    };
    let session = parent(&fixture);
    assert!(matches!(session, Some(BlockParent::Block(_))));

    let mut detached = fixture.test.store().block(view).expect("it was made");
    detached.parent = Some(BlockParent::Detached);
    fixture.test.store().add_block(detached);
    fixture.settle();
    fixture.test.settle();
    assert_eq!(
        parent(&fixture),
        session,
        "a view that is open is the session's again, whoever had no room for it"
    );

    let theirs = be_sdk_beui::Recent::default();
    let edit = profile(&mut fixture)
        .set_view_state(None, Some(&theirs), 1, Uuid::from_u128(0x3a_0004))
        .expect("it is written")
        .expect("it is another");
    fixture.test.edit::<EditorViewContent>(None, &edit);
    fixture.settle();
    assert_eq!(kept_recent(&mut fixture), theirs);

    close_tab(&mut fixture, "3");
    assert_eq!(recent(&mut fixture), [vec![opened], vec![second]]);
    assert_eq!(view_of(&mut fixture, second), view);
    assert_eq!(parent(&fixture), session);
}
