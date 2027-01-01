use std::path::Path;

/// How many bytes this process may still write in `directory`, where the system says so.
#[cfg(unix)]
pub fn free_space(directory: &Path) -> Option<u64> {
    let disk = rustix::fs::statvfs(directory).ok()?;
    Some(disk.f_bavail * disk.f_frsize)
}

/// How many bytes this process may still write in `directory`, where the system says so.
#[cfg(windows)]
pub fn free_space(directory: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let path: Vec<u16> = directory.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    // SAFETY: the path ends in a nul, and the outputs not asked for may be null.
    // unsafe(ffi)
    let answered = unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (answered != 0).then_some(free)
}
