//! What the server is asked: each call is one function, which says what the worker must know of it
//! before it runs (`Ask`), holds what runs there, and answers a future. They run in the lane beside
//! the worker's loop (`Served`), one at a time in the order they were made. What needs the open
//! replicas, or only the device, is a function of the same shape that runs in the loop (`in_loop`).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use be_block_client::{ClientError, Peer, ask, contacts};
use be_block_graph::Access;
use be_block_keys::{ContactCard, InviteCode};
use be_wasm_ops::guest::LocalFuture;
use uuid::Uuid;

use crate::accounts::AgentCredentials;
use crate::replies::Reply;
use crate::version::{Here, LoopCalls};
use crate::worker::{Adding, Command, Shared, Store, Tasks, reach_may_change, tend};
use crate::{Config, Invite, Request, replies, send};

/// What the worker must know of a call without running it.
pub(crate) struct Ask {
    /// What it is, for a busy reason (`Command::name`).
    pub(crate) name: &'static str,
    /// The block it is about, which the server must know everything of first (`Tasks::sent`).
    pub(crate) block: Option<Uuid>,
    /// Whether it changes who holds the block's keys (`Command::rekeys`).
    pub(crate) rekeys: bool,
    /// What a person asked for with it (`Command::asked_for`).
    pub(crate) asked_for: Option<(&'static str, &'static str)>,
    /// What it is refused with where no server answers; none for one the device may answer.
    pub(crate) offline: Option<&'static str>,
    /// Whether it reads all that lies in `block` too: it has what this device made sent itself
    /// (`files::collected`), and `block` goes on changing meanwhile.
    pub(crate) tree: bool,
    /// Whether it only reads, so that one cut off did nothing and is asked again as one never sent.
    pub(crate) reads: bool,
}

/// A call on its way to the worker.
pub(crate) struct Call {
    pub(crate) ask: Ask,
    /// Runs the call, or answers it as refused; where the server never said how it went, whether it
    /// was sent.
    pub(crate) work: Box<dyn FnOnce(Result<At, &'static str>) -> LocalFuture<Option<bool>> + Send>,
}

/// What a call reaches on the worker.
pub(crate) struct At {
    pub(crate) peer: Arc<Peer<Store>>,
    pub(crate) shared: Arc<Mutex<Shared>>,
    pub(crate) tasks: Tasks,
    pub(crate) config: Arc<Config>,
    /// The worker's loop, for what needs the open replicas.
    pub(crate) loops: LoopCalls,
    pub(crate) uploads: Adding,
}

/// Why a call did not do what it was asked.
pub(crate) enum Unmade {
    Server(ClientError),
    Refused(String),
}

impl From<ClientError> for Unmade {
    fn from(error: ClientError) -> Self {
        Self::Server(error)
    }
}

/// Sends the call now, not as its answer is first waited on, so calls keep the order they are made
/// in. The answer comes as the page takes the `Seen` with what the call did.
pub(crate) fn call<T: Send + 'static, F: Future<Output = Result<T, Unmade>> + 'static>(
    ask: Ask,
    work: impl FnOnce(At) -> F + Send + 'static,
) -> impl Request<Result<T, String>> {
    let (reply, answer) = replies::pair();
    let (offline, reads) = (ask.offline, ask.reads);
    send(Command::Call(Call {
        ask,
        work: Box::new(move |at| {
            Box::pin(async move {
                let sent = at.as_ref().is_ok_and(|at| at.peer.is_attached());
                let done = match at {
                    Ok(at) => work(at).await,
                    Err(refused) => Err(Unmade::Refused(refused.to_owned())),
                };
                let unheard = matches!(
                    &done,
                    Err(Unmade::Server(error))
                        if error.is_unreachable() || matches!(error, ClientError::Unanswered)
                );
                reply.send(done.map_err(|error| match (error, offline) {
                    (Unmade::Server(_), _) if unheard && sent && !reads => UNHEARD.to_owned(),
                    (Unmade::Server(error), Some(offline)) if error.is_unreachable() => {
                        offline.to_owned()
                    }
                    (Unmade::Server(error), _) => error.to_string(),
                    (Unmade::Refused(why), _) => why,
                }));
                unheard.then_some(sent)
            })
        }),
    }));
    answer
}

/// What the worker must know of work in its loop without running it.
pub(crate) struct LoopAsk {
    /// What it is, for a busy reason (`Command::name`).
    pub(crate) name: &'static str,
    /// The block it is about (`Command::subject`).
    pub(crate) block: Option<Uuid>,
    /// What a person asked for with it (`Command::asked_for`).
    pub(crate) asked_for: Option<(&'static str, &'static str)>,
}

impl LoopAsk {
    pub(crate) fn of(name: &'static str) -> Self {
        Self {
            name,
            block: None,
            asked_for: None,
        }
    }

