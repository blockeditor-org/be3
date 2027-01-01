//! Where the device is.

// unsafe(ffi)
/// How far the local time is ahead of UTC now, in seconds, by the time zone the system is in now.
#[cfg(unix)]
pub fn utc_offset() -> i32 {
    unsafe extern "C" {
        /// Takes in the time zone the system was put in since, which `localtime_r` need not.
        fn tzset();
    }
    unsafe { tzset() };
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut local = unsafe { std::mem::zeroed::<libc::tm>() };
    match unsafe { libc::localtime_r(&now, &mut local) }.is_null() {
        true => 0,
        false => i32::try_from(local.tm_gmtoff).unwrap_or(0),
    }
}

// unsafe(ffi)
/// How far the local time is ahead of UTC now, in seconds, by the time zone the system is in now.
#[cfg(windows)]
pub fn utc_offset() -> i32 {
    use windows_sys::Win32::System::Time::{
        GetTimeZoneInformation, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION,
    };
    const STANDARD: u32 = 1;
    const DAYLIGHT: u32 = 2;
    let mut zone = unsafe { std::mem::zeroed::<TIME_ZONE_INFORMATION>() };
    // What is added to the local time to make it UTC, in minutes.
    let behind = match unsafe { GetTimeZoneInformation(&mut zone) } {
        TIME_ZONE_ID_INVALID => 0,
        STANDARD => zone.Bias + zone.StandardBias,
        DAYLIGHT => zone.Bias + zone.DaylightBias,
        _ => zone.Bias,
    };
    -behind * 60
}
