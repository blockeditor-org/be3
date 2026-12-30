use super::*;
use be_sdk_beui::BeuiRoot;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::{self, GraphCommand};
use be_type_infinite_canvas::CanvasShape;
use be_type_infinite_canvas::{Canvas, CanvasContent};

#[test]
fn a_slide_template_makes_a_canvas_with_its_placeholders() {
    let host = Host::default();
    let (creation, _open) = testing::creation(&host, "title-slide");

    let id = testing::at_once(PresentationRoot::create_block(creation)).unwrap();

    let (block_type, content) = host
        .take_graph_commands()
        .into_iter()
        .find_map(|command| match command {
            GraphCommand::Create {
                id: created,
                block_type,
                content: Some(content),
                ..
            } if created == id => Some((block_type, content.bytes)),
            _ => None,
        })
        .expect("the slide was created with content");
    assert_eq!(block_type, CanvasContent::CONTENT_TYPE);
    let entities = Canvas::entities(&CanvasContent::decode(&content).unwrap());
    let slide = entities
        .first()
        .filter(|entity| entity.is_frame())
        .expect("the slide is a frame beneath its placeholders");
    assert_eq!(
        (slide.transform().size.x, slide.transform().size.y),
        (960.0, 540.0)
    );
    let texts: Vec<_> = entities
        .into_iter()
        .filter(|entity| entity.shape == CanvasShape::Text)
        .collect();
    let placeholders: Vec<_> = texts.iter().map(|text| text.placeholder.clone()).collect();
    assert_eq!(placeholders, ["Title", "Subtitle"]);
    assert!(
        texts.iter().all(|text| text.text_style.wrap),
        "placeholders are areas that keep their box, not texts that fit their content"
    );

    let (unknown, _open) = testing::creation(&host, "no-such-slide");
    assert!(testing::at_once(PresentationRoot::create_block(unknown)).is_err());
}
