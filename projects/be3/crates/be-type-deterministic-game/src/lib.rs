mod game;

pub use game::*;

be_sdk_type_guest::be_block_types![
    DeterministicGameContent { undo },
    GameModuleContent { made_of_file }
];

#[cfg(test)]
mod tests;
