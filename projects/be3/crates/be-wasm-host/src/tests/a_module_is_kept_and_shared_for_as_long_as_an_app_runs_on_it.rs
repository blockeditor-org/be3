use super::*;

/// Dropped at the first write, what V8 optimised of it later would be lost to the next start, and
/// a second app on it would have code of its own.
#[test]
fn a_module_is_kept_and_shared_for_as_long_as_an_app_runs_on_it() {
    let directory = std::env::temp_dir().join(format!("code-shared-{}", std::process::id()));
    cache_code_in(directory.clone(), "build");
    let bytes = wat::parse_str(guest("")).unwrap();
    let host = host();
    let first = host.load_bytes(&bytes).unwrap();
    persist();
    persist();
    let second = host.load_bytes(&bytes).unwrap();
    assert!(Arc::ptr_eq(
        &first.running.modules[0],
        &second.running.modules[0]
    ));

    let module = Arc::downgrade(&first.running.modules[0]);
    drop((first, second));
    persist();
    assert!(module.upgrade().is_none(), "held with no app on it");
    std::fs::remove_dir_all(directory).ok();
}
