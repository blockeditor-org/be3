use super::*;

/// Both come before the shell saves its layout, so the tab is in none shown last.
#[test]
fn a_tab_closed_as_soon_as_it_opened_leaves_no_view() {
    let (mut fixture, _) = profiled(None);
    let block = Uuid::new_v4();
    let before = fixture.test.store().created();
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest {
                block_id: block,
                block_type: SHOWN_TYPE,
                via: None,
                editor: None,
                at: None,
                keyboard: false,
            },
            from: None,
        }),
    ));
    fixture.host.request(be_sdk_beui::ShellRequest::Dialog(
        block,
        be_sdk_beui::ShellDialog::Close,
    ));
    fixture.settle();
    fixture.test.settle();
    let mut created = fixture.test.store().created();
    created.retain(|view| !before.contains(view));
    let listed = kept_recent(&mut fixture);
    let listed: Vec<Uuid> = listed
        .tabs()
        .flat_map(|tab| &tab.documents)
        .filter_map(|held| held.view.block())
        .collect();
    for view in created {
        let info = fixture.test.store().block(view).expect("it was made");
        assert!(
            listed.contains(&view) || info.parent == Some(BlockParent::Detached),
            "a view is of a tab that opens again, or goes"
        );
    }
}
