use super::*;
use crate::reactive::*;
use crate::styled::{Detent, ModalSheet, Scroll};
use crate::unstyled::SheetRoom;

/// The list goes to the row first, so the sheet around it, which shows all of the list, has nothing
/// left to bring into view.
#[test]
fn a_row_brought_into_view_in_a_list_that_shows_moves_no_scroll_around_it() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(|| {
        let room = SheetRoom::new();
        view! {
            <ModalSheet open=true detent=Detent::Full room on_dismiss={|| {}}>||
                <Frame height={move || crate::Extent::px(room.at(0.9))}>
                    <List spacing=0.0>
                        <Frame @test_id="field" height=40.0 />
                        <ListItem grow=1.0>
                            <Scroll @test_id="inner">
                                <List spacing=0.0>
                                    <ForEach value={indices(40)}>|index: usize|
                                        <Frame @test_id={format!("row.{index}")} height=50.0 />
                                    </ForEach>
                                </List>
                            </Scroll>
                        </ListItem>
                    </List>
                </Frame>
            </ModalSheet>
        }
    });
    let mut harness = Harness::sized(document, PHONE_VIEWPORT);
    harness.settle();
    let rect = |harness: &Harness, id: &str| harness.rect(harness.find(id));
    let field = rect(&harness, "field");
    for index in [20, 39, 0] {
        let row = harness.find(&format!("row.{index}"));
        with_installed(harness.document_mut(), || row.reveal());
        harness.settle();
        let shown = rect(&harness, "inner").contains_rect(harness.rect(row));
        assert!(shown, "row {index} is at {:?}", harness.rect(row));
        assert_eq!(rect(&harness, "field"), field);
    }
}
