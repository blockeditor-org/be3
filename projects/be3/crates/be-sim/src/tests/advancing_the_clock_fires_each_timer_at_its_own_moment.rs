use std::time::Duration;

use super::*;

/// Moving the clock over several timers fires each at its own moment, in order, with what each
/// wakes run before the next: a timer a woken task sets within the jump fires within it too.
#[test]
fn advancing_the_clock_fires_each_timer_at_its_own_moment() {
    let mut polled = Polled::new();
    let fired = Arc::new(std::sync::Mutex::new(Vec::new()));
    let started = polled.run(async { tokio::time::Instant::now() }).unwrap();
    for after in [30, 10, 20] {
        let fired = Arc::clone(&fired);
        polled.spawn(async move {
            tokio::time::sleep(Duration::from_millis(after)).await;
            let at = tokio::time::Instant::now() - started;
            fired.lock().unwrap().push(at);
            if after == 10 {
                // Set as the first fires, and due before the last.
                tokio::time::sleep(Duration::from_millis(15)).await;
                let at = tokio::time::Instant::now() - started;
                fired.lock().unwrap().push(at);
            }
        });
    }
    polled.settle();
    polled.advance_to(Duration::from_millis(40));
    let millis = |at: u64| Duration::from_millis(at);
    assert_eq!(
        *fired.lock().unwrap(),
        [millis(10), millis(20), millis(25), millis(30)]
    );
    assert_eq!(polled.now(), millis(40));
    assert_eq!(
        polled.run(async { tokio::time::Instant::now() - started }),
        Some(millis(40))
    );
}
