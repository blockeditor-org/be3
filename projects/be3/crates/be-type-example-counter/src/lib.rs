mod counter;

pub use counter::*;

be_sdk_type_guest::be_block_types![CounterContent { undo }];

#[cfg(test)]
mod tests;
