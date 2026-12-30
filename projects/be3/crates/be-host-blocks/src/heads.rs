use be_lib_stable_hash::HashMap;

use be_block_commit::CommitId;
use be_sdk_api::{EditorInstanceId, StoredHead};
use uuid::Uuid;

use be_host_base::host;

pub type Head = Result<Option<StoredHead>, String>;

pub struct HeadRead {
    epoch: u64,
    instance: EditorInstanceId,
    block: Uuid,
    commit: CommitId,
    head: Result<StoredHead, String>,
}

impl HeadRead {
    pub fn opened(self, epoch: u64) -> Option<(EditorInstanceId, Uuid, CommitId, Head)> {
        (self.epoch == epoch).then(|| (self.instance, self.block, self.commit, self.head.map(Some)))
    }
}

#[derive(Default)]
pub struct Heads {
    requested: HashMap<Uuid, Option<Option<CommitId>>>,
}

impl Heads {
    pub fn watch(&mut self, block: Uuid) {
        self.requested.insert(block, None);
    }

    pub fn unwatch(&mut self, block: Uuid) {
        self.requested.remove(&block);
    }

    pub fn follows(&self, block: Uuid) -> bool {
        self.requested.contains_key(&block)
    }

    pub fn wants(&self, block: Uuid, commit: CommitId) -> bool {
        self.requested.get(&block) == Some(&Some(Some(commit)))
    }

    pub fn request(
        &mut self,
        instance: EditorInstanceId,
        epoch: u64,
        reads: &host::Post<HeadRead>,
        mut now: impl FnMut(Uuid, Head),
    ) {
        for (block, requested) in &mut self.requested {
            let block = *block;
            let Some(node) = be_host_stack::node(block) else {
                continue;
            };
            if !node.access.can_view() || *requested == Some(node.head) {
                continue;
            }
            *requested = Some(node.head);
            let Some(commit) = node.head else {
                now(block, Ok(None));
                continue;
            };
            let post = reads.clone();
            let content_type = node.content_type;
            let read = be_host_stack::calls::read_head(block, commit);
            be_host_stack::spawn_request(async move {
                post.send(HeadRead {
                    epoch,
                    instance,
                    block,
                    commit,
                    head: read.await.map(|bytes| StoredHead {
                        commit: *commit.hash().as_bytes(),
                        content_type,
                        bytes,
                        secrets: be_host_stack::holds_secrets(node.content_type),
                    }),
                });
            });
        }
    }
}
