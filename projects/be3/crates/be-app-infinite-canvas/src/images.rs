use be_sdk_beui::{FileFilter, StoredFile};
use be_type_image::BlobFile as _;
use be_type_image::{ImageContent, ImageFile};

pub(crate) fn image_filter() -> FileFilter {
    FileFilter::new("Images", ImageFile::FILE_EXTENSIONS, ImageFile::MIME_TYPES)
}

/// An image of the file picked, its bytes left where the host stored them.
pub(crate) fn imported_image(file: StoredFile) -> ImageContent {
    ImageFile::from_stored(file.name, file.stored)
}
