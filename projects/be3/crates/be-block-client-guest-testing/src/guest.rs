use std::{cell::RefCell, rc::Rc};

use be_block_client::{Credentials, Peer, PeerConfig, RefsDb};
use be_block_content::{BlockContent, BlockMetadata};
use be_block_graph::BlockParent;
use be_block_store::MemoryStore;
use be_type_text::{TextBlock, TextContent};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::{
    OpError, Outcome,
    guest::{Executor, Serve},
};

use crate::{ASK, Ask, Told};

type Answers = Rc<RefCell<Vec<Vec<u8>>>>;

pub struct BlockClient {
    executor: Executor,
    told: Answers,
}

impl Guest for BlockClient {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        let guest = Self {
            executor: Executor::new(Box::new(|_, _| {
                Serve::Done(Outcome::Err(OpError::Unsupported))
            })),
            told: Answers::default(),
        };
        // Work done outside a step (`enter`) asks for one to send its frames.
        guest.executor.set_waker(move || waker.wake());
        Ok(guest)
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        let (asks, frames): (Vec<_>, Vec<_>) = inbound
            .into_iter()
            .partition(|frame| frame.starts_with(ASK));
        for ask in asks {
            let told = Rc::clone(&self.told);
            self.executor.enter(|| {
                be_wasm_ops::guest::spawn(async move {
                    let answer = match be_wasm_schema::decode::<Ask>(&ask[ASK.len()..]) {
                        Ok(ask) => answer(ask).await.unwrap_or_else(Told::Failed),
                        Err(error) => Told::Failed(format!("the ask did not decode: {error}")),
                    };
                    let frame = be_wasm_schema::encode(&answer).expect("an answer encodes");
                    told.borrow_mut().push(frame);
                });
            });
        }
        self.executor.step(frames, outbound)?;
        outbound.append(&mut self.told.borrow_mut());
        Ok(Flow::Running)
    }
}

async fn answer(ask: Ask) -> Result<Told, String> {
    let Ask::Make {
        url,
        build,
        identity,
        token,
        organization,
        text,
    } = ask;
    be_lib_build_id::install(&build);
    let refs = RefsDb::open(std::path::Path::new("/data/be-refs.sqlite3"))
        .map_err(|error| format!("the refs database in /data did not open: {error}"))?;
    let peer = Peer::connect(
        PeerConfig::new(
            &url,
            be_block_keys::RecoverySecret::from_bytes(identity),
            Credentials::Token(token),
        )
        .organization(Some(organization))
        .refs(refs),
        MemoryStore::new(),
    )
    .await
    .map_err(|error| format!("the peer did not connect: {error}"))?;
    let workspace = peer
        .create_block(
            uuid::Uuid::now_v7(),
            be_type_workspace::WorkspaceContent::CONTENT_TYPE,
            BlockParent::Root,
            &BlockMetadata::named("Made in a guest"),
            false,
        )
        .await
        .map_err(|error| format!("the workspace was not made: {error}"))?
        .id;
    let block = peer
        .create::<TextContent>(BlockParent::Block(workspace))
        .await
        .map_err(|error| format!("the note was not made: {error}"))?;
    match peer.save(block, &TextBlock::of(&text), None).await {
        Ok(be_block_client::Saved::Published(_)) => Ok(Told::Made { block }),
        Ok(saved) => Err(format!("the note was not published: {saved:?}")),
        Err(error) => Err(format!("the note was not saved: {error}")),
    }
}

be_wasm_guest_abi::guest!(BlockClient);
