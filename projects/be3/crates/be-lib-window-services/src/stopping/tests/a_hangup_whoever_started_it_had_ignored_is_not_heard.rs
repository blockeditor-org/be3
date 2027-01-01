use super::*;

/// As `nohup` starts it. It ignores a signal nothing else here has a use for, for good.
#[test]
fn a_hangup_whoever_started_it_had_ignored_is_not_heard() {
    assert!(!is_ignored(libc::SIGUSR2).expect("how the signal is taken"));
    // SAFETY: ignoring a signal calls nothing.
    // unsafe(ffi)
    unsafe { libc::signal(libc::SIGUSR2, libc::SIG_IGN) };
    assert!(is_ignored(libc::SIGUSR2).expect("how the signal is taken"));
}
