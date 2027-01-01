//! Attaching a local account of this device to the account open, one on a server: what that brings
//! is compared (`compare`), added (`add`), and the local account let go of once all of it is there
//! (`finish`). be-block-type-host's `attach` does it. Files that another account has are had from
//! that one first, where this device holds it too (`offer`, `take`).

use be_block_client::{ClientError, Peer, contacts};
use be_block_keys::{ContactCard, RecoverySecret};
use be_block_protocol::ErrorCode;
use be_block_store::ObjectStore;
use be_block_type_host::attach::{self, Arrives, Lists, Names, NotAttached, Row, Survey, Why};
use be_block_type_host::transfer::Asked;
use be_sdk_type_api::{Change, Description};
use be_wasm_stack_api::{ApartRow, AttachedRow, Lies, NotCarried, SharedBy, SharedIn, There};
use uuid::Uuid;

use crate::calls::{Ask, At, Unmade, call};
use crate::version::LoopCalls;
use crate::{Config, Request, worker};

/// A local account of this device, whose stack does not run.
#[derive(Clone)]
pub struct Local {
    pub account: Uuid,
    pub identity: [u8; 32],
    pub name: String,
}

impl Local {
    /// The stack it would run.
    pub(crate) fn config(&self, beside: &Config) -> Config {
        Config {
            local: true,
            server_url: String::new(),
            token: String::new(),
            account: self.account,
            organization: self.account,
            identity: self.identity,
            display_name: self.name.clone(),
            email: String::new(),
            data_dir: beside.data_dir.clone(),
            clock: beside.clock.clone(),
        }
    }

    fn names(&self) -> Names {
        Names {
            account: self.name.clone(),
            workspace: format!("Files from {}", self.name),
            unfiled: "Unfiled".to_owned(),
        }
    }

    async fn survey(&self, at: &At) -> Result<Survey, Unmade> {
        let local = worker::local(&self.config(&at.config))?;
        let (mut modules, names) = (InLoop(&at.loops), self.names());
        let surveyed = attach::survey(&*local, &*at.peer, &mut modules, &names);
        surveyed.await.map_err(unmade)
    }
}

/// Another account of this device on the server of the one open.
#[derive(Clone)]
pub struct Beside {
    pub account: Uuid,
    pub identity: [u8; 32],
    pub token: String,
    pub name: String,
    pub email: String,
}

impl Beside {
    async fn peer(&self, beside: &Config) -> Result<Peer<worker::Store>, ClientError> {
        let config = Config {
            account: self.account,
            identity: self.identity,
            token: self.token.clone(),
            display_name: self.name.clone(),
            email: self.email.clone(),
            local: false,
            server_url: beside.server_url.clone(),
            organization: beside.organization,
            data_dir: beside.data_dir.clone(),
            clock: beside.clock.clone(),
        };
        worker::beside(&config).await
    }

    fn card(&self) -> ContactCard {
        let identity = RecoverySecret::from_bytes(self.identity);
        contacts::card(self.account, &identity, &self.name, &self.email)
    }
}

/// What attaching brings, as it is shown and as it is asked for.
#[derive(Clone)]
pub struct Compared {
    rows: Vec<Row>,
    pub shown: be_wasm_stack_api::Compared,
}

/// What is left of a local account whose files were added (`finish`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Left {
    /// All of it is there, so what this device kept of it went.
    Nothing,
    /// Not all is sent yet.
    Sending,
    Some,
}

/// What attaching `local` to the account open brings.
pub fn compare(local: Local) -> impl Request<Result<Compared, String>> {
    call(Ask::reads("compare accounts"), async move |at: At| {
        let survey = local.survey(&at).await?;
        let lacks = survey.lacks();
        let Survey { rows, apart, .. } = survey;
        Ok(Compared {
            shown: be_wasm_stack_api::Compared {
                rows: rows.iter().map(|row| shown(row, &at.peer)).collect(),
                apart: (apart.into_iter())
                    .map(|apart| ApartRow {
                        name: apart.name,
                        lies: match apart.lies {
                            attach::Lies::Elsewhere => Lies::Elsewhere,
                            attach::Lies::TrashedHere => Lies::TrashedHere,
                            attach::Lies::TrashedThere => Lies::TrashedThere,
                        },
                    })
                    .collect(),
                lacks,
            },
            rows,
        })
    })
}

