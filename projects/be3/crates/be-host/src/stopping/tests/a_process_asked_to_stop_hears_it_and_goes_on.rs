use super::*;

/// The signal comes once it listens: before that it ends the process, here every test.
#[tokio::test]
async fn a_process_asked_to_stop_hears_it_and_goes_on() {
    for (signal, number) in [("TERM", 15), ("HUP", 1), ("INT", 2)] {
        let stops = stops().expect("the signals are heard");
        let sent = std::process::Command::new("sh")
            .args(["-c", &format!("kill -{signal} $PPID")])
            .status()
            .expect("a shell runs");
        assert!(sent.success());
        assert_eq!(stops.await, number);
    }
}
