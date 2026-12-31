use be_sdk_api::PreviewImage;
use beui::native::TextureImage;
use beui::native::painting::preview_key;

/// The picture the host offers as `image`.
pub(crate) fn picture(image: PreviewImage) -> TextureImage {
    let key = preview_key(image.image);
    #[cfg(target_arch = "wasm32")]
    if let Some(texture) = be_sdk::preview_texture(image.image) {
        return TextureImage::new(texture, key);
    }
    // A test has the painting of it alone.
    TextureImage::new((), key)
}
