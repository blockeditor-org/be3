use be_block_content::presence::ChannelKind;
use be_type_terminal::{Key, Modifiers, TerminalKey, TerminalMessage};

use super::terminal::{SIZE, Setup, host, serve};
use super::*;

/// Viewers send to the host the terminal names, which around a handover may be one that just
/// lost the lease: what such a host is sent reaches the one that writes, rather than being lost.
#[tokio::test]
async fn keys_sent_to_a_terminal_host_standing_by_reach_the_one_that_writes() {
    tokio::task::LocalSet::new().run_until(hosted()).await;
}

async fn hosted() {
    let setup = Setup::start().await;
    let first_agent = setup.agent().await;
    let second_agent = setup.agent().await;
    let mut first = host("first-box");
    let mut second = host("second-box");
    let (stop_first, first_stopped) = oneshot::channel::<()>();
    let (stop_second, second_stopped) = oneshot::channel::<()>();

    let (first_served, second_served, ()) = tokio::join!(
        serve(&mut first, first_agent, setup.block, first_stopped),
        serve(&mut second, second_agent, setup.block, second_stopped),
        async {
            let mut viewer = setup.viewer().await;
            viewer
                .until("saw one host writing and both present", |viewer| {
                    viewer.host().is_some()
                        && viewer.host() == viewer.session.holder()
                        && viewer.hosts_present() == 2
                })
                .await;
            viewer.send(TerminalMessage::Resize(SIZE)).await;
            let writer = viewer.machine().unwrap();
            let other = match writer.as_str() {
                "first-box" => "second-box",
                _ => "first-box",
            };
            let standing_by = viewer
                .client_of(other)
                .expect("the other host shows itself");

            // Typed to the host standing by, as a viewer that still names it would.
            let to = |message: TerminalMessage| (Some(standing_by), message.encoded());
            for message in [
                TerminalMessage::Paste("echo passed-$((5*5))".to_owned()),
                TerminalMessage::Key(TerminalKey {
                    key: Key::Enter,
                    modifiers: Modifiers::NONE,
                    text: String::new(),
                    pressed: true,
                }),
            ] {
                let (to, payload) = to(message);
                viewer.session.send(to, TerminalMessage::ID, payload);
                viewer.session.settle().await;
            }
            viewer
                .until("read what the host standing by passed on", |viewer| {
                    viewer.answered("passed-25")
                })
                .await;
            assert_eq!(
                viewer.machine().as_deref(),
                Some(writer.as_str()),
                "the host that wrote still writes"
            );
            stop_first.send(()).unwrap();
            stop_second.send(()).unwrap();
        }
    );
    first_served.unwrap();
    second_served.unwrap();

    setup.stop().await;
}
