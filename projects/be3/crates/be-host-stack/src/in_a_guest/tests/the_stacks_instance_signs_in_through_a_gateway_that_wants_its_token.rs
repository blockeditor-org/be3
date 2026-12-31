use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
};

use be_wasm_stack_api::{CoreCommand, NewAccount, ServerAccount, stack::embed as stack};

use super::*;

/// The token the gateway passes requests on for.
pub(super) const TOKEN: &str = "the-token";

/// Answers `client`'s request as projects/monorepo/servers/api/Caddyfile does: passed on to
/// `server` with the token in its header, refused without.
fn pass(mut client: TcpStream, server: SocketAddr) -> std::io::Result<()> {
    let mut asked = Vec::new();
    while !asked.windows(4).any(|end| end == b"\r\n\r\n") {
        let mut some = [0; 4096];
        match client.read(&mut some)? {
            0 => return Ok(()),
            read => asked.extend_from_slice(&some[..read]),
        }
    }
    let wanted = format!("be3-gateway-authorization: {TOKEN}\r\n");
    if !String::from_utf8_lossy(&asked)
        .to_ascii_lowercase()
        .contains(&wanted)
    {
        let why = "no key";
        write!(
            client,
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{why}",
            why.len()
        )?;
        // Closed with the request's body still unread, the connection would be reset, and the
        // refusal lost with it.
        client.shutdown(std::net::Shutdown::Write)?;
        return std::io::copy(&mut client, &mut std::io::sink()).map(|_| ());
    }
    let mut upstream = TcpStream::connect(server)?;
    upstream.write_all(&asked)?;
    let (mut sent, mut to) = (client.try_clone()?, upstream.try_clone()?);
    std::thread::spawn(move || std::io::copy(&mut sent, &mut to));
    std::io::copy(&mut upstream, &mut client).map(|_| ())
}

/// The address of a gateway in front of `server`, and each connection through it as it ends.
pub(super) fn gateway(server: SocketAddr) -> (String, mpsc::Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the gateway listens");
    let address = listener.local_addr().expect("the gateway has an address");
    let (ends, ended) = mpsc::channel();
    std::thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let ends = ends.clone();
            std::thread::spawn(move || {
                let _ = pass(client, server);
                ends.send(())
            });
        }
    });
    (format!("http://{address}"), ended)
}

/// Signing in to a server behind a gateway sends the token the person typed with each one-shot
/// call too, so the server gives a browser sign-in; the gateway refusing the token, or wanting
/// one, is what the person is told.
#[test]
fn the_stacks_instance_signs_in_through_a_gateway_that_wants_its_token() {
    be_lib_build_id::install("test");
    let server = be_host_server::testing::Server::start();
    let (url, _) = gateway(server.address());
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-gateway-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let mut served = Served::reaching(
        directory.clone(),
        Some(Arc::new(be_lib_net::Native::default())),
    );
    // The stack is of the server's build, which its calls greet the server with.
    let started = stack::start(
        &mut served.connection,
        be_wasm_stack_api::StartConfig {
            dev_workspace: None,
            device: be_wasm_stack_api::DeviceClass::Desktop,
            desktop: false,
            device_name: "Desktop".to_owned(),
            background: false,
            apps: Vec::new(),
            build: Some(r#"{"id":"test"}"#.to_owned()),
        },
    );
    served.answer(started);
    let mut view = served.core(&be_wasm_stack_api::CoreView::default());

    for (typed, told) in [
        (None, "This server needs a gateway token."),
        (
            Some("another"),
            "The gateway token isn’t right. Check it and try again.",
        ),
        // The one typed before was that sign-in's alone.
        (None, "This server needs a gateway token."),
    ] {
        view = sign_in(&mut served, &view, &url, typed);
        assert_eq!(
            view.sign_in_failed
                .as_ref()
                .map(|failed| (failed.error.why.as_str(), failed.gateway)),
            Some((told, true)),
            "with {typed:?}"
        );
    }
    view = sign_in(&mut served, &view, &url, Some(TOKEN));
    let signing_in = view.signing_in.as_ref().expect("the server gave a sign-in");
    assert!(signing_in.browser.is_some(), "{signing_in:?}");
    // One not finished gives its token to nothing else.
    let cancelled = stack::ask_core(&mut served.connection, CoreCommand::CancelSignIn);
    served.answer(cancelled);
    view.signing_in = None;
    view = sign_in(&mut served, &view, &url, None);
    let told = view
        .sign_in_failed
        .as_ref()
        .map(|failed| failed.error.why.as_str());
    assert_eq!(told, Some("This server needs a gateway token."));
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}

/// What the stack shows once it asked the server at `url` for a sign-in, with `gateway` typed as
/// its token: the browser sign-in the server gave, or why there is none.
pub(super) fn sign_in(
    served: &mut Served,
    view: &be_wasm_stack_api::CoreView,
    url: &str,
    gateway: Option<&str>,
) -> be_wasm_stack_api::CoreView {
    let asked = stack::ask_core(
        &mut served.connection,
        CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
            url: url.to_owned(),
            gateway: gateway.map(|token| token.to_owned().into()),
        })),
    );
    served.answer(asked);
    let mut view = view.clone();
    loop {
        view = served.core(&view);
        match &view.signing_in {
            Some(signing_in) if signing_in.browser.is_none() => {}
            Some(_) => return view,
            None if view.sign_in_failed.is_some() => return view,
            None => {}
        }
    }
}
