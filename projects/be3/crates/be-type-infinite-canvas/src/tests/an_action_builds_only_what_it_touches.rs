use be_block_content::{ChildChange, Edit, ObjectId, Root};
use be_type_database::database::{Database, DatabaseContent, DatabaseRow, DatabaseValue, RowRef};
use uuid::Uuid;

use super::{ALLOCATIONS, edited};
use crate::{
    Canvas, CanvasContent, CanvasEntity, CanvasPoint, CanvasProfile, CanvasShape, CanvasTransform,
    InfiniteCanvasOperation,
};
use be_type_database::database::Made;

const DATABASE: Uuid = Uuid::from_u128(1);
const SHOWN: Uuid = Uuid::from_u128(2);
const TEXT: Uuid = Uuid::from_u128(3);
const LINK: Uuid = Uuid::from_u128(4);
const BLOCK: Uuid = Uuid::from_u128(5);

/// How many allocations each of `actions` makes on `content`, whose index of references is
/// built already, as it is once something asked for it.
fn costs<C>(content: &C, actions: &[fn(&C) -> Edit]) -> Vec<usize> {
    let cost = |action: &fn(&C) -> Edit| {
        let before = ALLOCATIONS.get();
        let edit = action(content);
        let cost = ALLOCATIONS.get() - before;
        assert!(!edit.0.is_empty());
        cost
    };
    actions.iter().map(cost).collect()
}

// The database's actions are tested here too: this crate has the allocator that counts.

/// The second row links to the first and shows `SHOWN`; the others hold a text.
fn database(rows: usize) -> DatabaseContent {
    let made: Vec<_> = (0..rows)
        .map(|row| {
            Database::add_row(
                Made::default(),
                [(TEXT, DatabaseValue::String(format!("row {row}")))],
            )
        })
        .collect();
    let (first, second) = (made[0].0, made[1].0);
    let target = RowRef {
        database: DATABASE,
        row: first.as_uuid(),
    };
    let database = edited(
        &DatabaseContent::default(),
        made.into_iter().map(|(_, edit)| edit),
    );
    let database = edited(
        &database,
        [
            Database::link(second, LINK, target),
            Database::set_value(second, BLOCK, Some(&DatabaseValue::Block(SHOWN))),
        ],
    );
    database.block_refs();
    database
}

fn row(database: &DatabaseContent, index: usize) -> ObjectId {
    database.ids(ObjectId::ROOT, Database::ROWS)[index]
}

/// The second item shows `SHOWN`.
fn canvas(items: usize) -> CanvasContent {
    let canvas = Canvas::with_entities((0..items).map(|item| {
        let (shape, block) = match item {
            1 => (CanvasShape::Editor, Some(SHOWN)),
            _ => (CanvasShape::Rectangle, None),
        };
        let mut entity = CanvasEntity::new(shape, CanvasTransform::default());
        entity.id = Uuid::from_u128(item as u128 + 1);
        entity.block = block;
        entity
    }));
    let canvas = CanvasContent::new(&canvas);
    canvas.block_refs();
    canvas
}

#[test]
fn an_action_builds_only_what_it_touches() {
    let in_a_database: [fn(&DatabaseContent) -> Edit; 7] = [
        |held| {
            Database::set_cell(
                held,
                Made::default(),
                1,
                TEXT,
                Some(DatabaseValue::Number(1.0).into()),
            )
        },
        |held| Database::set_cell(held, Made::default(), 1, TEXT, None),
        |held| {
            let past = held.ids(ObjectId::ROOT, Database::ROWS).len();
            Database::set_cell(
                held,
                Made::default(),
                past,
                TEXT,
                Some(DatabaseValue::Number(1.0).into()),
            )
        },
        |held| {
            let second = row(held, 1);
            let read = held.read::<DatabaseRow>(second).unwrap();
            read.set_links(second, LINK, &[])
        },
        |held| Database::remove_row_and_links(held, DATABASE, &[], row(held, 0)),
        |held| Database::child_edit(held, ChildChange::Delete(SHOWN), 0).unwrap(),
        |held| {
            let (old, new) = (DATABASE, Uuid::from_u128(9));
            Database::child_edit(held, ChildChange::Replace { old, new }, 0).unwrap()
        },
    ];
    assert_eq!(
        costs(&database(16), &in_a_database),
        costs(&database(2_000), &in_a_database)
    );

    let on_a_canvas: [fn(&CanvasContent) -> Edit; 4] = [
        |held| Canvas::set_profile(held, CanvasProfile::Vector),
        |held| {
            let mut entity = held
                .read::<crate::Entity>(ObjectId::from_uuid(Uuid::from_u128(1)))
                .and_then(|entity| entity.view(ObjectId::from_uuid(Uuid::from_u128(1))))
                .unwrap();
            entity.shift(CanvasPoint::new(1.0, 0.0));
            let entities = vec![entity];
            Canvas::edit_in(held, &InfiniteCanvasOperation::Update { entities })
        },
        |held| {
            let ids = vec![Uuid::from_u128(1)];
            Canvas::edit_in(held, &InfiniteCanvasOperation::Remove { ids })
        },
        |held| Canvas::child_edit(held, ChildChange::Delete(SHOWN), 0).unwrap(),
    ];
    assert_eq!(
        costs(&canvas(16), &on_a_canvas),
        costs(&canvas(2_000), &on_a_canvas)
    );
}
