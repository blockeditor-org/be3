//! The pictures of the previews the root shows (guides/blocks/host.md, "Thumbnails"): the
//! thumbnails the root read of the stack's instance, offered to the apps that draw them, the
//! previews' pictures read back from their surfaces for the root to keep, and the pictures the
//! root passes between its apps.

use be_wasm_root_api::ThumbnailRead;
use be_wasm_root_host::{Root, ThumbnailOf};

/// Answers the root's thumbnail calls: `host.offer-thumbnail` from the read the root made of the
/// stack's instance, offering its picture to the placer's app, and `host.keep-picture` (and
/// `host.keep-thumbnail`, whose block the root writes through the instance) by reading the
/// surface back and encoding it for the root to keep. And the
/// pictures the root offers and withdraws (`host.offer-picture`, `host.withdraw-picture`): the
/// root says which pictures each app holds, and the host copies their pixels.
pub(super) fn serve_thumbnails(root: &mut Root) {
    use be_wasm_root_api::{KeptPicture, KeptThumbnail, PictureSize, ThumbnailAnswer};
    for offer in root.take_picture_offers() {
        let offered = root
            .offer_surface(offer.instance, offer.surface, offer.placer, offer.image)
            .map(|[width, height]| PictureSize { width, height });
        root.answer_picture_offer(offer.id, offered);
    }
    for (placer, image) in root.take_withdrawn_pictures() {
        root.withdraw(placer, image);
        super::painting::forget_pixels(image);
    }
    let mut read = Vec::new();
    for ask in root.take_thumbnail_asks() {
        // Where no picture passes between instances (the web), every preview is drawn live.
        if !root.passes_pictures() {
            root.answer_thumbnail(ask.id, ThumbnailAnswer::Live);
            continue;
        }
        match &ask.of {
            ThumbnailOf::Read(answered) => {
                let answered = answered.clone();
                read.push((ask, answered));
            }
            // The host reads no block's thumbnail: the stack's instance does, and the root offers
            // what it read (`host.offer-thumbnail`). One asked of the host is drawn live.
            ThumbnailOf::Block(_) => root.answer_thumbnail(ask.id, ThumbnailAnswer::Live),
        }
    }
    for (ask, read) in read {
        let kept = match read {
            ThumbnailRead::Live => {
                root.answer_thumbnail(ask.id, ThumbnailAnswer::Live);
                continue;
            }
            ThumbnailRead::None(source) => {
                root.answer_thumbnail(ask.id, ThumbnailAnswer::None(source));
                continue;
            }
            ThumbnailRead::Kept(kept) => kept,
        };
        let offered = be_host_runtime::thumbnail_pictures::pixels_of(&kept.picture).filter(
            |(rgba, width, height)| offer(root, ask.placer, ask.image, rgba, *width, *height),
        );
        let answer = match offered {
            Some((_, width, height)) => ThumbnailAnswer::Kept(KeptThumbnail {
                width,
                height,
                current: kept.current,
                app: kept.app,
                source: kept.source,
            }),
            None => ThumbnailAnswer::None(kept.source),
        };
        root.answer_thumbnail(ask.id, answer);
    }
    // A picture to keep is offered to its placer at once.
    for keep in root.take_thumbnail_keeps() {
        let Some((rgba, width, height)) =
            root.read_surface(keep.instance, keep.surface, keep.width, keep.height)
        else {
            root.answer_keep(
                keep.id,
                Err("the preview's picture could not be read".to_owned()),
            );
            continue;
        };
        // Encoded first: a picture offered and then not kept would be offered for nothing, and
        // the root, told it was not kept, would never let go of it.
        let Some(picture) = be_host_runtime::thumbnail_pictures::png_of(&rgba, width, height)
        else {
            root.answer_keep(
                keep.id,
                Err("the preview's picture could not be encoded".to_owned()),
            );
            continue;
        };
        if !offer(root, keep.placer, keep.image, &rgba, width, height) {
            root.answer_keep(
                keep.id,
                Err("the preview's picture could not be offered".to_owned()),
            );
            continue;
        }
        root.answer_keep(
            keep.id,
            Ok(KeptPicture {
                width,
                height,
                picture,
            }),
        );
    }
}

/// Offers the app `placer` a block's kept thumbnail, `rgba` of `width` by `height`, as `image`,
/// keeping its pixels for the paintings that draw it. Answers whether it was offered.
fn offer(root: &Root, placer: u64, image: u64, rgba: &[u8], width: u32, height: u32) -> bool {
    if !root.offer_pixels(placer, image, rgba, width, height) {
        return false;
    }
    super::painting::keep_pixels(image, rgba, width, height);
    true
}

