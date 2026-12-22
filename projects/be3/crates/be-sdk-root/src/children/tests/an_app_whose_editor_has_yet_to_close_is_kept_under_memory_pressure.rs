use super::*;

/// The last edit of an editor comes with its answer to its close, so its app is stopped for want of
/// memory only after that, or once it took too long.
#[test]
fn an_app_whose_editor_has_yet_to_close_is_kept_under_memory_pressure() {
    let idle_since = Duration::from_secs(5);
    let now = idle_since + Duration::from_millis(1);
    let timeout = idle_since + IDLE_TIMEOUT;
    assert_eq!(goes_at(now, idle_since, false), timeout);
    set_memory_pressure(true);
    let (closing, closed) = (
        goes_at(now, idle_since, true),
        goes_at(now, idle_since, false),
    );
    set_memory_pressure(false);
    assert_eq!(closing, timeout, "it has yet to answer");
    assert_eq!(closed, now, "it answered, so it goes at once");
}
