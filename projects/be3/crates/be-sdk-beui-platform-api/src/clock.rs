use std::mem::ManuallyDrop;

use beui::reactive::*;

thread_local! {
    /// Never dropped: the signals of a thread may go before its other thread locals.
    static UTC_OFFSET: ManuallyDrop<OwnedSignal<i32>> = ManuallyDrop::new(OwnedSignal::new(0));
}

/// The local time's offset from UTC, in seconds east, read tracked: what is drawn by it is drawn
/// again as the device goes to another time zone.
pub fn utc_offset() -> i32 {
    UTC_OFFSET.with(|offset| offset.get())
}

/// What the host says it is as a frame starts.
pub fn set_utc_offset(now: i32) {
    UTC_OFFSET.with(|offset| offset.set(now));
}
