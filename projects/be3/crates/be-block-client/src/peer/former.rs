//! The accounts kept on a device alone whose files came to this one
//! (projects/be3/guides/blocks/client.md, "Attaching a local account"): the account's block names each, so
//! every device of the account takes what one wrote for the account's own.

use be_block_keys::SigningPublic;
use be_block_store::ObjectStore;
use be_wasm_schema::Unknown;
use uuid::Uuid;

use super::Peer;
use crate::{AccountRecords, ClientError};

/// An account kept on a device alone, as the account its files came to keeps it
/// (`AccountBlock::former`).
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub struct FormerAccount {
    pub name: String,
    /// What it signed with, which no server knows.
    pub signing: SigningPublic,
    /// The workspaces that came from it, and when, in milliseconds.
    pub workspaces: Vec<(Uuid, i64)>,
    #[schema(unknown)]
    pub rest: Unknown,
}

impl FormerAccount {
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(bytes).ok()
    }

    fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a former account always encodes")
    }
}

/// Those `block` names, by their ids.
pub(crate) fn former_of(block: &be_block::AccountBlock) -> Vec<(Uuid, FormerAccount)> {
    let mut former: Vec<_> = (block.former.iter())
        .filter_map(|(account, bytes)| Some((*account, FormerAccount::decode(bytes)?)))
        .collect();
    former.sort_unstable_by_key(|(account, _)| *account);
    former
}

impl<S: ObjectStore> Peer<S> {
    pub fn former_accounts(&self) -> Vec<(Uuid, FormerAccount)> {
        self.refs.former()
    }

    /// Who `account` is now: this account, for one whose files came to it.
    pub fn is_now(&self, account: Uuid) -> Uuid {
        match self.refs.is_former(account) {
            true => self.account(),
            false => account,
        }
    }

    /// Keeps that the files of `from`, another account of this device called `name`, come to this
    /// one, `workspaces` among them. An account on a server keeps it in its block, or not at all
    /// where it has none (an agent), and what a newer build kept there of `from` that this one does
    /// not read stays as it is. One kept on this device alone keeps what `from` signed with.
    pub async fn keep_former(
        &self,
        from: &Self,
        name: &str,
        workspaces: &[Uuid],
    ) -> Result<(), ClientError> {
        let (account, signing) = (from.account(), from.keys.identity().signing());
        if self.local {
            // What came to `from` was its person's own too.
            let mut kept = from.refs.former();
            kept.push((
                account,
                FormerAccount {
                    name: name.to_owned(),
                    signing,
                    workspaces: Vec::new(),
                    rest: Unknown::default(),
                },
            ));
            return self.adopt_former(kept);
        }
        let connection = self.connection();
        let identity = self.keys.identity();
        let Some(block) = AccountRecords::open(&connection, self.account(), identity).await? else {
            return Ok(());
        };
        let now = be_block_commit::now_milliseconds();
        let all = std::sync::Mutex::new(Vec::new());
        block
            .update(|content| {
                let root = content.root();
                let mut kept = former_of(&root);
                let held = root
                    .former
                    .get(&account)
                    .map(|it| FormerAccount::decode(it));
                let mut former = match held {
                    Some(Some(former)) => former,
                    Some(None) => {
                        *all.lock().unwrap() = kept;
                        return super::account_block::answered(Vec::new());
                    }
                    None => FormerAccount {
                        name: String::new(),
                        signing,
                        workspaces: Vec::new(),
                        rest: Unknown::default(),
                    },
                };
                former.name = name.to_owned();
                (former.workspaces).retain(|(block, _)| !workspaces.contains(block));
                (former.workspaces).extend(workspaces.iter().map(|block| (*block, now)));
                let edit = be_block::AccountBlock::set_former(account, Some(former.encode()));
                kept.retain(|(kept, _)| *kept != account);
                kept.push((account, former));
                *all.lock().unwrap() = kept;
                super::account_block::answered(vec![edit])
            })
            .await?;
        self.adopt_former(all.into_inner().unwrap())
    }

    /// Takes `former` as the account's block names them: what each signed is the account's.
    pub(crate) fn adopt_former(
        &self,
        former: Vec<(Uuid, FormerAccount)>,
    ) -> Result<(), ClientError> {
        for (account, former) in &former {
            (self.refs).add_signer(*account, former.signing.0, true, None)?;
        }
        Ok(self.refs.set_former(former)?)
    }
}
