//! The pixels of the pictures the root had be-host offer its apps, which the window's painting of
//! a root's frame carries where it draws them (`beui_root_painting::compose`).

use beui::native::painting::Pixels;

thread_local! {
    /// The PNG of each picture offered to an app, by its image and that app (`pictures::serve_pictures`), which
    /// a painting drawing that picture holds as its texture: decoded only for one, being many
    /// times larger.
    static KEPT: std::cell::RefCell<std::collections::BTreeMap<(u64, u64), Vec<u8>>> =
        std::cell::RefCell::default();
}

/// Keeps the PNG of the picture offered to `placer` as `image`, for paintings that draw it.
pub(super) fn keep_picture(placer: u64, image: u64, png: Vec<u8>) {
    KEPT.with_borrow_mut(|kept| kept.insert((image, placer), png));
}

/// Forgets the picture `image`, withdrawn from `placer`. Another app may show it still.
pub(super) fn forget_picture(placer: u64, image: u64) {
    KEPT.with_borrow_mut(|kept| kept.remove(&(image, placer)));
}

/// The pixels of the picture `image`, if it is kept.
pub(super) fn kept(image: u64) -> Option<Pixels> {
    KEPT.with_borrow(|kept| {
        let (_, png) = kept.range((image, 0)..=(image, u64::MAX)).next()?;
        let (rgba, width, height) = super::pictures::pixels_of(png)?;
        Some(Pixels {
            size: [width, height],
            rgba: rgba
                .chunks_exact(4)
                .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
                .collect(),
        })
    })
}
