use std::sync::{OnceLock, Weak, mpsc};

use super::*;

/// Whatever goes wrong in writing the log, other calls go on.
#[test]
fn forgetting_logs_with_nothing_locked() {
    let mut cache = CasCache::new(Arc::default());
    let own: Arc<OnceLock<Weak<CasCache>>> = Arc::default();
    let (said, saying) = mpsc::channel();
    let logging = Arc::clone(&own);
    Arc::get_mut(&mut cache).unwrap().log = Box::new(move |_| {
        let cache = logging.get().unwrap().upgrade().unwrap();
        let (done, answered) = mpsc::channel();
        std::thread::spawn(move || {
            cache.holds("a/1");
            let _ = done.send(());
        });
        said.send(answered.recv_timeout(Duration::from_secs(10)).is_ok())
            .unwrap();
    });
    own.set(Arc::downgrade(&cache)).unwrap();
    cache.forget("the test", &keys(&["a/1"]));
    cache.forget("the test", &[]);
    assert_eq!(saying.try_iter().collect::<Vec<_>>(), [true, true]);
}
