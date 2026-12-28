use super::*;

mod a_moment_between_letters_with_all_saved_is_not_told;
mod how_many_changes_are_unsaved_is_not_told_with_each_letter;
mod saved_is_told_once_all_has_stayed_saved_for_a_moment;
mod saving_is_slow_once_no_save_finished_for_a_while;

const fn at(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn saved() -> SavingState {
    SavingState {
        generation: 0,
        unsaved: false,
        slow: false,
        unsent: 0,
        losing: 0,
        sync: SyncState::Saved,
    }
}

fn typed() -> SavingState {
    SavingState {
        unsaved: true,
        losing: 1,
        sync: SyncState::Syncing,
        ..saved()
    }
}

/// What this device keeps, and the server has yet to have.
fn kept() -> SavingState {
    SavingState {
        unsaved: false,
        ..typed()
    }
}
