use std::mem::ManuallyDrop;

use be_lib_datetime::{Date, DateTime};
use beui_view::reactive::*;

thread_local! {
    /// Never dropped: the signals of a thread may go before its other thread locals.
    static UTC_OFFSET: ManuallyDrop<OwnedSignal<i32>> = ManuallyDrop::new(OwnedSignal::new(0));
}

/// The local time's offset from UTC, in seconds east, read tracked: what is drawn by it is drawn
/// again as the device goes to another time zone.
pub fn utc_offset() -> i32 {
    UTC_OFFSET.with(|offset| offset.get())
}

/// The date and time where the device is, by the wall clock, which tests pin.
pub fn now() -> DateTime {
    let seconds = i64::try_from(wall_clock().as_secs()).unwrap_or(0);
    DateTime::from_unix(seconds + i64::from(utc_offset()))
}

pub fn today() -> Date {
    now().date
}

/// What the host says it is as a frame starts.
pub fn set_utc_offset(now: i32) {
    UTC_OFFSET.with(|offset| offset.set(now));
}
