use std::sync::Arc;
use std::time::Duration;

use be_block_client::Peer;
use be_block_content::ObjectId;
use be_block_content::presence::{ChannelKind, PresenceKind};
use be_block_graph::Access;
use be_block_store::FileStore;
use be_type_terminal::{
    Key, Modifiers, Terminal, TerminalContent, TerminalHost, TerminalKey, TerminalLine,
    TerminalMessage, TerminalSize,
};

use super::*;
use crate::replica::Session;
use crate::session::connect_live;
use crate::terminal_host::{Host, HostOptions};

pub(super) const PATIENCE: Duration = Duration::from_secs(60);
pub(super) const SIZE: TerminalSize = TerminalSize { cols: 60, rows: 12 };

pub(super) struct Setup {
    pub harness: Harness,
    pub owner: Tracker<MemoryStore>,
    pub block: Uuid,
}

impl Setup {
    pub async fn start() -> Self {
        let harness = Harness::start().await;
        let owner = Tracker::new(harness.owner().await, sources());
        let block = Uuid::now_v7();
        owner
            .peer()
            .create_block(
                block,
                TerminalContent::CONTENT_TYPE,
                BlockParent::Root,
                &BlockMetadata::named("Shell"),
                false,
            )
            .await
            .unwrap();
        Self {
            harness,
            owner,
            block,
        }
    }

    /// A terminal host's peer, signed in as an agent bound to the block, as on a machine the
    /// owner trusts less than their own devices.
    pub async fn agent(&self) -> Arc<Peer<FileStore>> {
        Arc::new(connect_live(&self.agent_settings().await.0).await.unwrap())
    }

    /// What `agent` signs in with, its account and that one's keys.
    pub async fn agent_settings(&self) -> (Settings, Uuid, be_block_keys::PublicIdentity) {
        let (settings, account, identity) =
            agent(&self.harness, &self.owner, Some(self.block)).await;
        self.owner
            .peer()
            .seal_share(self.block, account, &identity.public)
            .await
            .unwrap();
        (settings, account, identity)
    }

    /// A terminal host's peer signed in as an agent bound to the block, then lowered to
    /// `access`: a lowering outdates the key it was sealed, while its maker's other devices may
    /// be rotating.
    pub async fn agent_with(&self, access: Access) -> Arc<Peer<FileStore>> {
        let (settings, account, identity) = self.agent_settings().await;
        let peer = self.owner.peer();
        peer.share(self.block, account, access, &identity)
            .await
            .unwrap();
        Arc::new(connect_live(&settings).await.unwrap())
    }

    pub async fn viewer(&self) -> Viewer {
        Viewer {
            session: Session::open(
                self.owner.shared_peer(),
                self.block,
                sources()(),
                Vec::new(),
            )
            .await
            .unwrap(),
        }
    }

    pub async fn stop(self) {
        self.harness.stop().await;
    }
}

pub(super) fn host(machine: &str) -> Host {
    Host::new(HostOptions {
        command: vec!["sh".to_owned()],
        machine: machine.to_owned(),
        user: "agent".to_owned(),
        status: None,
    })
    .unwrap()
}

pub(super) async fn serve(
    host: &mut Host,
    peer: Arc<Peer<FileStore>>,
    block: Uuid,
    stopped: oneshot::Receiver<()>,
) -> Result<(), String> {
    let stopped = async {
        let _ = stopped.await;
    };
    // Boxed, as each frame that holds it takes its size of the test thread's 2 MiB stack.
    Box::pin(host.serve_until(peer, block, sources()(), stopped)).await
}

pub(super) struct Viewer {
    pub session: Session<MemoryStore, TerminalContent>,
}

impl Viewer {
    pub fn root(&self) -> Terminal {
        self.session
            .content()
            .map(|content| content.root())
            .unwrap_or_default()
    }

    pub fn hosts_present(&self) -> usize {
        self.session
            .presence()
            .iter()
            .filter(|peer| peer.kind == TerminalHost::ID)
            .count()
    }

    fn shown(&self, host: u64) -> Option<&[u8]> {
        self.session
            .presence()
            .iter()
            .find(|peer| peer.client == host && peer.kind == TerminalHost::ID)
            .map(|peer| peer.value.as_slice())
    }

    /// The client of the host on `machine`, by what it shows.
    pub fn client_of(&self, machine: &str) -> Option<u64> {
        self.session
            .presence()
            .iter()
            .filter(|peer| peer.kind == TerminalHost::ID)
            .find(|peer| {
                TerminalHost::decoded(&peer.value).is_some_and(|shown| shown.machine == machine)
            })
            .map(|peer| peer.client)
    }

    pub fn host(&self) -> Option<u64> {
        let host = self
            .session
            .content()?
            .field(ObjectId::ROOT, Terminal::HOST)?;
        self.shown(host).map(|_| host)
    }

    pub fn machine(&self) -> Option<String> {
        let value = self.shown(self.host()?)?;
        TerminalHost::decoded(value).map(|shown| shown.machine)
    }

    pub fn history(&self) -> Vec<TerminalLine> {
        self.root()
            .history
            .iter()
            .map(|line| (**line).clone())
            .collect()
    }

    pub fn text(&self) -> String {
        let root = self.root();
        root.history
            .iter()
            .chain(root.shown().iter())
            .map(|line| line.text.clone())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub async fn send(&mut self, message: TerminalMessage) {
        let host = self.host().expect("a host is writing the terminal");
        self.session
            .send(Some(host), TerminalMessage::ID, message.encoded());
        self.session.settle().await;
    }

    pub fn answered(&self, answer: &str) -> bool {
        self.text()
            .lines()
            .any(|line| line.ends_with(answer) && !line.contains("echo"))
    }

    pub async fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(TerminalMessage::Key(TerminalKey {
            key,
            modifiers,
            text: String::new(),
            pressed: true,
        }))
        .await;
    }

    pub async fn run(&mut self, line: &str) {
        self.send(TerminalMessage::Paste(line.to_owned())).await;
        self.key(Key::Enter, Modifiers::NONE).await;
    }

    pub async fn until(&mut self, what: &str, ready: impl Fn(&Self) -> bool) {
        let reached = tokio::time::timeout(PATIENCE, async {
            loop {
                if ready(self) {
                    return;
                }
                let woken = self.session.next().await;
                self.session.handle(woken).await.unwrap();
            }
        })
        .await;
        assert!(
            reached.is_ok(),
            "the viewer never {what}; it is {:?} with the holder {:?}, the terminal's host {:?} and {:?}, and the terminal holds:\n{}",
            self.session.client(),
            self.session.holder(),
            self.host(),
            self.session.status(),
            self.text()
        );
    }

    pub async fn leave(self) {
        self.session.close().await;
    }
}
