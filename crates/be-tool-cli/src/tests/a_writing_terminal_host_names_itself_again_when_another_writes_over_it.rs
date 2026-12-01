use be_block_content::{Edit, ObjectId};
use be_type_terminal::Terminal;

use super::terminal::{Setup, host, serve};
use super::*;

/// A host that held the lease before the writing one may name itself the terminal's host after
/// the writing one took over, its edit sent before it heard of the claim but ordered after: the
/// writing host names itself again, so its viewers type to it rather than to one standing by.
#[tokio::test]
async fn a_writing_terminal_host_names_itself_again_when_another_writes_over_it() {
    tokio::task::LocalSet::new().run_until(hosted()).await;
}

async fn hosted() {
    let setup = Setup::start().await;
    let agent = setup.agent().await;
    let mut host = host("build-box");
    let (stop, stopped) = oneshot::channel::<()>();

    let (served, ()) = tokio::join!(serve(&mut host, agent, setup.block, stopped), async {
        let mut viewer = setup.viewer().await;
        viewer
            .until("saw the host start writing", |viewer| {
                viewer.host().is_some()
            })
            .await;
        let writing = viewer.host();

        // Another client, here the viewer itself, names itself the host.
        let other = viewer.session.client();
        viewer
            .session
            .edit(Edit(vec![Terminal::HOST.set(ObjectId::ROOT, &other)]));
        viewer.session.settle().await;
        viewer
            .until("saw the writing host name itself again", |viewer| {
                viewer.host() == writing
            })
            .await;
        stop.send(()).unwrap();
    });
    served.unwrap();

    setup.stop().await;
}
