use super::*;

/// The signal comes once it listens: before that it ends the process, here every test.
#[tokio::test]
async fn a_terminated_process_hears_it_and_goes_on() {
    let mut terminations = terminations().expect("the signal is heard");
    let sent = std::process::Command::new("sh")
        .args(["-c", "kill -TERM $PPID"])
        .status()
        .expect("a shell runs");
    assert!(sent.success());
    assert!(terminations.recv().await.is_some());
}
