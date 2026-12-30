use be_block_model::{Document, List, Misread, Model, ObjectId};
use be_type_infinite_canvas::CanvasArea;
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerCanvas {
    entities: List<NewerEntity>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub(super) struct NewerEntity {
    shape: Option<NewerShape>,
    position: CanvasPoint,
    area: CanvasArea,
}

/// As `CanvasShape`, with one more.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub(super) enum NewerShape {
    Rectangle,
    Ellipse,
    Diamond,
    Path,
    Freehand,
    Text,
    Image,
    Block,
    Editor,
    Frame,
    Raster,
    Group,
    Star,
}

/// An entity of a shape only a newer version knows stands as a dashed box where it is, among those
/// this one draws. It is selected like any, neither moved, copied nor unlocked, and deleted.
#[test]
fn an_entity_of_a_newer_version_is_a_box_that_says_so_and_can_only_be_deleted() {
    let (star, plain) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let entity = NewerEntity {
        shape: Some(NewerShape::Star),
        position: CanvasPoint::new(-120.0, 0.0),
        area: CanvasArea::centered(CanvasPoint::default(), CanvasPoint::new(180.0, 120.0)),
    };
    let newer = Document::new(&NewerCanvas {
        entities: List::with_ids([(ObjectId::from_uuid(star), entity)]),
    });
    let mut editor = editor(&[]);
    editor.hold(
        None,
        CanvasContent::from_bytes(&newer.to_bytes()).expect("the canvas reads"),
    );
    let mut ellipse = shaped(plain, CanvasShape::Ellipse);
    ellipse.set_transform(CanvasTransform::new(
        CanvasPoint::new(120.0, 0.0),
        CanvasPoint::new(180.0, 120.0),
        0.0,
    ));
    apply(
        &mut editor,
        InfiniteCanvasOperation::Add {
            entity: Box::new(ellipse),
            pixels: None,
        },
    );
    editor.run();
    let edge = |editor: &BeuiTest<CanvasRoot>| {
        let shown = editor.rect_of(&format!("infinite-canvas.entity.{star}"));
        beui::Pos2::new(shown.left() + 3.0, shown.center().y)
    };
    let at = edge(&editor);
    editor.click(at);
    editor.snapshot("an_entity_of_a_newer_version_is_a_box_that_says_so");

    let held = entities(&editor);
    assert_eq!(held[0].misread, Some(Misread::Newer));
    assert!(held[0].is_locked() && held[1].misread.is_none());
    editor.key(beui::Key::ArrowRight, beui::Modifiers::NONE);
    for command in ["unlock", "duplicate"] {
        editor.run_action(&format!("canvas.{command}"));
        editor.run();
        assert_eq!(entities(&editor), held, "{command} did something");
    }

    editor.click(at);
    editor.run_action("canvas.delete");
    editor.run();
    let left: Vec<Uuid> = entities(&editor).iter().map(|entity| entity.id).collect();
    assert_eq!(left, [plain]);
}
