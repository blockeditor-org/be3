use super::*;
use be_type_image::BlobFile as _;
use be_type_image::{ImageContent, ImageFile};

fn holds(shared: &Shared, block: Uuid, name: &str) -> bool {
    shared.blocks.get(&block).is_some_and(|held| {
        ImageContent::decode(held.bytes()).is_ok_and(|image| {
            image.header().source_name == name && image.data() == name.as_bytes()
        })
    })
}

fn image(name: &str) -> be_lib_parts::WrittenContent {
    ImageFile::from_file(name, name.as_bytes().to_vec()).written()
}

#[test]
fn replacing_content_reaches_a_block_open_or_not() {
    let harness = Harness::start();
    harness.connect();
    let (open, closed) = (Uuid::new_v4(), Uuid::new_v4());

    make(open, ImageContent::CONTENT_TYPE);
    hold(open, ImageContent::CONTENT_TYPE);
    wait_until("opened the image", |shared| {
        shared.blocks.contains_key(&open)
    });
    replace(open, ImageContent::CONTENT_TYPE, image("first.png"));
    wait_until("replaced the open image", |shared| {
        holds(shared, open, "first.png")
    });
    replace(open, ImageContent::CONTENT_TYPE, image("second.png"));
    wait_until("replaced it again", |shared| {
        holds(shared, open, "second.png")
    });

    make(closed, ImageContent::CONTENT_TYPE);
    replace(closed, ImageContent::CONTENT_TYPE, image("unopened.png"));
    flush_and_send();
    hold(closed, ImageContent::CONTENT_TYPE);
    wait_until("opened what was written while it was closed", |shared| {
        holds(shared, closed, "unopened.png")
    });
}