    pub(crate) fn on(name: &'static str, block: Uuid) -> Self {
        Self {
            block: Some(block),
            ..Self::of(name)
        }
    }
}

/// Has the worker's loop, which holds the open replicas, do `work`, sent as a `call` is. It asks the
/// server nothing: one that does not answer would hold up all typing. What does is read beside the
/// loop (`from_loop`), which it enters again for the replicas (`LoopCalls::call`).
pub(crate) fn in_loop<T: Send + 'static>(
    ask: LoopAsk,
    work: impl AsyncFnOnce(Here<'_>) -> Result<T, String> + Send + 'static,
) -> impl Request<Result<T, String>> {
    from_loop(ask, async move |here, reply| reply.send(work(here).await))
}

/// `in_loop` for work whose answer comes after its turn in the loop: it goes to the `Reply`.
pub(crate) fn from_loop<T: Send + 'static>(
    ask: LoopAsk,
    work: impl AsyncFnOnce(Here<'_>, Reply<Result<T, String>>) + Send + 'static,
) -> impl Request<Result<T, String>> {
    let (reply, answer) = replies::pair();
    send(Command::Loop(
        ask,
        Box::new(move |here| Box::pin(work(here, reply))),
    ));
    answer
}

impl Ask {
    pub(crate) fn of(name: &'static str) -> Self {
        Self {
            name,
            block: None,
            rekeys: false,
            asked_for: None,
            offline: Some(NEEDS_CONNECTION),
            tree: false,
            reads: false,
        }
    }

    pub(crate) fn reads(name: &'static str) -> Self {
        Self::of(name).reading()
    }

    /// Reads all that lies in `block`, from the device where the server does not answer.
    pub(crate) fn tree(name: &'static str, block: Uuid) -> Self {
        Self {
            offline: None,
            tree: true,
            ..Self::on(name, block).reading()
        }
    }

    fn on(name: &'static str, block: Uuid) -> Self {
        Self {
            block: Some(block),
            ..Self::of(name)
        }
    }

    fn reading(self) -> Self {
        Self {
            reads: true,
            ..self
        }
    }

    /// Changes who reads what it is about, which the call finds itself.
    pub(crate) fn rekeying(name: &'static str) -> Self {
        Self {
            rekeys: true,
            ..Self::of(name)
        }
    }

