use super::*;

fn show(
    fixture: &mut Fixture,
    (block_id, block_type): (Uuid, Uuid),
    via: Option<Uuid>,
    from: Option<be_sdk_beui::ChildId>,
) {
    fixture.host.request(be_sdk_beui::ShellRequest::Show(
        be_sdk_beui::ShowRequest::Block(be_sdk_beui::ShowBlock {
            open: be_sdk_beui::OpenRequest {
                via,
                ..be_sdk_beui::OpenRequest::of(block_id, block_type)
            },
            from,
        }),
    ));
    fixture.settle();
    fixture.test.settle();
}

fn closes(fixture: &Fixture, kind: &str) -> Vec<String> {
    let ids = fixture.test.test_ids();
    let ids = ids.iter().map(|(id, _)| id.to_owned());
    ids.filter(|id| id.starts_with(kind) && id.ends_with(".close"))
        .collect()
}

#[test]
fn a_closed_window_opens_again_with_its_documents() {
    let mut fixture = Fixture::new();
    fixture.settle();
    let (letter, reply) = (Uuid::new_v4(), Uuid::new_v4());
    for block in [letter, reply] {
        let info = be_sdk_beui::BlockInfo::new(block, SHOWN_TYPE, be_sdk_beui::BlockParent::Root);
        fixture.test.store().add_block(info);
    }
    show(&mut fixture, (letter, SHOWN_TYPE), None, None);
    let children = fixture.test.children();
    let placed = children.iter().find(|placed| {
        matches!(placed.content, ChildContent::Block { block_id, .. } if block_id == letter)
    });
    let from = placed.expect("the letter is placed").child;
    show(&mut fixture, (reply, SHOWN_TYPE), None, Some(from));
    let was = fixture.placed_blocks();
    assert_eq!(was.len(), 1, "a link opens in the window it is in");
    assert_eq!(closes(&fixture, "dock.tab.").len(), 2);

    let window = closes(&fixture, "dock.block.");
    assert_eq!(window.len(), 1, "the window closes from its bar");
    fixture.test.click(window[0].clone());
    fixture.settle();
    fixture.test.settle();
    assert_eq!(fixture.placed_blocks(), []);

    let view = was[0].1.expect("it has a view");
    let session = fixture.test.editor().view_block();
    let kind = be_sdk_beui::be_block_content::VIEW_TYPE;
    show(&mut fixture, (view, kind), session, None);
    let shown = fixture.placed_blocks();
    assert_eq!(shown.len(), 1);
    assert_eq!((shown[0].0, shown[0].1), (was[0].0, was[0].1));
    assert_eq!(closes(&fixture, "dock.tab.").len(), 2, "both are open");
}
