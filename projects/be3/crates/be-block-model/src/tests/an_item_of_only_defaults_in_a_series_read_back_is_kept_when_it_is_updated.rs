use super::*;
use crate::Series;

#[derive(Clone, Debug, Default, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct Point {
    x: i32,
    y: i32,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Path {
    points: Series<Point>,
}

/// A point at 0,0 holds nothing, and is one value whether it was drawn here or read back: an
/// update that adds a point sends that point alone, not all from the one at 0,0 on.
#[test]
fn an_item_of_only_defaults_in_a_series_read_back_is_kept_when_it_is_updated() {
    let mut points = vec![Point { x: 1, y: 2 }, Point::default(), Point { x: 0, y: 3 }];
    let drawn = Document::new(&Path {
        points: points.clone().into(),
    });
    let read = Document::<Path>::from_bytes(&drawn.to_bytes()).expect("the bytes decode");
    assert_eq!(*read.root().points, points[..]);

    points.push(Point { x: 4, y: 5 });
    let added = |document: &Document<Path>| {
        let held = document
            .series(ObjectId::ROOT, Path::POINTS)
            .expect("the path holds its points");
        match Path::POINTS.update(ObjectId::ROOT, held, &points) {
            Some(crate::Change::Series {
                op: SeqOp::Insert { items, .. },
                ..
            }) => items.len(),
            other => panic!("the update only adds: {other:?}"),
        }
    };
    assert_eq!(added(&drawn), 1);
    assert_eq!(added(&read), 1);
}