    fn sharing(name: &'static str, block: Uuid, asked_for: &'static str) -> Self {
        Self {
            rekeys: true,
            asked_for: Some((asked_for, "changed")),
            offline: Some(OFFLINE_SHARING),
            ..Self::on(name, block)
        }
    }
}

/// What a change to who can read a block answers offline: it needs the server.
const OFFLINE_SHARING: &str =
    "You're offline. Sharing changes need a connection; try again once you're back online.";
/// What leaving a block answers offline.
const OFFLINE_LEAVING: &str =
    "You're offline. Leaving needs a connection; try again once you're back online.";
/// What approving another device answers offline.
const OFFLINE_PAIRING: &str =
    "You're offline. Adding a device needs a connection; try again once you're back online.";

pub(crate) const NEEDS_CONNECTION: &str =
    "This needs a connection to the server. Try again once be-host is back online.";
/// What a call that changes something answers when the server was asked and never said how it went:
/// it is not to be asked again unseen, as it could be done twice.
const UNHEARD: &str =
    "The connection was lost before the server answered, so this may have been done.";

/// Gives `account` `access` to `block`; answers whether the server did, or the refusal
/// to show where the person shared (offline, it needs the server).
pub fn set_access(block: Uuid, account: Uuid, access: Access) -> impl Request<Result<(), String>> {
    call(
        Ask::sharing("set access", block, "Sharing"),
        async move |at: At| {
            let verified = at
                .shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contacts
                .iter()
                .find(|contact| contact.account == account)
                .and_then(|contact| {
                    Some(be_block_keys::PublicIdentity {
                        public: contact.public()?,
                        signing: contact.signing()?,
                    })
                });
            let granted = match verified {
                _ if account == be_block_graph::ANYONE_INSIDE => {
                    at.peer.open_inside(block, access).await
                }
                Some(identity) => at.peer.share(block, account, access, &identity).await,
                None => at.peer.grant(block, account, access).await,
            };
            at.tend().await;
            // A member this device revoked goes from what it hosts now, whatever the server
            // does about it.
            crate::hosting::recheck(&at.peer, &at.shared, &at.tasks);
            Ok(granted?)
        },
    )
}

/// Offers ownership of `block`, which the account owns, to `account`, or withdraws the offer
/// when `account` is the signed-in one (`Peer::transfer`); answers whether the server took
/// it, or the refusal to show (offline, it needs the server).
pub fn transfer_ownership(block: Uuid, account: Uuid) -> impl Request<Result<(), String>> {
    call(
        Ask::sharing("transfer ownership", block, "Ownership"),
        async move |at: At| {
            let offered = at.peer.transfer(block, account).await;
            at.tend().await;
            Ok(offered?)
        },
    )
}

/// What accepting ownership of a block answers when the account already holds as many blocks
/// as one account may make in the organization, which a block it takes counts against.
pub(crate) const TOO_MANY_TO_ACCEPT: &str = "You already have as many blocks as one account can hold \
     here, so you can't take this one yet. The offer stands until you make room.";

/// Accepts ownership of `block`, which its owner offered the account (`Peer::accept_ownership`);
/// answers as `transfer_ownership` does.
pub fn accept_ownership(block: Uuid) -> impl Request<Result<(), String>> {
    call(
        Ask::sharing("accept ownership", block, "Ownership"),
        async move |at: At| {
            let accepted = at.peer.accept_ownership(block).await;
            at.tend().await;
            at.tasks.owner_offers(&at.peer, &at.shared);
            accepted.map_err(acceptance_failed)
        },
    )
}

/// Why accepting ownership of a block failed with `error`, in the host's words.
pub(crate) fn acceptance_failed(error: ClientError) -> Unmade {
    match error {
        ClientError::Refused(be_block_protocol::ErrorCode::OverQuota, _) => {
            Unmade::Refused(TOO_MANY_TO_ACCEPT.to_owned())
        }
        error => error.into(),
    }
}

/// Sets how the signed-in account is notified about `block`.
pub fn set_mute(
    block: Uuid,
    mode: be_block_protocol::NotifyMode,
) -> impl Request<Result<(), String>> {
    call(Ask::of("set mute"), async move |at: At| {
        at.peer.set_mute(block, mode).await?;
        let mut held = at.shared.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(mutes) = held.mutes.as_mut() {
            match mode {
                be_block_protocol::NotifyMode::All => mutes.remove(&block),
                mode => mutes.insert(block, mode),
            };
            crate::changes::post(crate::Changes {
                mutes: true,
                ..crate::Changes::default()
            });
            held.progressed += 1;
        }
        Ok(())
    })
}

/// The server's VAPID public key, which a browser subscribes with.
pub fn push_key() -> impl Request<Result<Vec<u8>, String>> {
    call(Ask::of("push key").reading(), async move |at: At| {
        Ok(at.peer.push_key().await?)
    })
}

/// Registers this device's push endpoint for the signed-in account.
pub fn register_push_endpoint(
    endpoint: be_block_protocol::PushEndpoint,
) -> impl Request<Result<(), String>> {
    call(Ask::of("register push endpoint"), async move |at: At| {
        Ok(at.peer.register_endpoint(endpoint).await?)
    })
}

pub fn unregister_push_endpoint(address: String) -> impl Request<Result<(), String>> {
    call(Ask::of("unregister push endpoint"), async move |at: At| {
        Ok(at.peer.unregister_endpoint(address).await?)
    })
}

/// Leaves a block shared with this account; answers whether it did, or the refusal to show
/// where the person left (offline, it needs the server).
pub fn leave(block: Uuid) -> impl Request<Result<(), String>> {
    let ask = Ask {
        rekeys: true,
        asked_for: Some(("The block", "left")),
        offline: Some(OFFLINE_LEAVING),
        ..Ask::on("leave", block)
    };
    call(ask, async move |at: At| {
        let left = at.peer.leave(block).await;
        at.tasks.refresh(&at.peer, &at.shared, block);
        Ok(left?)
    })
}

/// Adds the device that asked as `from`, whose person typed `code`.
pub fn approve_pairing(from: u64, code: String) -> impl Request<Result<(), String>> {
    let ask = Ask {
        asked_for: Some(("The device", "added")),
        offline: Some(OFFLINE_PAIRING),
        ..Ask::of("approve pairing")
    };
    call(
        ask,
        async move |at: At| Ok(approve(&at, from, &code).await?),
    )
}

pub fn list_members() -> impl Request<Result<MemberList, String>> {
    call(Ask::of("list members").reading(), async move |at: At| {
        at.members(Ok(())).await
    })
}

pub fn set_role(
    account: Uuid,
    role: be_block_protocol::OrganizationRole,
) -> impl Request<Result<MemberList, String>> {
    call(Ask::of("set role"), async move |at: At| {
        let changed = at.peer.set_role(account, role).await;
        at.members(changed).await
    })
}

pub fn remove_member(account: Uuid) -> impl Request<Result<MemberList, String>> {
    call(Ask::of("remove member"), async move |at: At| {
        let removed = at.peer.remove_member(account).await;
        at.members(removed).await
    })
}

/// The organization's members, and those of them no record in its log signed in
/// (`Peer::unsigned_members`): every such member, to an administrator. A person signs in as they
/// accept an invitation, so one listed here is a member the server added on its own.
#[derive(Clone, Debug, Default)]
pub struct MemberList {
    pub members: Vec<be_block_protocol::Member>,
    pub unsigned: Vec<Uuid>,
}

/// The person's own agents in the organization open: the members it made, bound to no block.
pub async fn agents() -> Result<Vec<be_block_protocol::Agent>, String> {
    own_agents(list_members().await?)
}

/// Removes one of the person's own agents (`Op::DeleteAgent`); answers those left. Anything else
/// is refused here, before the server is asked: an administrator removes any member.
pub async fn remove_agent(agent: Uuid) -> Result<Vec<be_block_protocol::Agent>, String> {
    let own = agents().await?;
    if own.iter().all(|listed| listed.account != agent) {
        return Err("That is not one of your agents.".to_owned());
    }
    own_agents(remove_member(agent).await?)
}

fn own_agents(listed: MemberList) -> Result<Vec<be_block_protocol::Agent>, String> {
    let me = crate::account().ok_or_else(|| replies::NO_STACK.to_owned())?;
    Ok(listed
        .members
        .into_iter()
        .filter(|member| member.created_by == Some(me) && member.bound_to.is_none())
        .map(|member| be_block_protocol::Agent {
            account: member.account,
            name: member.display_name,
            email: member.email,
        })
        .collect())
}

/// Makes an invitation into the organization open, as an editor, and answers its link.
pub fn create_invitation() -> impl Request<Result<String, String>> {
    let ask = Ask {
        asked_for: Some(("The invitation", "made")),
        ..Ask::of("create invitation")
    };
    call(ask, async move |at: At| Ok(invite(&at).await?))
}

/// The organization's invitations, newest first; an administrator's only.
pub fn list_invitations() -> impl Request<Result<Vec<Invite>, String>> {
    call(
        Ask::of("list invitations").reading(),
        async move |at: At| Ok(invitations(&at).await?),
    )
}

/// Revokes an invitation still outstanding, and answers the list after.
pub fn revoke_invitation(link: Uuid) -> impl Request<Result<Vec<Invite>, String>> {
    let ask = Ask {
        asked_for: Some(("The invitation", "revoked")),
        ..Ask::of("revoke invitation")
    };
    call(ask, async move |at: At| {
        at.peer.revoke_invitation(link).await?;
        Ok(invitations(&at).await?)
    })
}

/// Makes an agent of the organization named `name`, bound to `block` if one is named (an app's
/// `create-block-agent`): its account and the credentials it signs in with, which cannot be had again.
pub fn create_agent(
    name: String,
    block: Option<Uuid>,
) -> impl Request<Result<(Uuid, AgentCredentials), String>> {
    let ask = Ask {
        block,
        rekeys: block.is_some(),
        ..Ask::of("create agent")
    };
    call(ask, async move |at: At| {
        let created = make_agent(&at, name, block).await?;
        at.tasks.sync_contacts(&at.peer, &at.shared).await;
        if let Some(block) = block {
            at.tasks.refresh(&at.peer, &at.shared, block);
        }
        Ok(created)
    })
}

/// A new token for a block's agent; every older one stops signing it in.
pub fn rotate_agent_token(agent: Uuid) -> impl Request<Result<String, String>> {
    call(Ask::of("rotate agent token"), async move |at: At| {
        own_block_agent(&at, agent).await?;
        let token = ask(be_block_protocol::write::<be_block_protocol::Secret, _>(
            &at.peer.connection(),
            Some(at.peer.organization()),
            be_block_protocol::Op::RotateAgentToken(agent),
        ))
        .await;
        at.tasks.sync_contacts(&at.peer, &at.shared).await;
        Ok(token?.0)
    })
}

/// An agent not listed (removed, or collected with its block) is as removed as asked, and is
/// never sent to `Op::DeleteAgent`, which would delete whatever agent the id now names.
pub fn remove_block_agent(agent: Uuid) -> impl Request<Result<(), String>> {
    call(Ask::of("remove block agent"), async move |at: At| {
        if own_block_agent(&at, agent).await? {
            match at.peer.remove_member(agent).await {
                Ok(_)
                | Err(ClientError::Refused(be_block_protocol::ErrorCode::MemberNotFound, _)) => {}
                Err(error) => return Err(error.into()),
            }
        }
        at.tasks.sync_contacts(&at.peer, &at.shared).await;
        Ok(())
    })
}

/// Whether `agent` is a member still. Only a block's agent the person made: an administrator may
/// remove any member, and an app must never do that in their name. A listed member that is not one
/// is refused.
async fn own_block_agent(at: &At, agent: Uuid) -> Result<bool, Unmade> {
    let listed: Vec<be_block_protocol::Member> = ask(be_block_protocol::read(
        &at.peer.connection(),
        Some(at.peer.organization()),
        be_block_protocol::Query::Members,
    ))
    .await?;
    let Some(listed) = listed.into_iter().find(|listed| listed.account == agent) else {
        return Ok(false);
    };
    match listed.bound_to.is_some() && listed.created_by == Some(at.peer.account()) {
        true => Ok(true),
        false => Err(Unmade::Refused(
            "That agent is not a block's agent of yours.".to_owned(),
        )),
    }
}

pub fn list_access(block: Uuid) -> impl Request<Result<be_block_protocol::AccessList, String>> {
    call(
        Ask::on("list access", block).reading(),
        async move |at: At| Ok(at.peer.list_access(block).await?),
    )
}

/// A share link on a block, with the link to send when this account keeps its code (empty
/// otherwise).
pub type ShareLinks = Vec<(be_block_protocol::ShareLinkRow, String)>;

/// The share links on `block`, each with the link to send when this account keeps its code.
pub fn list_share_links(block: Uuid) -> impl Request<Result<ShareLinks, String>> {
    call(
        Ask::on("list share links", block).reading(),
        async move |at: At| {
            let links = at.peer.share_links(block).await?.into_iter();
            Ok(links
                .map(|(row, code)| {
                    (
                        row,
                        code.map(|code| at.share_link(&code)).unwrap_or_default(),
                    )
                })
                .collect())
        },
    )
}

/// Makes a share link on `block` granting `access` to whoever `admits` lets open it; answers
/// the link to send.
pub fn make_share_link(
    block: Uuid,
    access: Access,
    admits: be_block_keys::Admits,
) -> impl Request<Result<String, String>> {
    let ask = Ask::sharing("make share link", block, "Sharing");
    call(ask, async move |at: At| {
        let made = at.peer.make_share_link(block, access, admits).await;
        at.tend().await;
        Ok(at.share_link(&made?))
    })
}

/// Revokes share link `link` on `block`.
pub fn revoke_share_link(block: Uuid, link: Uuid) -> impl Request<Result<(), String>> {
    let ask = Ask {
        rekeys: false,
        ..Ask::sharing("revoke share link", block, "Sharing")
    };
    call(ask, async move |at: At| {
        let links = at.peer.share_links(block).await?;
        if let Some((row, _)) = links.iter().find(|(row, _)| row.id == link) {
            let revoked = at.peer.revoke_share_link(block, row).await;
            at.tend().await;
            revoked?;
        }
        Ok(())
    })
}

/// The accounts that may view `block`, and its author, with the names they gave the server
/// (`Query::Names`); an editor shows them through `app_graph::members_of`.
pub fn list_names(
    block: Uuid,
) -> impl Request<Result<Vec<be_block_protocol::AccountName>, String>> {
    call(
        Ask::on("list names", block).reading(),
        async move |at: At| Ok(at.peer.names(block).await?),
    )
}

/// How many people besides may view each of `blocks` once they are moved into `place`: those who
/// may view that and not one of them.
pub fn count_gaining(blocks: Vec<Uuid>, place: Uuid) -> impl Request<Result<u32, String>> {
    call(
        Ask::on("count who gains access", place).reading(),
        async move |at: At| {
            if crate::guest() {
                return Err(Unmade::Refused("A guest is told of nobody.".to_owned()));
            }
            let viewers = async |block: Uuid| {
                let named = at.peer.names(block).await?.into_iter();
                Ok::<_, ClientError>(named.map(|named| named.account).collect::<BTreeSet<_>>())
            };
            let mut gaining = viewers(place).await?;
            // Those of the folder they are in, for all in it that set no access themselves.
            let held = {
                let shared = at.shared.lock().unwrap_or_else(PoisonError::into_inner);
                let holds = |block: &Uuid| {
                    let node = shared.graph.get(*block).filter(|node| !node.sets_access);
                    let parent = node.and_then(|node| node.parent?.block());
                    parent.unwrap_or(*block)
                };
                blocks.iter().map(holds).collect::<BTreeSet<_>>()
            };
            let mut keep: Option<BTreeSet<Uuid>> = None;
            for block in held {
                let viewers = viewers(block).await?;
                keep = Some(match keep {
                    Some(keep) => &keep & &viewers,
                    None => viewers,
                });
            }
            gaining.retain(|account| !keep.iter().any(|keep| keep.contains(account)));
            Ok(u32::try_from(gaining.len()).unwrap_or(u32::MAX))
        },
    )
}

pub fn read_head(
    block: Uuid,
    commit: be_block_commit::CommitId,
) -> impl Request<Result<Vec<u8>, String>> {
    let ask = Ask {
        offline: None,
        ..Ask::on("read head", block).reading()
    };
    call(ask, async move |at: At| {
        let read = async {
            let commit = at.peer.load_head(block, commit).await?;
            at.peer.read_manifest(&commit.manifest).await
        }
        .await;
        // A read can leave the device holding a version of the block it did not count.
        reach_may_change(&at.shared, block);
        Ok(read?)
    })
}

/// A link that makes whoever opens it a contact. With an `offer`, an invitation: a contact link and
/// a share link admitting the first to open it, with one code (projects/be3/guides/blocks/keys.md,
/// "An invitation").
pub fn make_contact_link(offer: Option<(Uuid, Access)>) -> impl Request<Result<String, String>> {
    let block = offer.map(|(block, _)| block);
    let ask = Ask {
        block,
        rekeys: block.is_some(),
        ..Ask::of("make contact link")
    };
    call(ask, async move |at: At| {
        let me = at.card();
        let code = match offer {
            Some((block, access)) => at.peer.make_invitation(&me, block, access).await?,
            None => {
                contacts::make_link(&at.peer.connection(), at.peer.keys().identity(), &me).await?
            }
        };
        Ok(crate::invite_link::contact_link(&at.link_base(), &code))
    })
}

pub fn open_contact_link(code: InviteCode) -> impl Request<Result<ContactCard, String>> {
    call(
        Ask::of("open contact link").reading(),
        async move |at: At| {
            let connection = at.peer.connection();
            let opened = contacts::open_link(&connection, &code, contacts::Expected::Contact);
            Ok(opened.await?.1)
        },
    )
}

pub fn accept_contact_link(code: InviteCode) -> impl Request<Result<ContactCard, String>> {
    call(Ask::of("accept contact link"), async move |at: At| {
        let (_, card) = contacts::accept_link(
            &at.peer.connection(),
            at.peer.keys().identity(),
            &at.card(),
            &code,
            contacts::Expected::Contact,
            &at.peer.contact_pins(),
        )
        .await?;
        at.tasks.sync_contacts(&at.peer, &at.shared).await;
        Ok(card)
    })
}

/// Reads a share link before it is opened (projects/be3/guides/blocks/keys.md, "Share links").
/// None when no share link has the code.
pub fn preview_share_link(code: InviteCode) -> impl Request<Result<Option<SharePreview>, String>> {
    call(
        Ask::of("preview share link").reading(),
        async move |at: At| match be_block_client::share_links::preview_share_link(
            &at.peer.connection(),
            &code,
        )
        .await
        {
            Ok((link, handed)) => Ok(Some(SharePreview::of(&link, handed.name))),
            Err(ClientError::Refused(be_block_protocol::ErrorCode::LinkNotFound, _)) => Ok(None),
            Err(error) => Err(error.into()),
        },
    )
}

/// Opens a share link as this account, refused if it no longer shares the block, or grants
/// the level, that the person was shown (`expected`).
pub fn open_share_link(
    code: InviteCode,
    expected: (Uuid, Access),
) -> impl Request<Result<SharePreview, String>> {
    call(Ask::of("open share link"), async move |at: At| {
        let (link, handed) = be_block_client::share_links::open_share_link(
            &at.peer.connection(),
            at.peer.keys().identity(),
            at.peer.account(),
            &code,
            Some(expected),
        )
        .await?;
        let opened = SharePreview::of(&link, handed.name);
        // What it opened here is listed as shared with this account at once.
        if opened.organization == at.peer.organization() {
            at.tasks.sync(&at.peer, &at.shared);
        }
        Ok(opened)
    })
}

pub fn remove_contact(account: Uuid) -> impl Request<Result<(), String>> {
    call(Ask::of("remove contact"), async move |at: At| {
        at.peer.remove_contact(account).await?;
        at.tasks.sync_contacts(&at.peer, &at.shared).await;
        Ok(())
    })
}

/// A share link as a person is asked to open it: its block and that block's name as its maker
/// saw it, the organization and whether opening it joins that organization as a guest, and
/// what it grants.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharePreview {
    pub organization: Uuid,
    pub organization_name: String,
    pub block: Uuid,
    pub name: String,
    pub access: Access,
    pub guest: bool,
}

