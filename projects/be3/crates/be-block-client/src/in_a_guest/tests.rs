use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

use crate::{Credentials, Peer, PeerConfig};
use be_block_keys::RecoverySecret;
use be_block_store::MemoryStore;
use be_type_text::{TextBlock, TextContent};
use be_wasm_host::{
    Stored,
    sandbox::{self, Config, Grants, Instance, Source, Staged},
};

use be_block_client_guest_testing::{Ask, ENTRY, Told};

mod a_guest_peer_reaches_the_server_through_its_granted_network_and_keeps_its_refs_in_its_directory;

const GUEST: &[u8] = include_bytes!(env!("BLOCK_CLIENT_GUEST_WASM"));

/// The guest as be-tool-package stages it: standalone, naming no library.
fn staged() -> Staged {
    Staged::new(
        ENTRY.to_owned(),
        Arc::new(move |name| match name {
            ENTRY => Ok(Stored::Bytes(GUEST.to_vec())),
            _ => Err(format!("{name} is not staged")),
        }),
    )
}

/// The guest, spawned with the network, timers and `directory` granted.
fn spawn(directory: std::path::PathBuf) -> (Instance, mpsc::Receiver<()>) {
    let (wake, woken) = mpsc::channel();
    let instance = sandbox::spawn(
        Source::App(staged()),
        Config {
            name: "block client guest".to_owned(),
            memory_limit: 1 << 30,
            display: None,
            clock: be_wasm_host::Clock::default(),
            grants: Grants {
                net: Some(Arc::new(be_lib_net::Native::default())),
                timers: true,
                files: Some(directory),
                ..Grants::default()
            },
        },
        Arc::new(move || {
            let _ = wake.send(());
        }),
    )
    .expect("the guest spawns");
    (instance, woken)
}

/// What the guest answers next.
fn told(instance: &mut Instance, woken: &mpsc::Receiver<()>) -> Told {
    loop {
        let frames = instance.receive().expect("the guest runs");
        if let Some(told) = frames.iter().find_map(|frame| Told::read(frame)) {
            return told;
        }
        woken
            .recv_timeout(Duration::from_secs(120))
            .expect("the guest answers in time");
    }
}

/// A peer of the account `identity` and `token` sign in to, on `url`.
async fn peer(
    url: &str,
    identity: [u8; 32],
    token: &str,
    organization: Option<uuid::Uuid>,
) -> Peer<MemoryStore> {
    Peer::connect(
        PeerConfig::new(
            url,
            RecoverySecret::from_bytes(identity),
            Credentials::Token(token.to_owned()),
        )
        .organization(organization),
        MemoryStore::new(),
    )
    .await
    .expect("the peer connects")
}
