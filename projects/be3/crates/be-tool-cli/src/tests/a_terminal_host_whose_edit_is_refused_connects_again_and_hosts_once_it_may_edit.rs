use std::cell::Cell;
use std::sync::Arc;

use be_block_graph::Access;
use be_type_terminal::{TerminalMessage, TerminalSize};

use super::terminal::{PATIENCE, SIZE, Setup, host};
use super::*;
use crate::replica::SESSION_PAUSE;
use crate::session::connect_live;

/// A host's account is made a viewer while it hosts, and the server refuses what it writes next.
/// It leaves the session and connects again, its shell kept running, so it hosts once more when its
/// account may edit again: going on, it would hold a lease of its own and write for no one.
#[tokio::test]
async fn a_terminal_host_whose_edit_is_refused_connects_again_and_hosts_once_it_may_edit() {
    tokio::task::LocalSet::new().run_until(refused()).await;
}

async fn refused() {
    let setup = Setup::start().await;
    let (settings, account, identity) = setup.agent_settings().await;
    let mut host = host("build-box");
    let (stop, stopped) = oneshot::channel::<()>();
    let stopped = async {
        let _ = stopped.await;
    };
    let connects = Cell::new(0);
    let (again, connected_again) = oneshot::channel::<()>();
    let again = Cell::new(Some(again));
    let connect = async || {
        connects.set(connects.get() + 1);
        if connects.get() == 2
            && let Some(again) = again.take()
        {
            let _ = again.send(());
        }
        let peer = connect_live(&settings).await?;
        Ok((Arc::new(peer), setup.block))
    };
    let sources = sources();

    let (served, ()) = tokio::join!(Box::pin(host.run(connect, &sources, stopped)), async {
        let mut viewer = setup.viewer().await;
        viewer
            .until("saw the host start writing", |viewer| {
                viewer.host().is_some()
            })
            .await;
        let before = viewer.host();
        let owner = setup.owner.peer();
        // Held still, the host writes for the new size before it hears of the lost access.
        be_lib_test_pause::hold(SESSION_PAUSE, account.as_u128());
        // Woken by a message, it comes to the pause once it has taken it.
        viewer.send(TerminalMessage::Resize(SIZE)).await;
        be_lib_test_pause::reached(SESSION_PAUSE, account.as_u128(), 1).await;
        let wider = TerminalSize { cols: 80, rows: 12 };
        viewer.send(TerminalMessage::Resize(wider)).await;
        owner
            .share(setup.block, account, Access::View, &identity)
            .await
            .unwrap();
        be_lib_test_pause::release(SESSION_PAUSE, account.as_u128());
        tokio::time::timeout(PATIENCE, connected_again)
            .await
            .expect("the host connects again")
            .unwrap();

        owner
            .share(setup.block, account, Access::Edit, &identity)
            .await
            .unwrap();
        viewer
            .until("saw the host write again", |viewer| {
                viewer.host().is_some() && viewer.host() != before
            })
            .await;
        viewer
            .until("saw the host's earlier connection close", |viewer| {
                viewer.hosts_present() == 1
            })
            .await;
        // Either end may have made the key they write under now, and the two are no contacts.
        viewer.run("echo again-$((1+1))").await;
        viewer
            .until("read the shell's answer", |viewer| {
                viewer.answered("again-2")
            })
            .await;
        stop.send(()).unwrap();
    });
    served.unwrap();

    setup.stop().await;
}
