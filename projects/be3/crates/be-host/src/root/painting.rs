//! The pixels of the thumbnails be-host keeps, which the window's painting of a root's frame
//! carries where it draws them (`beui_root_painting::compose`).

use beui::native::painting::Pixels;

thread_local! {
    /// The PNG of each block's kept thumbnail offered to an app, by its image
    /// (`thumbnails::serve_thumbnails`), which a painting drawing that picture holds as its
    /// texture: decoded only for one, being many times larger.
    static KEPT: std::cell::RefCell<std::collections::HashMap<u64, Vec<u8>>> =
        std::cell::RefCell::default();
}

/// Keeps the PNG of a kept thumbnail offered as `image`, for paintings that draw it.
pub(super) fn keep_picture(image: u64, png: Vec<u8>) {
    KEPT.with_borrow_mut(|kept| kept.insert(image, png));
}

/// Forgets the picture `image`, withdrawn.
pub(super) fn forget_picture(image: u64) {
    KEPT.with_borrow_mut(|kept| kept.remove(&image));
}

/// The pixels of the kept thumbnail `image`, if it is kept.
pub(super) fn kept(image: u64) -> Option<Pixels> {
    KEPT.with_borrow(|kept| {
        let (rgba, width, height) = super::thumbnails::pixels_of(kept.get(&image)?)?;
        Some(Pixels {
            size: [width, height],
            rgba: rgba
                .chunks_exact(4)
                .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
                .collect(),
        })
    })
}