impl SharePreview {
    fn of(link: &be_block_protocol::ShareLink, name: String) -> Self {
        Self {
            organization: link.organization,
            organization_name: be_block_content::metadata::clip_name(&link.organization_name)
                .to_owned(),
            block: link.block,
            name,
            access: link.access,
            guest: link.guest,
        }
    }
}

impl At {
    async fn tend(&self) {
        tend(&self.peer, &self.shared).await;
    }

    /// The members once `changed`, or why it did not.
    async fn members(&self, changed: Result<(), ClientError>) -> Result<MemberList, Unmade> {
        // Key work names the members no record signed in (`Peer::unsigned_members`).
        self.tend().await;
        changed?;
        Ok(MemberList {
            members: self.peer.members().await?,
            unsigned: self.peer.unsigned_members(),
        })
    }

    fn link_base(&self) -> String {
        crate::accounts::server_address(&self.config.server_url)
    }

    fn share_link(&self, code: &InviteCode) -> String {
        crate::invite_link::share_link(&self.link_base(), code)
    }

    pub(crate) fn card(&self) -> ContactCard {
        contacts::card(
            self.peer.account(),
            self.peer.keys().identity(),
            &self.config.display_name,
            &self.config.email,
        )
    }
}

/// Adds the device that asked as `from`, whose person typed `code`.
async fn approve(at: &At, from: u64, code: &str) -> Result<(), ClientError> {
    let request = {
        let mut held = at.shared.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(index) = held.pairing.iter().position(|request| request.from == from) else {
            return Ok(());
        };
        held.pairing.remove(index)
    };
    let Some(code) = be_block_keys::normalize_code(code) else {
        return Err(ClientError::Encoding(
            "that is not a pairing code".to_owned(),
        ));
    };
    let (pairing, message) = be_block_keys::Pairing::start(&code, at.peer.account().as_bytes());
    let key = pairing
        .finish(&request.message)
        .map_err(|error| ClientError::Encoding(error.to_string()))?;
    let sealed = key.seal(&at.peer.keys().identity().to_bytes());
    let payload = be_block_keys::PairingMessage::Reply { message, sealed }.encode();
    ask(be_block_protocol::server::client::send(
        &at.peer.connection(),
        None,
        be_block_protocol::Target::Devices(Some(from)),
        payload,
    ))
    .await?;
    Ok(())
}

