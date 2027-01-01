use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
};

use be_wasm_host_types::Lifecycle;
use be_wasm_stack_api::{CoreCommand, CoreView, NewAccount, ServerAccount, stack::embed as stack};

use super::*;

/// A relay to a server as a browser's page reaches one behind a gateway whose cookie it lacks:
/// posts pass and sockets are refused.
struct Relay {
    url: String,
    /// Whether the next answer is lost on its way, its request left waiting.
    loses: Arc<AtomicBool>,
    /// Hears each answer lost.
    lost: mpsc::Receiver<TcpStream>,
}

impl Relay {
    fn to(server: &str) -> Self {
        let server = server.split_once("://").expect("a url").1.to_owned();
        let listener = TcpListener::bind("127.0.0.1:0").expect("the relay listens");
        let url = format!(
            "http://{}",
            listener.local_addr().expect("it has an address")
        );
        let loses = Arc::new(AtomicBool::new(false));
        let (losing, lost) = mpsc::channel();
        let lose = Arc::clone(&loses);
        std::thread::spawn(move || {
            for client in listener.incoming().flatten() {
                let (server, lose, losing) = (server.clone(), Arc::clone(&lose), losing.clone());
                std::thread::spawn(move || pass(client, &server, &lose, &losing));
            }
        });
        Self { url, loses, lost }
    }
}

fn pass(
    mut client: TcpStream,
    server: &str,
    lose: &AtomicBool,
    losing: &mpsc::Sender<TcpStream>,
) -> std::io::Result<()> {
    let mut asked = Vec::new();
    while !asked.windows(4).any(|end| end == b"\r\n\r\n") {
        let mut some = [0; 4096];
        match client.read(&mut some)? {
            0 => return Ok(()),
            read => asked.extend_from_slice(&some[..read]),
        }
    }
    let head = String::from_utf8_lossy(&asked).to_ascii_lowercase();
    if head.contains("upgrade: websocket") {
        return client.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
    }
    let mut upstream = TcpStream::connect(server)?;
    upstream.write_all(&asked)?;
    let (mut sent, mut to) = (client.try_clone()?, upstream.try_clone()?);
    std::thread::spawn(move || std::io::copy(&mut sent, &mut to));
    let mut first = [0; 4096];
    let read = upstream.read(&mut first)?;
    if lose.swap(false, Ordering::SeqCst) {
        let _ = losing.send(client);
        return Ok(());
    }
    client.write_all(&first[..read])?;
    std::io::copy(&mut upstream, &mut client).map(|_| ())
}

/// A sign-in waits for its person on another page, so the app's own may be dropped meanwhile, or
/// frozen with an answer on its way: the next instance goes on with it, coming back to the app
/// asks at once, the approval is answered again where its answer was lost, and the account is
/// added though the socket after it is refused.
#[test]
fn a_sign_in_approved_while_the_app_was_away_adds_its_account() {
    be_lib_build_id::install("test");
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-away-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let kept = directory.join("device");
    std::fs::create_dir_all(&kept).expect("the guest's directory is made");
    let store = be_server::ServerStore::open(directory.join("server")).expect("a store opens");
    let runtime = tokio::runtime::Runtime::new().expect("a runtime starts");
    let cookie = runtime.block_on(async {
        let (profile, _) = store.register("ada@example.com", "Ada").await.unwrap();
        let session = store.browser_session(profile.account).await.unwrap();
        format!("be3-account={session}")
    });
    let server = be_host_server::start_embedded_server_at(
        "127.0.0.1:0",
        directory.join("server"),
        be_server::ServerConfig {
            sign_in_poll_interval: Duration::ZERO,
            ..be_host_server::embedded_config(be_server::push::PushConfig::DEFAULT)
        },
    )
    .expect("a server starts");
    let relay = Relay::to(&server.url);

    let (mut served, mut view) = started(&kept);
    let asked = stack::ask_core(
        &mut served.connection,
        CoreCommand::AddAccount(NewAccount::Server(ServerAccount {
            url: relay.url.clone(),
            gateway: None,
        })),
    );
    served.answer(asked);
    let code = loop {
        view = served.core(&view);
        if let Some(browser) = view.signing_in.as_ref().and_then(|it| it.browser.clone()) {
            break browser.code;
        }
    };
    drop(served);

    let (mut served, mut view) = started(&kept);
    let resumed = view.signing_in.clone().and_then(|it| it.browser);
    assert_eq!(resumed.map(|browser| browser.code), Some(code.clone()));
    crate::accounts::tests::approve(&server.url, &cookie, &code);
    relay.loses.store(true, Ordering::SeqCst);
    let came_back = |served: &mut Served| {
        let told = stack::lifecycle(&mut served.connection, Lifecycle::Foreground);
        served.answer(told);
    };
    came_back(&mut served);
    // Nor does it ask before its page shows: the account it adds is opened at once.
    served.report("stepped");
    assert!(
        relay.loses.load(Ordering::SeqCst),
        "it asked before it was shown"
    );
    let shown = stack::ask_core(&mut served.connection, CoreCommand::SignInShown);
    served.answer(shown);
    let _held = relay
        .lost
        .recv_timeout(Duration::from_secs(120))
        .expect("the sign-in is checked as the person comes back");
    came_back(&mut served);
    while view.accounts.is_empty() {
        view = served.core(&view);
        assert_eq!(view.sign_in_failed, None);
    }
    assert_eq!(view.accounts[0].email, "ada@example.com");
    assert_eq!(view.signing_in, None);
    drop(served);

    // Answered, it is not gone on with again.
    let (served, view) = started(&kept);
    assert_eq!(view.signing_in, None);
    assert_eq!(view.accounts.len(), 1);
    drop((served, server));
    let _ = std::fs::remove_dir_all(&directory);
}

/// The stack's instance over `directory`, started, and what it shows first.
pub(super) fn started(directory: &std::path::Path) -> (Served, CoreView) {
    let mut served = Served::reaching(
        directory.to_owned(),
        Some(Arc::new(be_lib_net::Native::default())),
    );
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
    let view = served.core(&CoreView::default());
    (served, view)
}
