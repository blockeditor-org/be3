use super::*;
use be_block_model::ObjectId;

/// Two people who group the same things at once make two groups, and all goes into the later.
#[test]
fn a_group_that_holds_nothing_is_not_there() {
    let (base, ids) = squares(3);
    let [one, two] = [1, 2].map(|id| {
        let id = Uuid::from_u128(id + 70);
        let ids = ids[..2].to_vec();
        Canvas::edit_in(&base, &InfiniteCanvasOperation::Group { id, ids })
    });
    let [first, second] = [71, 72].map(Uuid::from_u128);
    let both = edited(&base, [one, two]);
    let holds =
        |content: &CanvasContent, id: Uuid| content.tree().contains(ObjectId::from_uuid(id));
    assert!(holds(&both, first));
    assert_eq!(Canvas::ids(&both), [second, ids[0], ids[1], ids[2]]);
    assert_eq!(Canvas::entities(&both).len(), 4);
    assert!(CanvasReader::new(&both).entity(first).is_none());

    let one = vec![ids[0]];
    let next = canvas_run(&both, InfiniteCanvasOperation::Remove { ids: one });
    assert!(!holds(&next, first) && holds(&next, second));
    let place = InfiniteCanvasOperation::Place {
        ids: vec![second],
        holder: None,
        below: Some(ids[2]),
    };
    let next = canvas_run(&both, place);
    assert!(!holds(&next, first) && holds(&next, second));
}
