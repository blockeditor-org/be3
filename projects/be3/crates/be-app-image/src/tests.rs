use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::{BlockInfo, BlockParent};
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_image::BlobFile as _;
use image::ImageEncoder;
use uuid::Uuid;

use crate::root::ImageRoot;
use be_type_image::{ImageContent, ImageFile};

mod a_decoded_image_is_painted_at_its_shape;
mod a_new_one_is_made_of_the_files_its_type_reads;
mod a_view_of_a_picture_stays_on_it_as_the_window_is_resized;
mod an_image_on_a_phone_on_its_side_shows_its_panel_beside_the_picture;
mod an_image_on_a_phone_shows_its_panel_below_the_picture;
mod an_image_still_loading_shows_its_thumbhash;
mod an_image_that_will_not_decode_says_so;
mod an_image_whose_payload_arrives_late_shows_it;
mod an_image_whose_read_failed_reads_again_at_the_next_revision;
mod at_a_hundred_percent_a_pictures_pixel_is_a_point;
mod opening_an_image_that_was_measured_writes_nothing;

fn editor(data: Vec<u8>) -> BeuiTest<ImageRoot> {
    let block = Uuid::new_v4();
    let mut editor = BeuiTest::editing(block);
    editor.hold(None, ImageFile::from_file("picture.png", data));
    editor.run();
    editor
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut buffer = Vec::new();
    let pixels: Vec<u8> = (0..width * height)
        .flat_map(|index| {
            let shade = (index % 256) as u8;
            [shade, 255 - shade, 128, 255]
        })
        .collect();
    image::codecs::png::PngEncoder::new(&mut buffer)
        .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
        .expect("the test image encodes");
    buffer
}
