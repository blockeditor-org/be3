use std::net::{Shutdown, TcpListener, TcpStream};

use super::*;

/// The server gives the device a session as the person cancels the sign-in: nobody has it, so it
/// ends.
#[test]
fn a_sign_in_cancelled_as_it_is_answered_ends_its_session() {
    let harness = be_host_testing::Harness::start();
    let server = harness.server();
    let token = server.token(harness.account());
    let (url, ended) = passed_on(server.address());
    let store = AccountStore::open(":memory:").expect("the accounts open");
    let mut stack = StackState::open(store, false).expect("the stack's state opens");
    let form = crate::AccountForm {
        url,
        authorization: String::new(),
    };
    stack.begin_account_request(form, Some(token.clone()), None);
    stack.core_command(CoreCommand::CancelSignIn);
    while server.signed_in(&token) {
        ended
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("the session ends by the time its last connection does");
    }
}

/// The address of a way to the server at `address`, and each connection through it as it ends.
fn passed_on(address: std::net::SocketAddr) -> (String, std::sync::mpsc::Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("it listens");
    let url = format!("http://{}", listener.local_addr().expect("its address"));
    let (ends, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let ends = ends.clone();
            std::thread::spawn(move || {
                let _ = pass(client, address);
                ends.send(())
            });
        }
    });
    (url, ended)
}

fn pass(mut client: TcpStream, server: std::net::SocketAddr) -> std::io::Result<()> {
    let mut upstream = TcpStream::connect(server)?;
    let (mut sent, mut to) = (client.try_clone()?, upstream.try_clone()?);
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut sent, &mut to);
        to.shutdown(Shutdown::Write)
    });
    std::io::copy(&mut upstream, &mut client).map(|_| ())
}
