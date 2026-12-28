use std::pin::pin;

use futures_util::FutureExt;

use super::*;

/// Of two asking for one link at once, one connects. Once that gave up, the other is told so with it
/// and does not wait as long again; whoever asks after that has the server tried again.
#[test]
fn those_waiting_for_one_link_share_that_its_server_is_out_of_reach() {
    let harness = Harness::relayed().on_manual_clock();
    harness.relay().hold_new(true);
    let config = harness.config(std::path::PathBuf::new());
    let ask = || crate::link::signed_in(&config.server_url, &config.token, &config.clock);
    let (mut first, mut second) = (pin!(ask()), pin!(ask()));
    runtime().block_on(async {
        assert!(first.as_mut().now_or_never().is_none());
        assert!(
            second.as_mut().now_or_never().is_none(),
            "it waits for the first"
        );
        let gave_up = loop {
            config.clock.advance(Duration::from_secs(1));
            let moment = Duration::from_millis(5);
            if let Ok(ended) = tokio::time::timeout(moment, first.as_mut()).await {
                break ended;
            }
        };
        assert!(gave_up.err().expect("nobody answers").is_unreachable());
        // The clock stands still from here on.
        let told = second.now_or_never().expect("it is told at once");
        assert!(told.err().expect("nobody answers").is_unreachable());
        assert!(pin!(ask()).now_or_never().is_none(), "it is tried again");
    });
}
