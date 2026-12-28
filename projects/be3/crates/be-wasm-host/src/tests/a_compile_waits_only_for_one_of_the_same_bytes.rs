use super::*;

/// The block stack, which a start waits for, is not to stand behind every app compiled beside it.
#[test]
fn a_compile_waits_only_for_one_of_the_same_bytes() {
    let directory = std::env::temp_dir().join(format!("code-beside-{}", std::process::id()));
    cache_code_in(directory.clone(), "build");
    let [stack, app] = ["stack", "app"].map(std::path::Path::new);
    let first = cache::compiling(app).unwrap();
    let beside = cache::compiling(stack).unwrap();
    let (asked, asks) = std::sync::mpsc::channel();
    let same = std::thread::spawn(move || {
        asked.send(()).unwrap();
        drop(cache::compiling(app).unwrap());
    });
    asks.recv().unwrap();
    assert!(!same.is_finished(), "one of the same bytes waits");
    drop(first);
    same.join().unwrap();
    drop(beside);
    std::fs::remove_dir_all(directory).ok();
}
