//! The organizations each saved account last listed (the refs database's cache), which the
//! block stack's state shows while no stack runs and opens offline: kept here in the refs
//! database, or, on the web, by the host's worker (`host_files`).

use std::collections::HashMap;

use be_block_protocol::Organization;
use be_host_base::host_state::SavedAccount;
use uuid::Uuid;

/// The organizations each saved account last listed, by server address and account.
pub(crate) type Listed = HashMap<(String, Uuid), Vec<Organization>>;

/// Who keeps the organizations listed: the refs database here, or whatever keeps them elsewhere
/// (the web's host worker, `host_files`).
enum Keep {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Here(Option<be_block_client::RefsDb>),
    #[cfg(target_arch = "wasm32")]
    Elsewhere(Box<dyn Fn(&str, Uuid, &[Organization])>),
}

/// The organizations each saved account last listed, for the screens shown while no stack runs
/// and for opening one offline.
pub(crate) struct WorkspaceCache {
    listed: Listed,
    keep: Keep,
}

impl Default for WorkspaceCache {
    fn default() -> Self {
        Self {
            listed: Listed::new(),
            keep: Keep::Here(None),
        }
    }
}

/// What `refs` lists for each of `accounts`.
pub(crate) fn read(refs: &be_block_client::RefsDb, accounts: &[SavedAccount]) -> Listed {
    accounts
        .iter()
        .map(|account| {
            let url = account.server.url();
            let listed = refs.workspaces(&url, account.id).unwrap_or_default();
            ((url, account.id), listed)
        })
        .collect()
}

impl WorkspaceCache {
    /// Reads the refs database in `data_dir` here, in this process.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn open(data_dir: &std::path::Path, accounts: &[SavedAccount]) -> Self {
        let refs = be_host_stack::refs_in(data_dir).ok();
        Self {
            listed: refs
                .as_ref()
                .map(|refs| read(refs, accounts))
                .unwrap_or_default(),
            keep: Keep::Here(refs),
        }
    }

    pub(crate) fn workspaces(&self, url: &str, account: Uuid) -> Vec<Organization> {
        self.listed
            .get(&(url.to_owned(), account))
            .cloned()
            .unwrap_or_default()
    }

    /// The organizations a keeper elsewhere read (`read`), each change to which goes to `keep`.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn kept_elsewhere(
        listed: Listed,
        keep: impl Fn(&str, Uuid, &[Organization]) + 'static,
    ) -> Self {
        Self {
            listed,
            keep: Keep::Elsewhere(Box::new(keep)),
        }
    }

    pub(crate) fn set(&mut self, url: &str, account: Uuid, organizations: Vec<Organization>) {
        match &self.keep {
            Keep::Here(refs) => {
                if let Some(refs) = refs {
                    let _ = refs.set_workspaces(url, account, &organizations);
                }
            }
            #[cfg(target_arch = "wasm32")]
            Keep::Elsewhere(keep) => keep(url, account, &organizations),
        }
        self.listed.insert((url.to_owned(), account), organizations);
    }
}
