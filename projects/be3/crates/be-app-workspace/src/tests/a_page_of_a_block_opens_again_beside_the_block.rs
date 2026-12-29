use super::*;

fn show_page(fixture: &mut Fixture, block: Uuid) {
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest {
                block_id: block,
                block_type: SHOWN_TYPE,
                via: None,
                editor: Some(PAGE_EDITOR),
                at: None,
                keyboard: false,
            },
            from: Some(block),
        }),
    ));
    fixture.settle();
    fixture.test.settle();
}

const PAGE_EDITOR: Uuid = Uuid::from_u128(0x3a_0201);

/// A page of a block, in an editor the block named, is a document of its own: closed, it is
/// listed and opens though the block is open, and once.
#[test]
fn a_page_of_a_block_opens_again_beside_the_block() {
    let (mut fixture, opened) = profiled(None);
    let info = be_sdk_beui::BlockInfo::new(opened, SHOWN_TYPE, BlockParent::Root);
    fixture.test.store().add_block(info);
    show(&mut fixture, opened, None);
    show_page(&mut fixture, opened);
    let page = |fixture: &mut Fixture| {
        let kept = kept_recent(fixture);
        let documents = kept.tabs().flat_map(|tab| tab.documents.clone());
        let pages: Vec<_> = documents.filter(|held| held.page).collect();
        assert_eq!(pages.len(), 1);
        pages[0].view.block().expect("it has a view")
    };
    let view = page(&mut fixture);
    close_tab(&mut fixture, "3");
    let open = |fixture: &mut Fixture| {
        let kept = kept_recent(fixture).open;
        kept.iter().map(|tab| tab.documents.len()).sum::<usize>()
    };
    assert_eq!(open(&mut fixture), 1);
    for _ in 0..2 {
        show(&mut fixture, view, Some(SESSION));
        fixture.test.settle();
        assert_eq!(open(&mut fixture), 2);
        assert_eq!(page(&mut fixture), view);
    }
}
