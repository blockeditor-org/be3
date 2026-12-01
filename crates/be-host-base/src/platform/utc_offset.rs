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

#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub fn utc_offset() -> i32 {
    let minutes_behind = js_sys::Date::new_0().get_timezone_offset();
    (-minutes_behind * 60.0) as i32
}

#[cfg(not(any(unix, target_arch = "wasm32")))]
pub fn utc_offset() -> i32 {
    0
}

/// A guest's offset, which its spawner hands it (`set_utc_offset`): WASI tells it no time zone.
#[cfg(be_guest)]
static GUEST_OFFSET: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Sets the offset from UTC, in seconds, that a guest's `utc_offset` answers.
#[cfg(be_guest)]
pub fn set_utc_offset(seconds: i32) {
    GUEST_OFFSET.store(seconds, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(be_guest)]
pub fn utc_offset() -> i32 {
    GUEST_OFFSET.load(std::sync::atomic::Ordering::Relaxed)
}
