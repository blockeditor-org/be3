// unsafe(ffi)
#[cfg(unix)]
pub fn utc_offset() -> i32 {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut local = unsafe { std::mem::zeroed::<libc::tm>() };
    match unsafe { libc::localtime_r(&now, &mut local) }.is_null() {
        true => 0,
        false => i32::try_from(local.tm_gmtoff).unwrap_or(0),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn utc_offset() -> i32 {
    let minutes_behind = js_sys::Date::new_0().get_timezone_offset();
    (-minutes_behind * 60.0) as i32
}

// unsafe(ffi)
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
