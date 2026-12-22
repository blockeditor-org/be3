use super::*;

/// The signal comes once it listens: before that SIGHUP ends the process, here every test.
#[tokio::test]
async fn a_terminal_that_closes_asks_it_to_stop() {
    let mut signals = Signals::listen().expect("the signals are heard");
    let sent = std::process::Command::new("sh")
        .args(["-c", "kill -HUP $PPID"])
        .status()
        .expect("a shell runs");
    assert!(sent.success());
    assert_eq!(signals.next().await, 129);
}
