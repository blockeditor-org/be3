use super::*;
use be_sdk_beui::be_block_content::be_block_model::RichText;
use be_sdk_beui::beui::Rect;
use be_type_infinite_canvas::{
    CanvasTextAlign, CanvasTextStyle, CanvasTextVerticalAlign, CanvasTextWeight,
};
use beui_text_editor_core::Value;
use beui_text_editor_core::schema::basic::{self, BOLD, HEADING, ITALIC, LINK, STRIKETHROUGH};

fn label(id: u128, at: (f32, f32), size: (f32, f32), text: &str) -> CanvasEntity {
    let mut label = shaped(Uuid::from_u128(id), CanvasShape::Text);
    label.set_transform(CanvasTransform::new(
        CanvasPoint::new(at.0, at.1),
        CanvasPoint::new(size.0, size.1),
        0.0,
    ));
    label.text = text.into();
    label
}

#[test]
fn a_text_nobody_writes_in_is_painted_as_its_text_area_draws_it() {
    let mut wrapped = label(
        1,
        (-220.0, -130.0),
        (150.0, 160.0),
        "Fox news\nThe quick brown fox jumps over the dog",
    );
    wrapped.text = RichText::new(
        "Fox news\nThe quick brown fox jumps over the dog",
        vec![
            basic::block(0..8, HEADING, Value::Int(2)),
            basic::mark(13..18, BOLD),
            basic::mark(19..24, ITALIC),
            basic::mark(25..28, STRIKETHROUGH),
        ],
    );
    wrapped.text_style = CanvasTextStyle {
        wrap: true,
        line_height: 1.5,
        ..CanvasTextStyle::default()
    };
    let mut ended = label(2, (20.0, -130.0), (220.0, 120.0), "To the end\nand bold");
    ended.text_style = CanvasTextStyle {
        alignment: CanvasTextAlign::Right,
        vertical_alignment: CanvasTextVerticalAlign::Bottom,
        weight: CanvasTextWeight::Bold,
        ..CanvasTextStyle::default()
    };
    let mut titled = card();
    titled.id = Uuid::from_u128(3);
    titled.center_at(CanvasPoint::new(-160.0, 90.0));
    titled.text = "A shape's own words".into();
    let mut full = card();
    full.id = Uuid::from_u128(4);
    full.set_transform(CanvasTransform::new(
        CanvasPoint::new(60.0, 90.0),
        CanvasPoint::new(90.0, 40.0),
        0.0,
    ));
    full.text = "More words than the box has room for, all told".into();
    let mut arrow = CanvasEntity::path(&[
        CanvasPoint::new(150.0, 60.0),
        CanvasPoint::new(260.0, 130.0),
    ])
    .with_id(Uuid::from_u128(5));
    arrow.text = "leads to".into();
    let written = [wrapped, ended, titled, full, arrow];
    let mut link = label(6, (0.0, 190.0), (160.0, 40.0), "A link");
    link.text = RichText::new(
        "A link",
        vec![basic::mark_value(2..6, LINK, Value::text("https://a.b"))],
    );
    let every: Vec<CanvasEntity> = written.iter().cloned().chain([link.clone()]).collect();

    let mut writer = editor(&every);
    let mut watcher = editor(&every);
    writer.presence_visible(true);
    writer.run();
    let area = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
        let field = format!("infinite-canvas.text.{id}");
        editor.document().find_test_id(&field).is_some()
    };
    let areas: Vec<bool> = every.iter().map(|text| area(&watcher, text.id)).collect();
    assert_eq!(
        areas,
        [false, false, false, false, false, true],
        "only what a text area alone draws has one"
    );
    let painted = drawn_words(&watcher);
    watcher.snapshot("a_text_nobody_writes_in_is_painted_as_its_text_area_draws_it");

    let mut held = BTreeMap::new();
    for text in &written {
        writer.double_click(format!("infinite-canvas.entity.{}", text.id));
        forward_presence(&mut writer, &mut watcher, &mut held);
        watcher.settle();
        assert!(area(&watcher, text.id), "a peer writes in {:?}", text.text);
        assert_eq!(drawn_words(&watcher), painted, "{:?}", text.text);
        writer.key(be_sdk_beui::beui::Key::Escape, Default::default());
        forward_presence(&mut writer, &mut watcher, &mut held);
    }

    let mut low = label(7, (-45.3, 0.0), (80.3, 61.7), "At the bottom of it");
    low.text_style = CanvasTextStyle {
        vertical_alignment: CanvasTextVerticalAlign::Bottom,
        ..CanvasTextStyle::default()
    };
    let mut middle = card();
    middle.id = Uuid::from_u128(8);
    middle.set_transform(CanvasTransform::new(
        CanvasPoint::new(45.6, 0.3),
        CanvasPoint::new(80.7, 50.9),
        0.0,
    ));
    middle.text = "In the middle of it".into();
    let mut near = editor(&[low.clone(), middle.clone()]);
    let band = near.content_rect().expect("the canvas reports its stage");
    near.set_view(
        Rect::from_center_size(band.center(), band.size() * 4.0),
        4.0,
    );
    near.settle();
    assert_eq!(near.label("editor.zoom"), "400%");
    let painted = drawn_words(&near);
    for text in [&low, &middle] {
        let item = format!("infinite-canvas.entity.{}", text.id);
        let document = near.document();
        let node = document.find_test_id(&item).expect("it is there");
        let told = document.accessibility.get(&node).expect("it is told of");
        let words = text.text.to_str_lossy();
        assert_eq!(format!("{:?}", told.role()), "Label");
        assert_eq!(told.value(), Some(&*words));
        drop(document);
        near.double_click(&*item);
        assert!(area(&near, text.id));
        assert_eq!(drawn_words(&near), painted, "{:?} at 400%", text.text);
        near.key(be_sdk_beui::beui::Key::Escape, Default::default());
    }
}
