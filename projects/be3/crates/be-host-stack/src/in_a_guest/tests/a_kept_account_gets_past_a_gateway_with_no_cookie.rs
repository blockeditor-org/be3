use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
};

use be_wasm_stack_api::{CoreCommand, OrganizationsListed, stack::embed as stack};

use super::*;
use crate::accounts::{AccountStore, SavedAccount, ServerLocation};

/// The token the gateway passes requests on for.
const TOKEN: &str = "the-token";

/// Answers `client`'s request as the gateway answers a browser's: a post passes with the token in
/// its header, which gives the browser the `cookie`, and a socket, which carries no header, only
/// with that.
fn pass(mut client: TcpStream, server: SocketAddr, cookie: &AtomicBool) -> std::io::Result<()> {
    let mut asked = Vec::new();
    while !asked.windows(4).any(|end| end == b"\r\n\r\n") {
        let mut some = [0; 4096];
        match client.read(&mut some)? {
            0 => return Ok(()),
            read => asked.extend_from_slice(&some[..read]),
        }
    }
    let head = String::from_utf8_lossy(&asked).to_ascii_lowercase();
    if !head.contains("upgrade: websocket")
        && head.contains(&format!("be3-gateway-authorization: {TOKEN}\r\n"))
    {
        cookie.store(true, Ordering::SeqCst);
    } else if !cookie.load(Ordering::SeqCst) {
        return client.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
    }
    let mut upstream = TcpStream::connect(server)?;
    upstream.write_all(&asked)?;
    let (mut sent, mut to) = (client.try_clone()?, upstream.try_clone()?);
    std::thread::spawn(move || std::io::copy(&mut sent, &mut to));
    std::io::copy(&mut upstream, &mut client).map(|_| ())
}

/// A device keeps an account whose server's gateway took another token since, in a browser that
/// holds no cookie for it: the person is asked for the token, and the account connects with the one
/// they give, whose cookie a post fetches before the socket opens.
#[test]
fn a_kept_account_gets_past_a_gateway_with_no_cookie() {
    be_lib_build_id::install("test");
    let server = be_host_server::testing::Server::start();
    let ada = server.account("Ada");
    let listener = TcpListener::bind("127.0.0.1:0").expect("the gateway listens");
    let url = format!(
        "http://{}",
        listener.local_addr().expect("it has an address")
    );
    let address = server.address();
    std::thread::spawn(move || {
        let cookie = Arc::new(AtomicBool::new(false));
        for client in listener.incoming().flatten() {
            let cookie = Arc::clone(&cookie);
            std::thread::spawn(move || pass(client, address, &cookie));
        }
    });
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-no-cookie-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let account = SavedAccount {
        server: ServerLocation::Remote(url),
        id: ada.id,
        email: "ada@example.com".to_owned(),
        name: "Ada".to_owned(),
        token: server.token(ada.id),
        last_organization_id: None,
        authorization: Some("an-old-token".to_owned()),
    };
    let store = AccountStore::open(directory.join("accounts.sqlite3")).expect("a store opens");
    store.save_account(&account).expect("the account is kept");
    store.set_active_account(&account).expect("and open");
    drop(store);

    let (mut served, mut view) =
        super::a_sign_in_approved_while_the_app_was_away_adds_its_account::started(&directory);
    while !view
        .reauthenticating
        .as_ref()
        .is_some_and(|asked| asked.gateway)
    {
        view = served.core(&view);
    }
    let given = CoreCommand::AuthorizeGateway(Some(TOKEN.to_owned().into()));
    let given = stack::ask_core(&mut served.connection, given);
    served.answer(given);
    while !matches!(view.organizations.listed, OrganizationsListed::Loaded(_)) {
        view = served.core(&view);
        assert_eq!(view.organizations.error, None);
    }
    assert_eq!(view.reauthenticating, None);
    drop(served);

    let store = AccountStore::open(directory.join("accounts.sqlite3")).expect("a store opens");
    let kept = store.accounts().expect("the accounts are read");
    assert_eq!(
        kept[0].authorization.as_deref(),
        Some(TOKEN),
        "the device keeps it"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
