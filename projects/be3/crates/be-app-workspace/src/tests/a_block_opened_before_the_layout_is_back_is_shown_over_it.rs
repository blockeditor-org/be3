use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

#[test]
fn a_block_opened_before_the_layout_is_back_is_shown_over_it() {
    let (mut first, kept) = profiled(None);
    show(&mut first, kept, None);
    let layout = profile(&mut first).stored(SavedLayout::ID).cloned();
    let layout = layout.expect("the layout is saved in the profile");

    let workspace = Uuid::from_u128(0x3a_0001);
    let host = Host::default();
    host.set_editable(true);
    host.set_view_block(Some(workspace));
    let editor = open(&host, workspace);
    let mut fixture = Fixture::<WorkspaceUiRoot>::new(BeuiTest::new(editor), host);
    let linked = Uuid::from_u128(0x3a_0009);
    show(&mut fixture, linked, None);
    let mut saved = EditorView::document(None);
    let edit = saved
        .root()
        .put_stored(SavedLayout::ID, Some(&layout), 1, Uuid::nil());
    saved.apply(&edit);
    fixture.test.hold(None, saved);
    fixture.settle();

    let [kept, opened] = fixture.tab_closes()[..] else {
        panic!("the tab kept is back too");
    };
    let (kept, opened) = (kept.center(), opened.center());
    assert!(
        kept.y == opened.y && kept.x < opened.x,
        "behind the one opened, in its pane: {kept:?} and {opened:?}"
    );
    assert_eq!(fixture.focused(), Some(linked));
    assert!(fixture.shown().contains(&linked), "{:?}", fixture.shown());
}
