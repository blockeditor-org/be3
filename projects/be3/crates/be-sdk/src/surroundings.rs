use std::cell::Cell;

use be_sdk_api::{Preferences, Surroundings};

thread_local! {
    static SURROUNDINGS: Cell<Surroundings> = Cell::new(Surroundings::default());
}

pub(crate) fn receive(surroundings: Surroundings) {
    SURROUNDINGS.set(surroundings);
}

pub fn host_preferences() -> Preferences {
    SURROUNDINGS.get().preferences
}

/// The local time's offset from UTC, in seconds east, as last told: what is drawn by it follows it
/// as its toolkit does (`be_sdk_beui::utc_offset`).
pub fn host_utc_offset() -> i32 {
    SURROUNDINGS.get().utc_offset
}

#[cfg(test)]
mod tests;
