//! The pictures that leave the GPU: those the root gives as PNG to offer the apps that draw them,
//! and those read back from the apps' surfaces for the root to keep. The pictures the root passes
//! between its apps never leave the GPU, and the sandbox passes them itself
//! (be-wasm-sandbox-host's `Server::offer_surface`).

mod png;

pub(super) use png::pixels_of;

use be_wasm_gpu_host::Pixels;
use be_wasm_host_types::PictureSize;
use be_wasm_root_api::KeptPicture;
use be_wasm_root_host::{PictureKeep, Root};

/// Answers the root's calls about pictures: `host.offer-png`, offering one to the placer's app,
/// and `host.keep-picture`, encoding what was read back of the surface for the root to keep.
pub(super) fn serve_pictures(root: &mut Root) {
    for (placer, image) in root.take_withdrawn_pictures() {
        super::painting::forget_picture(placer, image);
    }
    for asked in root.take_png_offers() {
        let offered = pixels_of(&asked.png)
            .filter(|(rgba, width, height)| {
                root.offer_pixels(asked.placer, asked.image, rgba, *width, *height)
            })
            .map(|(_, width, height)| PictureSize { width, height });
        if offered.is_some() {
            super::painting::keep_picture(asked.placer, asked.image, asked.png);
        }
        root.answer_picture_offer(asked.id, offered);
    }
    // A picture to keep is offered to its placer at once.
    for (keep, read) in root.take_picture_keeps() {
        let picture = keep_picture(root, &keep, read);
        root.answer_keep(keep.id, picture.map_err(str::to_owned));
    }
}

/// Offers the picture `read` back for `keep` to its placer: the PNG for the root to keep.
fn keep_picture(
    root: &Root,
    keep: &PictureKeep,
    read: Option<Pixels>,
) -> Result<KeptPicture, &'static str> {
    let (rgba, width, height) = read.ok_or("the picture could not be read")?;
    // Encoded first: a picture offered and then not kept would be offered for nothing, and the
    // root, told it was not kept, would never let go of it.
    let picture = png::png_of(&rgba, width, height).ok_or("the picture could not be encoded")?;
    if !root.offer_pixels(keep.placer, keep.image, &rgba, width, height) {
        return Err("the picture could not be offered");
    }
    super::painting::keep_picture(keep.placer, keep.image, picture.clone());
    Ok(KeptPicture {
        width,
        height,
        picture,
    })
}
