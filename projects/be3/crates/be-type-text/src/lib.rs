mod name;
mod text;

pub use text::{TextBlock, TextContent, TextIndentation, TextLanguage};

be_sdk_type_guest::be_block_types![TextContent { undo, file }];

#[cfg(test)]
mod tests;
