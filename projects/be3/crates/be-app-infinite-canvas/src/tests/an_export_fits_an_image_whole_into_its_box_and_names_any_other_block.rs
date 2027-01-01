use super::*;
use be_sdk_beui::beui::clipboard::formats;
use be_type_example_counter::CounterContent;
use be_type_image::{BlobFile as _, ImageFile};

/// An image is drawn as on the canvas, with nothing where it leaves room. What pictures of any other
/// block a device has is its own affair, so an export has its name.
#[test]
fn an_export_fits_an_image_whole_into_its_box_and_names_any_other_block() {
    let (image, counter) = (Uuid::from_u128(100), Uuid::from_u128(101));
    let card = |id: u128, x: f32, block: Uuid| {
        let mut card = placed(id, CanvasShape::Block, CanvasPoint::new(x, 0.0));
        card.set_size(CanvasPoint::new(200.0, 200.0));
        card.block = Some(block);
        card.style.stroke_color = CanvasColor::Rgba {
            red: 1,
            green: 2,
            blue: 3,
            alpha: 255,
        };
        card
    };
    let canvas = Canvas::with_entities([card(1, -100.0, image), card(2, 100.0, counter)]);
    let mut named = BlockInfo::new(counter, CounterContent::CONTENT_TYPE, BlockParent::Root);
    named.set_name("How often it rained");
    let known = [
        BlockInfo::new(image, ImageContent::CONTENT_TYPE, BlockParent::Root),
        named,
    ];
    let mut editor = open(&canvas, false, &known);
    let mut red = Vec::new();
    image::RgbImage::from_pixel(40, 20, image::Rgb([250, 0, 0]))
        .write_to(&mut std::io::Cursor::new(&mut red), image::ImageFormat::Png)
        .expect("a picture is encoded");
    editor.hold(Some(image), ImageFile::from_file("Red.png", red));
    editor.run();

    let png = copied_export(&mut editor, "png", formats::PNG);
    let png = image::load_from_memory(&png)
        .expect("the export is a readable PNG")
        .into_rgba8();
    let padding = crate::root::export::PADDING;
    let red_at = |y: f32| {
        let (x, y) = ((100.0 + padding) * 2.0, (y + 100.0 + padding) * 2.0);
        png.get_pixel(x as u32, y as u32).0[0] > 200
    };
    assert_eq!(
        [-90.0, -60.0, -40.0, 40.0, 60.0].map(red_at),
        [false, false, true, true, false],
        "twice as wide as high, in the middle"
    );

    let svg = copied_export(&mut editor, "svg", "image/svg+xml");
    let svg = String::from_utf8(svg).expect("an SVG is text");
    assert!(
        !svg.contains("preserveAspectRatio"),
        "an SVG fits it so by itself"
    );
    assert_eq!(svg.matches("<image ").count(), 1);
    assert!(svg.contains("How often it rained"));
    assert!(!svg.contains("#010203"), "a block has no colours: {svg}");
}
