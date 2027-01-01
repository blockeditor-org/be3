use std::collections::BTreeMap;

use be_block_model::{BlockRef, Document, List, Map, Misread, Model, ObjectId};
use be_sdk_beui::beui::clipboard::formats;
use be_sdk_beui::beui::{Key, Modifiers, PointerButton, Vec2, pos2};
use be_type_database::database::DatabaseValue;
use be_type_infinite_canvas::CanvasArea;
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimedCanvas {
    entities: List<TimedEntity>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimedEntity {
    shape: Option<CanvasShape>,
    position: CanvasPoint,
    area: CanvasArea,
    components: List<TimedComponent>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct TimedComponent {
    schema: Option<BlockRef>,
    values: Map<Uuid, TimedValue>,
}

/// As `DatabaseValue`, with one more.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum TimedValue {
    String(String),
    Number(f64),
    Enum(Uuid),
    Block(Uuid),
    Boolean(bool),
    Color(u32),
    Datetime(i64),
    Relation(u32),
    Links(u32),
    Date(i64),
    LocalDateTime(i64),
    Duration(u32),
}

/// An entity one of whose components holds a value only a newer version reads would lose it in a
/// copy, so it is neither cut, copied, duplicated nor carried to another canvas, with others or
/// alone. In its own it moves, and is edited, as any.
#[test]
fn an_entity_with_a_value_of_a_newer_version_is_never_copied_short() {
    let (short, whole) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let (schema, name, spent) = (
        Uuid::from_u128(21),
        Uuid::from_u128(22),
        Uuid::from_u128(23),
    );
    let entity = TimedEntity {
        shape: Some(CanvasShape::Ellipse),
        position: CanvasPoint::new(-120.0, 0.0),
        area: CanvasArea::centered(CanvasPoint::default(), CanvasPoint::new(120.0, 120.0)),
        components: [TimedComponent {
            schema: Some(BlockRef(schema)),
            values: [
                (name, TimedValue::String("Sun".into())),
                (spent, TimedValue::Duration(90)),
            ]
            .into_iter()
            .collect(),
        }]
        .into_iter()
        .collect(),
    };
    let newer = Document::new(&TimedCanvas {
        entities: List::with_ids([(ObjectId::from_uuid(short), entity)]),
    });
    let mut editor = editor(&[]);
    editor.hold(
        None,
        CanvasContent::from_bytes(&newer.to_bytes()).expect("the canvas reads"),
    );
    let mut ellipse = shaped(whole, CanvasShape::Ellipse);
    ellipse.set_transform(CanvasTransform::new(
        CanvasPoint::new(120.0, 0.0),
        CanvasPoint::new(120.0, 120.0),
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
    editor.click("infinite-canvas.dock.tool.Cursor");
    let held = entities(&editor);
    let component = &held[0].components[0];
    assert_eq!(component.unread, BTreeMap::from([(spent, Misread::Newer)]));
    assert!(!held[0].is_locked(), "the rest of it is edited as ever");

    // A press on its edge selects it, and in its own canvas it moves as any.
    let shown = editor.rect_of(&format!("infinite-canvas.entity.{short}"));
    let alone = pos2(shown.left() + 3.0, shown.center().y);
    // A press elsewhere first, so that two of them never make a double click.
    let select = |editor: &mut BeuiTest<CanvasRoot>| {
        editor.click(alone + Vec2::new(0.0, 200.0));
        editor.click(alone);
    };
    select(&mut editor);
    editor.key(Key::ArrowRight, Modifiers::NONE);
    editor.run();
    let moved = entities(&editor)[0].transform().center.x;
    assert!(moved > held[0].transform().center.x);
    editor.key(Key::ArrowLeft, Modifiers::NONE);
    editor.run();
    assert_eq!(entities(&editor), held);

    // Cut with another, the other alone goes, and is pasted again.
    select(&mut editor);
    editor.run_action("canvas.select-all");
    editor.run();
    editor.key(Key::X, Modifiers::CTRL);
    let items = editor.take_copied(formats::CANVAS_ITEMS);
    let [item] = &items[..] else {
        panic!("the other is cut: {items:?}");
    };
    editor.run();
    assert_eq!(entities(&editor), held[..1]);
    editor.hover(alone + Vec2::new(0.0, 200.0));
    editor.step(vec![be_sdk_beui::beui::Input::Paste(item.clone())]);
    editor.run();
    let after = entities(&editor);
    assert_eq!(after.len(), 2);
    assert_eq!(after[0], held[0]);
    assert!(after[1].components.is_empty());
    let held = after;

    for (key, copied) in [(Key::C, "copied"), (Key::X, "cut")] {
        select(&mut editor);
        editor.key(key, Modifiers::CTRL);
        assert!(
            editor.take_copied(formats::CANVAS_ITEMS).is_empty(),
            "it was {copied}"
        );
        let told = editor.take_reported_failures();
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].contains("can't be copied"));
        assert_eq!(entities(&editor), held);
    }
    select(&mut editor);
    editor.run_action("canvas.duplicate");
    editor.run();
    assert_eq!(entities(&editor), held);

    // Dragged with Alt, no copy of it is made.
    editor.click(alone + Vec2::new(0.0, 200.0));
    editor.hold_modifiers(Modifiers::ALT);
    editor.down(alone, PointerButton::Primary);
    editor.hover(alone + Vec2::new(0.0, 60.0));
    editor.up(alone + Vec2::new(0.0, 60.0), PointerButton::Primary);
    editor.hold_modifiers(Modifiers::NONE);
    editor.run();
    assert_eq!(entities(&editor), held);

    // Dragged out of the canvas, it goes nowhere.
    editor.click(alone + Vec2::new(0.0, 200.0));
    editor.down(alone, PointerButton::Primary);
    editor.hover(alone + Vec2::new(40.0, 0.0));
    editor.hover(pos2(-20.0, alone.y));
    let drags = editor.take_drags();
    assert!(drags.iter().all(Option::is_none), "{drags:?}");
    editor.up(alone, PointerButton::Primary);
    editor.run();
    assert_eq!(entities(&editor), held);

    // In its own canvas it is edited, and keeps what is not read.
    let mut edited = held[0].clone();
    edited.shift(CanvasPoint::new(-10.0, 0.0));
    (edited.components[0].values).insert(name, DatabaseValue::String("Moon".into()).into());
    let update = InfiniteCanvasOperation::Update {
        entities: vec![edited.clone()],
    };
    apply(&mut editor, update);
    editor.run();
    assert_eq!(entities(&editor)[0], edited);
}
