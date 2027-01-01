use be_lib_datetime::{Date, DateTime};
use beui_view::reactive::*;

pub use beui_view::reactive::utc_offset;

/// The date and time where the device is, by the wall clock, which tests pin, read tracked as
/// `utc_offset` is.
pub fn now() -> DateTime {
    let seconds = i64::try_from(wall_clock().as_secs()).unwrap_or(0);
    DateTime::from_unix(seconds + i64::from(utc_offset()))
}

pub fn today() -> Date {
    now().date
}
