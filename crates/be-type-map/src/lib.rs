mod map;

pub use map::*;

be_sdk_type_guest::be_block_types![MapContent { undo }];

#[cfg(test)]
mod tests;
