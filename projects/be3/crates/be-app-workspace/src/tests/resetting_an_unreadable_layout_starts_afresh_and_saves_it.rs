use super::*;

#[test]
fn resetting_an_unreadable_layout_starts_afresh_and_saves_it() {
    let (mut fixture, opened) = profiled(Some(unreadable_layout()));

    fixture.test.click("workspace.layout.reset");
    fixture.settle();

    assert!(
        !fixture.test.shown("workspace.layout.reset"),
        "the notice closes"
    );
    let layout = profile(&mut fixture)
        .stored(SavedLayout::ID)
        .cloned()
        .expect("a layout is saved");
    assert_ne!(
        layout,
        unreadable_layout(),
        "the fresh layout is saved over it"
    );
    assert!(
        layout.references().is_empty(),
        "no tab's view is referenced"
    );
    assert!(
        profile(&mut fixture).stored(FilesView::ID).is_some(),
        "the files view is kept beside the layout"
    );

    show(&mut fixture, opened, None);
    let (reopened, _) = profiled(profile(&mut fixture).stored(SavedLayout::ID).cloned());
    assert!(
        !reopened.test.shown("workspace.layout.reset"),
        "the saved layout reads back"
    );
    assert_eq!(
        reopened.open_tabs(),
        1,
        "the tab opened after the reset comes back"
    );
}
