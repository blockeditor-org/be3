//! Having the account open, one on a server, go on without it on this device alone: what that takes
//! and leaves (`look`), and all its files had here and then given to a local account (`detach`),
//! which the accounts kept here do not list yet. be-block-type-host's `detach` does it.

use std::sync::{Arc, Mutex, PoisonError};

use be_block_client::ClientError;
use be_block_type_host::detach::{self, Had, Lacking, Settles};
use be_block_type_host::transfer::Asked;
use be_wasm_stack_api::{Fetched, LackingRow, Leaves, OthersRow};
use uuid::Uuid;

use crate::attach::{Local, not_carried, shared_by};
use crate::calls::{Ask, At, call};
use crate::worker::Tasks;
use crate::{Request, worker};

/// How far `detach` is, and whether it is to go on.
#[derive(Clone, Default)]
pub struct Going(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    fetched: Fetched,
    /// Everything is here, and the local account is given it.
    giving: bool,
    cancelled: bool,
}

/// What `detach` came to.
pub enum Outcome {
    /// The local account has all the files.
    Done,
    /// Nothing was detached, as these can't be had.
    Lacking(Vec<(Uuid, LackingRow)>),
    /// It was cancelled, or the connection went: done again it goes on from there.
    CutOff,
}

impl Going {
    pub fn fetched(&self) -> Fetched {
        self.state().fetched
    }

    /// Whether the local account is being given the files, which is not cancelled any more.
    pub fn giving(&self) -> bool {
        self.state().giving
    }

    /// Has nothing be given to the local account. Whether it is not.
    pub fn cancel(&self) -> bool {
        let mut state = self.state();
        state.cancelled |= !state.giving;
        state.cancelled
    }

    fn give(&self) -> bool {
        let mut state = self.state();
        state.giving = !state.cancelled;
        state.giving
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What detaching the account open takes, and what stays with it. The companies it belongs to are
/// not its stack's to know. None where the connection went meanwhile.
pub fn look() -> impl Request<Result<Option<Leaves>, String>> {
    call(Ask::reads("look at the account"), async move |at: At| {
        let found = match detach::find(&*at.peer).await {
            Ok(found) => found,
            Err(error) if cut_off(&error) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let others = found.others.iter().map(|other| OthersRow {
            name: other.name.clone(),
            by: shared_by(other.owner, &at.peer),
        });
        Ok(Some(Leaves {
            files: found.files.len() as u64,
            bytes: found.bytes(),
            others: others.collect(),
            kept_private: found.kept_private,
            companies: Vec::new(),
        }))
    })
}

/// Has every file of the account open here, telling `going` how far it is, and then gives them to
/// `to`, which has nothing else: what an earlier one that was stopped gave it goes first. The
/// account is called `name`. It goes on without what the server lost of
/// the files `without`.
pub fn detach(
    to: Local,
    name: String,
    without: Vec<Uuid>,
    going: Going,
) -> impl Request<Result<Outcome, String>> {
    call(Ask::reads("detach the account"), async move |at: At| {
        let had = |had: Had| {
            going.state().fetched = Fetched {
                files: had.files,
                of: had.of,
                bytes: had.bytes,
            };
            crate::changes::wake();
        };
        let mut modules = InLoop(&at.tasks);
        let gathered = detach::gather(&*at.peer, &without, &mut modules, &had);
        let found = match gathered.await {
            Ok(Ok(found)) => found,
            Ok(Err(lacking)) => return Ok(Outcome::Lacking(rows(lacking))),
            Err(error) if cut_off(&error) => return Ok(Outcome::CutOff),
            Err(error) => return Err(error.into()),
        };
        if !going.give() {
            return Ok(Outcome::CutOff);
        }
        crate::changes::wake();
        let config = to.config(&at.config);
        let given = async {
            let refs = crate::refs(&config)?;
            refs.forget("", config.account, config.organization)?;
            let to = worker::local(&config)?;
            detach::detach(&*at.peer, &*to, &found, &name).await
        };
        let given = given.await;
        // Once it is given them nothing is left to cancel.
        going.state().giving = matches!(given, Ok(Ok(())));
        match given {
            Ok(Ok(())) => Ok(Outcome::Done),
            Ok(Err(lacking)) => Ok(Outcome::Lacking(rows(lacking))),
            Err(error) if cut_off(&error) => Ok(Outcome::CutOff),
            Err(error) => Err(error.into()),
        }
    })
}

/// Whether the server was not reached, or no longer.
fn cut_off(error: &ClientError) -> bool {
    error.is_unreachable() || matches!(error, ClientError::Unanswered)
}

fn rows(lacking: Vec<Lacking>) -> Vec<(Uuid, LackingRow)> {
    let row = |lacking: Lacking| {
        let why = not_carried(lacking.why);
        let name = lacking.name;
        (lacking.block, LackingRow { name, why })
    };
    lacking.into_iter().map(row).collect()
}

/// The worker's loop, which opens what is to be sealed.
struct InLoop<'a>(&'a Tasks);

impl Settles for InLoop<'_> {
    fn settle(&mut self, blocks: Vec<(Uuid, Uuid)>) -> Asked<'_, Result<(), ClientError>> {
        Box::pin(async move {
            match self.0.settled(blocks).await {
                true => Ok(()),
                false => Err(ClientError::Unanswered),
            }
        })
    }
}
