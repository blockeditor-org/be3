//! The pictures of the previews the root shows (projects/be3/guides/blocks/host.md, "Thumbnails"): the
//! kept thumbnails the root read of the stack's instance, offered as PNG to the apps that draw
//! them, and the previews' pictures read back from their surfaces for the root to keep. The
//! pictures the root passes between its apps never leave the GPU, and the sandbox passes them
//! itself (be-wasm-sandbox-host's `Server::offer_surface`).

mod pictures;

pub(super) use pictures::pixels_of;

use be_wasm_host_types::PictureSize;
use be_wasm_root_api::KeptPicture;
use be_wasm_root_host::{Root, ThumbnailKeep};
use be_wasm_sandbox_host::Pixels;

/// Answers the root's thumbnail calls: `host.offer-png`, offering a kept thumbnail's picture to
/// the placer's app, and `host.keep-picture`, encoding what was read back of the surface for the
/// root to keep.
pub(super) fn serve_thumbnails(root: &mut Root) {
    for (_, image) in root.take_withdrawn_pictures() {
        super::painting::forget_picture(image);
    }
    // A block's kept thumbnail the root read, offered to its placer as it stands.
    for asked in root.take_png_offers() {
        let offered = pixels_of(&asked.png)
            .filter(|(rgba, width, height)| {
                root.offer_pixels(asked.placer, asked.image, rgba, *width, *height)
            })
            .map(|(_, width, height)| PictureSize { width, height });
        if offered.is_some() {
            super::painting::keep_picture(asked.image, asked.png);
        }
        root.answer_picture_offer(asked.id, offered);
    }
    // A picture to keep is offered to its placer at once.
    for (keep, read) in root.take_thumbnail_keeps() {
        let picture = keep_picture(root, &keep, read);
        root.answer_keep(keep.id, picture.map_err(str::to_owned));
    }
}

/// Offers the picture `read` back for `keep` to its placer: the PNG for the root to keep.
fn keep_picture(
    root: &Root,
    keep: &ThumbnailKeep,
    read: Option<Pixels>,
) -> Result<KeptPicture, &'static str> {
    let (rgba, width, height) = read.ok_or("the preview's picture could not be read")?;
    // Encoded first: a picture offered and then not kept would be offered for nothing, and the
    // root, told it was not kept, would never let go of it.
    let picture = pictures::png_of(&rgba, width, height)
        .ok_or("the preview's picture could not be encoded")?;
    if !root.offer_pixels(keep.placer, keep.image, &rgba, width, height) {
        return Err("the preview's picture could not be offered");
    }
    super::painting::keep_picture(keep.image, picture.clone());
    Ok(KeptPicture {
        width,
        height,
        picture,
    })
}
