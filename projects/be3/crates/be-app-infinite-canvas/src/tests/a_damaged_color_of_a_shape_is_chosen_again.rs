use be_block_model::{Document, List, Misread, Model, ObjectId};
use be_type_infinite_canvas::{CanvasArea, CanvasHue, CanvasTone};

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RuinedCanvas {
    entities: List<RuinedEntity>,
}

/// An entity whose stroke color is a word.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RuinedEntity {
    shape: Option<CanvasShape>,
    position: CanvasPoint,
    area: CanvasArea,
    stroke_color: String,
}

/// Nothing is locked by what is lost already: the shape moves, and its color is chosen again.
#[test]
fn a_damaged_color_of_a_shape_is_chosen_again() {
    let id = Uuid::from_u128(1);
    let entity = RuinedEntity {
        shape: Some(CanvasShape::Rectangle),
        area: CanvasArea::centered(CanvasPoint::default(), CanvasPoint::new(180.0, 120.0)),
        stroke_color: "crimson".to_owned(),
        ..RuinedEntity::default()
    };
    let ruined = Document::new(&RuinedCanvas {
        entities: List::with_ids([(ObjectId::from_uuid(id), entity)]),
    });
    let mut editor = editor(&[]);
    editor.hold(
        None,
        CanvasContent::from_bytes(&ruined.to_bytes()).expect("the canvas reads"),
    );
    editor.run();
    let shown = editor.rect_of(&format!("infinite-canvas.entity.{id}"));
    editor.click(beui::Pos2::new(shown.left() + 1.0, shown.center().y));
    editor.key(beui::Key::ArrowRight, beui::Modifiers::NONE);
    editor.run();
    let [moved] = entities(&editor).try_into().unwrap();
    assert_eq!(moved.misread, Some(Misread::Damaged));
    assert!(moved.transform().center.x > 0.0);

    editor.click("infinite-canvas.style");
    editor.click("infinite-canvas.stroke.Red");
    let [colored] = entities(&editor).try_into().unwrap();
    assert_eq!(colored.misread, None);
    let red = CanvasColor::Palette {
        hue: CanvasHue::Red,
        tone: CanvasTone::Strong,
    };
    assert_eq!(colored.style.stroke_color, red);
}
