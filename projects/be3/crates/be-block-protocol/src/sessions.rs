//! Live sessions on blocks. The server orders each session's submissions, keeping them in the
//! block's journal, writes who joins, leaves, gains or loses edit access and claims the lease
//! between them, and relays what its connections send each other. The lease holder, derived from
//! that order, seals with `Op::Publish`.

use be_block_commit::{CommitId, Run};
use be_wasm_schema::Schema;

use crate::{ClientId, JoinerChange, JournalEntry, MembershipEntry, SessionHost};

/// Who hosts a session now, as of the membership entry that made it so.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct HostChange {
    pub host: Option<SessionHost>,
    /// The index of the membership entry that changed who hosts. A connection that hears it while
    /// its join is on its way drops it unless it is newer than the join's `host_as_of`: it was sent
    /// before the join, which answers who hosts since.
    pub index: u64,
}

/// What happens in a session (`Event::Session`).
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum SessionEvent {
    /// The server wrote a membership entry.
    Membership(MembershipEntry),
    /// A participant relayed a message to this one, or to all.
    Relayed {
        from: ClientId,
        payload: Vec<u8>,
        /// When the server took it, in milliseconds since the Unix epoch by the server's clock.
        received: i64,
    },
    /// The order numbered a submission, this connection's own included: every participant hears
    /// each one, in order.
    Sequenced(JournalEntry),
    /// The journal starts from `commit` now, which holds the order through `through` in its `run`
    /// (`JournalSeal::run`): a seal moved the head there, or trimmed the journal to the head it
    /// was, or a merge that moved the head brought it in.
    Sealed {
        commit: CommitId,
        through: u64,
        run: Run,
        /// The block's head now.
        head: CommitId,
        /// The head before; `commit` itself where the head did not move to it.
        on: Option<CommitId>,
        /// The journal's base state, unless the journal started from `on`: whoever is on `on` as
        /// the journal had it holds what `commit` does.
        state: Option<Vec<u8>>,
    },
    /// A message on the host channel (`SessionSend::Host`): from the lease holder to this member,
    /// or to the holder from a member.
    Hosted {
        from: ClientId,
        payload: Vec<u8>,
        /// When the server took it, in milliseconds since the Unix epoch by the server's clock.
        received: i64,
    },
    /// Who hosts now (the claimed holder, which may not be the lease holder that seals), or none:
    /// told to every member, Join members and the claimant included, as it changes.
    Host(HostChange),
    /// A Join member came or went: told to the lease holder alone.
    Joiner(JoinerChange),
}
