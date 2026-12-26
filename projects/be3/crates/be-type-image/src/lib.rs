mod image;

pub use be_sdk_type_guest::BlobFile;
pub use image::{ImageContent, ImageFile, ImageHeader, ImageOp};

be_sdk_type_guest::be_block_types![ImageContent { file }];

#[cfg(test)]
mod tests;
