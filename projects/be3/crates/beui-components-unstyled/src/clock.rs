use std::time::Duration;

use be_lib_datetime::{Date, DateTime, SECONDS_PER_DAY};
use beui_view::reactive::*;

pub use beui_view::reactive::utc_offset;

/// The date and time where the device is, by the wall clock, which tests pin, read tracked as
/// `utc_offset` is.
pub fn now() -> DateTime {
    DateTime::from_unix(local_seconds())
}

fn local_seconds() -> i64 {
    let seconds = i64::try_from(wall_clock().as_secs()).unwrap_or(0);
    seconds + i64::from(utc_offset())
}

pub fn today() -> Date {
    now().date
}

/// How long it takes at most to see that the day is another: a device that slept counted none of it.
const SEEN_WITHIN: Duration = Duration::from_secs(5 * 60);

/// The day it is, which goes on to the next one.
pub fn use_today() -> Memo<Date> {
    let day = create_signal(untrack(today));
    // As the device goes to another time zone too.
    create_effect(move || day.set(today()));
    let turning = create_timer(move || {
        day.set(today());
        Some(until_tomorrow().min(SEEN_WITHIN))
    });
    turning.start(until_tomorrow().min(SEEN_WITHIN));
    create_memo(move || day.get())
}

fn until_tomorrow() -> Duration {
    let gone = untrack(local_seconds).rem_euclid(SECONDS_PER_DAY);
    Duration::from_secs(u64::try_from(SECONDS_PER_DAY - gone).unwrap_or(1))
}
