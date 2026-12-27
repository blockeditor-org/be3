use super::*;
use crate::{BlockMove, MovedBlock};

/// An undo that comes to a group named as a move's edits nothing: it says which move, whose step
/// here is then taken back and made again by its name, from under what came after it too.
#[test]
fn a_group_of_a_move_steps_with_the_move() {
    let mut desk = Desk::default();
    let moved = BlockMove {
        id: Uuid::from_u128(1),
        blocks: vec![MovedBlock {
            block: Uuid::from_u128(2),
            parent: None,
        }],
        from: None,
        to: Some(Uuid::from_u128(3)),
    };
    desk.begin(1, 0, GestureKind::Group(Some(moved.clone())));
    desk.set(1, Some(0), 1, 10);
    desk.set(1, Some(0), 2, 20);
    desk.commit(1, 0);
    let both = [(1, 10), (2, 20)];

    let stepped = desk.history.undo(&desk.written);
    assert_eq!(stepped.moved, Some(moved.clone()));
    assert!(stepped.operations.is_empty());
    for (undone, shown) in [(true, &[][..]), (false, &both)] {
        let operations = desk
            .history
            .step_move(&desk.written, moved.id, undone, &[])
            .expect("a step of it");
        for operation in operations {
            desk.written.apply(&operation);
        }
        assert_eq!(desk.visible(), shown);
    }

    desk.set(1, None, 3, 30);
    let operations = desk
        .history
        .step_move(&desk.written, moved.id, true, &[])
        .expect("a step of it");
    for operation in operations {
        desk.written.apply(&operation);
    }
    assert_eq!(desk.visible(), [(3, 30)]);
}