/// The organization's invitations, newest first, each of the person's own with its link again.
async fn invitations(at: &At) -> Result<Vec<Invite>, ClientError> {
    let rows = ask(be_block_protocol::read::<
        Vec<be_block_protocol::InvitationRow>,
        _,
    >(
        &at.peer.connection(),
        Some(at.peer.organization()),
        be_block_protocol::Query::Invitations,
    ))
    .await?;
    let base = at.link_base();
    // The codes of the person's own, which the account's block keeps.
    let kept = contacts::kept_links(
        &at.peer.connection(),
        at.peer.account(),
        at.peer.keys().identity(),
    )
    .await?;
    let mut own = Vec::new();
    let listed = rows
        .into_iter()
        .map(|row| Invite {
            link: kept
                .get(&row.id)
                .filter(|_| row.inviter == at.peer.account())
                .and_then(|kept| kept.code())
                .map(|code| {
                    let link = crate::invite_link::link(&base, &code);
                    own.push(code);
                    link
                }),
            id: row.id,
            inviter: row.inviter_name,
            state: row.state,
            accepter: row.accepter_name,
            created: row.created,
            expires: row.expires,
            opened: row.opened,
            ended: row.ended,
        })
        .collect();
    crate::own_invitations(&at.config.server_url, at.peer.account(), own);
    Ok(listed)
}

