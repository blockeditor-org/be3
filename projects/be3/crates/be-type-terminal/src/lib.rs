mod terminal;

pub use terminal::*;

be_sdk_type_guest::be_block_types![TerminalContent];

#[cfg(test)]
mod tests;
