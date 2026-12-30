use super::*;

#[test]
fn formats_name_their_blocks_only_in_refs() {
    let (first, second, canvas) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
    let block = |id, container: Option<Uuid>| ClipBlock {
        id,
        organization: None,
        block_type: Uuid::from_u128(9),
        title: "Notes".to_owned(),
        listed_in: container.map(|container| ListedIn {
            container,
            linked: true,
        }),
    };
    let blocks = Blocks {
        blocks: vec![block(first, None), block(second, Some(canvas))],
    };
    let mut item = blocks.to_item();
    assert_eq!(item.refs, vec![first, second, canvas]);
    assert_eq!(item.decode::<Blocks>(), Some(blocks.clone()));

    let [moved, other, within] = [4, 5, 6].map(Uuid::from_u128);
    item.refs = vec![moved, other, within];
    assert_eq!(
        item.decode::<Blocks>(),
        Some(Blocks {
            blocks: vec![block(moved, None), block(other, Some(within))],
        }),
        "the data holds no id: whoever translates the refs translates the blocks"
    );
    item.refs.pop();
    assert_eq!(item.decode::<Blocks>(), None, "refs that do not fit fail");

    let items = CanvasItems {
        canvas,
        blocks: vec![second],
        entities: b"[]".to_vec(),
    };
    let item = items.to_item();
    assert_eq!(item.refs, vec![canvas, second]);
    assert_eq!(item.decode::<CanvasItems>(), Some(items));

    let stored = ClipItem::from_stored(formats::CANVAS_ITEMS, &item.stored());
    assert_eq!(
        stored,
        Some(item),
        "a system clipboard's custom type keeps the refs"
    );
}