async fn invite(at: &At) -> Result<String, ClientError> {
    let identity = at.peer.keys().identity();
    let me = at.card();
    let checked = at.peer.checked_organization().await?.ok_or_else(|| {
        ClientError::Refused(
            be_block_protocol::ErrorCode::InvalidRequest,
            "only a company organization takes invitations".into(),
        )
    })?;
    let code = contacts::invite(
        &at.peer.connection(),
        identity,
        &me,
        at.peer.organization(),
        &contacts::Pinned {
            root: at.peer.keys().organization_root(),
            escrow: at.peer.keys().escrow(),
            ..contacts::Pinned::default()
        },
        &checked,
    )
    .await?;
    crate::own_invitations(&at.config.server_url, at.peer.account(), vec![code.clone()]);
    Ok(crate::invite_link::link(&at.link_base(), &code))
}

/// Makes an agent, a contact of the person's from the start; one `bound_to` a block also gets
/// the block's key sealed to it, as sharing would.
async fn make_agent(
    at: &At,
    name: String,
    bound_to: Option<Uuid>,
) -> Result<(Uuid, AgentCredentials), ClientError> {
    let identity = at.peer.keys().identity();
    let me = at.card();
    let organization = at.peer.organization();
    let phrase = be_block_keys::RecoveryPhrase::generate();
    let secret = phrase.secret();
    let public = secret.public();
    let account = Uuid::from_bytes(be_block_keys::agent_account(
        at.peer.account().into_bytes(),
        &secret.identity(),
    ));
    let bound = match bound_to {
        Some(block) => Some(be_block_protocol::BoundAgent {
            block,
            signed: at
                .peer
                .grant_record(block, account, Access::Edit, secret.identity())
                .await?,
        }),
        None => None,
    };
    let member = at.peer.agent_record(account, secret.identity()).await?;
    let card = ContactCard {
        account: account.into_bytes(),
        public,
        signing: secret.signing(),
        display_name: name.trim().to_owned(),
        email: be_block_protocol::agent_email(account),
        rest: Default::default(),
    };
    let be_block_protocol::CreatedAgent { agent, token } = ask(be_block_protocol::write::<
        be_block_protocol::CreatedAgent,
        _,
    >(
        &at.peer.connection(),
        Some(organization),
        be_block_protocol::Op::CreateAgent {
            account,
            name,
            recovery: public.0,
            signing: secret.signing().0,
            contact: contacts::OwnContact::new(me.clone(), 0).seal(&secret),
            // The agent takes this account's key from `me`.
            record: contacts::OwnContact {
                holds: Some(me.public),
                ..contacts::OwnContact::new(card, 0)
            }
            .seal(identity),
            escrow: contacts::seal_pin(
                &secret,
                organization,
                &contacts::Pinned {
                    root: at.peer.keys().organization_root(),
                    escrow: at.peer.keys().escrow(),
                    ..contacts::Pinned::default()
                }
                .stamped(0),
            ),
            bound_to: bound,
            member,
        },
    ))
    .await?;
    let finished = async {
        // The maker's record of the agent arrives in its mailbox, left by the same write: taken
        // into the account's block, the agent is a verified contact to seal its block's key to.
        at.peer.refresh_contacts().await?;
        if let Some(block) = bound_to {
            at.peer.seal_share(block, agent.account, &public).await?;
        }
        Ok::<_, ClientError>(())
    }
    .await;
    if let Err(error) = finished {
        // An agent the person never got the credentials of is of no use to anyone.
        let _ = at.peer.remove_member(agent.account).await;
        return Err(error);
    }
    Ok((
        agent.account,
        AgentCredentials {
            name: agent.name,
            server: at.config.server_url.clone(),
            organization,
            token: token.0,
            phrase: phrase.to_string(),
        },
    ))
}
