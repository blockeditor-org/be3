use super::*;
use crate::image::{Image, ImageFit};
use crate::native::Pictured;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::Picture;

#[test]
fn a_picture_paints_the_image_it_is_given() {
    let _root = crate::reactive::RootScope::new();
    let picture = NodeRef::new();
    let image = Image::from_rgba(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]);
    let painted = image.clone();
    let document = build_node(move || {
        view! {
            <Frame width=40.0 height=40.0>
                <Picture @node_ref={&picture} image={Some(painted)} fit=ImageFit::Contain />
            </Frame>
        }
    });

    let mut harness = Harness::new(document);
    let output = harness.frame(Vec::new());

    let rect = harness.rect(picture.get());
    assert_eq!(rect.size(), Vec2::new(40.0, 40.0));
    let drawn: Vec<_> = output
        .main()
        .shapes()
        .iter()
        .filter_map(|shape| match shape {
            crate::painter::Shape::Image {
                rect,
                image: Pictured::Image(image),
                ..
            } => Some((*rect, image.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(drawn.len(), 1, "the picture paints its image once");
    assert_eq!(drawn[0].1, image);
    assert_eq!(
        drawn[0].0,
        Rect::from_min_size(pos2(0.0, 10.0), Vec2::new(40.0, 20.0)),
        "a contained image keeps its shape inside the box"
    );
}