/// Has all that `compared` shows wait to be sent, which the stack does once it starts again: it
/// reads what was added then. Whether it did: not where the two accounts have changed since.
pub fn add(local: Local, compared: &Compared) -> impl Request<Result<bool, String>> + use<> {
    let rows = compared.rows.clone();
    call(Ask::of("attach an account"), async move |at: At| {
        let from = worker::local(&local.config(&at.config))?;
        let (mut modules, names) = (InLoop(&at.loops), local.names());
        let added = attach::attach(&*from, &*at.peer, &mut modules, &names, &rows);
        match added.await {
            Ok(()) => Ok(true),
            Err(NotAttached::Changed) => Ok(false),
            Err(error) => Err(unmade(error)),
        }
    })
}

/// Has `from` offer the account open those of the files `compared` says another account has that are
/// its own. Answers what it offered: nothing of it moves until it is taken (`take`).
pub fn offer(from: Beside, compared: &Compared) -> impl Request<Result<Vec<Uuid>, String>> + use<> {
    let another = |row: &&Row| matches!(row.arrives, Arrives::Another { .. });
    let blocks: Vec<Uuid> = (compared.rows.iter())
        .filter(another)
        .filter_map(|row| row.block)
        .collect();
    call(Ask::rekeying("offer files"), async move |at: At| {
        let peer = match from.peer(&at.config).await {
            Err(ClientError::Refused(ErrorCode::InvalidCredentials, _)) => {
                let name = &from.name;
                let ended = format!("The sign-in of “{name}” ended. Sign in to it again.");
                return Err(Unmade::Refused(ended));
            }
            peer => peer?,
        };
        // It could send none of it once the files are not its own.
        if peer.pending().operations > 0 || !peer.unsealed_here().is_empty() {
            return Err(Unmade::Refused(format!(
                "“{}” has changes on this device that were not sent. Open it, and come back once \
                 they are.",
                from.name
            )));
        }
        let cards = [&from.card(), &at.card()];
        Ok(peer.hand_over(&at.peer, cards, &blocks).await?)
    })
}

/// Has the account open take `blocks`, which `from` offered it, to the top of its own files, and
/// `from` no longer read them. `signed_in` is that account, while this device has it.
pub fn take(
    from: Uuid,
    signed_in: Option<Beside>,
    blocks: Vec<Uuid>,
) -> impl Request<Result<(), String>> {
    call(Ask::rekeying("take files over"), async move |at: At| {
        at.peer.take_over(from, &blocks).await?;
        if let Some(from) = signed_in {
            let unlisted = async {
                let peer = from.peer(&at.config).await?;
                attach::unlist(&peer, &mut InLoop(&at.loops), &blocks).await
            };
            // They are this account's all the same.
            if let Err(error) = unlisted.await {
                eprintln!(
                    "be-host-stack: what was taken over stays listed where it was: {error:?}"
                );
            }
        }
        Ok(())
    })
}

/// Lets go of what this device keeps of `local`, whose files were added, once all of them are at
/// the server.
pub fn finish(local: Local) -> impl Request<Result<Left, String>> {
    call(Ask::reads("finish attaching"), async move |at: At| {
        if at.peer.pending().operations > 0 {
            return Ok(Left::Sending);
        }
        // What was refused counts as brought, and only the local account has the rest of it.
        if !at.peer.unsent().is_empty() {
            return Ok(Left::Some);
        }
        if !local.survey(&at).await?.rows.is_empty() {
            return Ok(Left::Some);
        }
        let config = local.config(&at.config);
        let gone = crate::refs(&config)
            .and_then(|refs| refs.forget("", config.account, config.organization));
        gone.map_err(ClientError::from)?;
        Ok(Left::Nothing)
    })
}

