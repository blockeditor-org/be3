//! Who may view an editor's own block, named (`block-subject.members`): the server names the
//! accounts (`be_host_stack::calls::list_names`), and each answer names them afresh from the contacts'
//! cards (`be_host_stack::app_graph::members_of`), so a contact's new card reaches the editor
//! without asking the server again.

use be_host_stack::AccountName;
use be_sdk_api::{EditorInstanceId, Failure, blocks::BlockValue};
use uuid::Uuid;

use be_host_base::host;

pub struct NamesRead {
    epoch: u64,
    instance: EditorInstanceId,
    read: Result<Vec<AccountName>, String>,
}

impl NamesRead {
    pub fn opened(self, epoch: u64) -> Option<(EditorInstanceId, NamesAnswer)> {
        (self.epoch == epoch).then_some((self.instance, self.read))
    }
}

pub type NamesAnswer = Result<Vec<AccountName>, String>;

#[derive(Default)]
pub struct Members {
    /// What the server last named, once it answered.
    named: Option<NamesAnswer>,
    /// The block's change when the server was last asked: it is asked again whenever the block
    /// changes, since a grant, a revoke, a move, a share above it or a member's removal from
    /// the organization (which the server marks as a change of everything they could view) can
    /// change who may view it, and any of them can land in the same summary as a new head.
    asked: Option<u64>,
    asking: bool,
}

impl Members {
    /// Asks the server to name `block`'s members, unless it has, and nothing changed since that
    /// could change them. A failed ask (offline) is asked again as the graph next moves.
    pub fn request(
        &mut self,
        instance: EditorInstanceId,
        epoch: u64,
        block: Uuid,
        reads: &host::Post<NamesRead>,
    ) {
        if self.asking {
            return;
        }
        let Some(node) = be_host_stack::node(block) else {
            return;
        };
        if !node.access.can_view() {
            return;
        }
        let now = node.changed;
        let due = match self.asked {
            None => true,
            Some(changed) => matches!(self.named, Some(Err(_))) || changed != now,
        };
        self.asked = Some(now);
        if !due {
            return;
        }
        self.asking = true;
        let post = reads.clone();
        let named = be_host_stack::calls::list_names(block);
        be_host_stack::spawn_request(async move {
            post.send(NamesRead {
                epoch,
                instance,
                read: named.await,
            });
        });
    }

    pub fn named(&mut self, read: NamesAnswer) {
        self.asking = false;
        self.named = Some(read);
    }

    /// What the editor is answered, once the server named the members.
    pub fn value(&self) -> Option<BlockValue> {
        let named = self.named.as_ref()?;
        Some(BlockValue::Members(match named {
            Ok(named) => Ok(be_host_stack::app_graph::members_of(named)),
            Err(error) => Err(Failure::Failed(error.clone())),
        }))
    }
}