fn unmade(error: NotAttached) -> Unmade {
    match error {
        NotAttached::Failed(error) => Unmade::Server(error),
        NotAttached::Unlisted(why) => Unmade::Refused(why),
        NotAttached::NoPlace => Unmade::Refused(
            "The server has no free place for these files. Use a different account.".to_owned(),
        ),
        NotAttached::Stopped | NotAttached::Changed => {
            Unmade::Refused("Something changed meanwhile.".to_owned())
        }
    }
}

/// `row` as it is shown to the account of `peer`.
fn shown<S: ObjectStore>(row: &Row, peer: &Peer<S>) -> AttachedRow {
    use be_wasm_stack_api::Arrives as Shown;
    AttachedRow {
        name: row.name.clone(),
        arrives: match row.arrives {
            Arrives::Workspace => Shown::Workspace,
            Arrives::MyFiles { own: true } => Shown::MyFiles,
            Arrives::MyFiles { own: false } => Shown::MyFilesBeside,
            Arrives::Added { .. } => Shown::Added,
            Arrives::Changed => Shown::Changed,
            Arrives::Deleted => Shown::Deleted,
            Arrives::Moved { .. } => Shown::Moved,
            Arrives::Back { .. } => Shown::Back,
            Arrives::Another { .. } => Shown::Another,
            Arrives::Stays(why) => Shown::Stays(not_carried(why)),
        },
        shared: row.shared.as_ref().map(|shared| SharedIn {
            name: (shared.name.clone()).filter(|_| row.block != Some(shared.block)),
            by: shared_by(shared.owner, peer),
        }),
        there: match (&row.there, row.arrives) {
            (Some(attach::There::In(name)), _) => Some(There::In(name.clone())),
            (Some(attach::There::SameName), _) => Some(There::SameName),
            (None, Arrives::Another { of }) => {
                (of.and_then(|of| peer.contact_name(of))).map(There::Of)
            }
            (None, _) => None,
        },
        blocks: row.blocks,
        bytes: row.bytes,
    }
}

/// Whose what `owner` owns is, to the account of `peer`.
pub(crate) fn shared_by<S: ObjectStore>(owner: Option<Uuid>, peer: &Peer<S>) -> SharedBy {
    match owner {
        Some(owner) if owner == peer.account() => SharedBy::You,
        owner => {
            let name = owner.and_then(|owner| peer.contact_name(owner));
            name.map_or(SharedBy::Someone, SharedBy::Contact)
        }
    }
}

pub(crate) fn not_carried(why: Why) -> NotCarried {
    match why {
        Why::Unread => NotCarried::Damaged,
        Why::Lost => NotCarried::Lost,
        Why::Newer => NotCarried::Newer,
        Why::Forged => NotCarried::Forged,
        Why::Unsaved => NotCarried::Unsaved,
        Why::SetAside => NotCarried::SetAside,
        Why::BothWrote => NotCarried::BothWrote,
        Why::Locked => NotCarried::Locked,
    }
}

/// The type modules, asked beside the worker's loop, which holds them.
struct InLoop<'a>(&'a LoopCalls);

impl Lists for InLoop<'_> {
    fn folder(&mut self, name: &str) -> Asked<'_, Option<Uuid>> {
        let name = name.to_owned();
        let folder = (self.0)
            .call(move |replicas, ctx| Box::pin(async move { replicas.folder(ctx, &name).await }));
        Box::pin(async move { folder.await.ok().flatten() })
    }

    fn list(
        &mut self,
        kind: Uuid,
        content: Option<Vec<u8>>,
        change: Change,
    ) -> Asked<'_, Result<Option<(Vec<u8>, Description)>, String>> {
        let listed = (self.0).call(move |replicas, ctx| {
            Box::pin(async move {
                let client = be_block_content::be_block_model::local_client();
                let Some(listed) = (replicas.apply(ctx, kind, content, client, change)).await?
                else {
                    return Ok(None);
                };
                let described = replicas.describe(ctx, kind, &listed).await;
                let described = described.ok_or("what it lists does not read")?;
                Ok(Some((listed, described)))
            })
        });
        Box::pin(async move { listed.await? })
    }
}
